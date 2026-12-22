#![cfg(windows)]
#![allow(non_snake_case, static_mut_refs)]

use std::ffi::c_void;
use std::fs::OpenOptions;
use std::io::Write;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use crate::cef::CefApi;
use crate::model::*;
use crate::process;
use crate::win32::*;

const TITLE_HEIGHT: i32 = 44;
const STATUS_HEIGHT: i32 = 34;
const STATS_BAR_HEIGHT: i32 = 76;
const SIDEBAR_WIDTH: i32 = 340;
const CARD_HEIGHT: i32 = 92;
const CARD_GAP: i32 = 10;
const MAX_VISIBLE_CARDS: usize = 6;
const TIMER_ID: usize = 1;
const CEF_TIMER_ID: usize = 2;
const BUILD_ID: &str = env!("VORTEX_BUILD_ID");
const MAIN_CLASS: &str = "VortexMainWindow";
const SETTINGS_CLASS: &str = "VortexSettingsPanel";

const ID_PROFILE_NAME: i32 = 100;
const ID_BACKEND: i32 = 101;
const ID_GPU: i32 = 102;
const ID_FRAME: i32 = 103;
const ID_VSYNC: i32 = 104;
const ID_LOW_LATENCY: i32 = 105;
const ID_HARDWARE: i32 = 106;
const ID_WEBGPU: i32 = 107;
const ID_PRIORITY: i32 = 108;
const ID_CACHE: i32 = 109;
const ID_SHADER: i32 = 110;
const ID_CACHE_SIZE: i32 = 111;
const ID_MONITOR: i32 = 112;
const ID_BACKGROUND: i32 = 113;
const ID_UNSUPPORTED: i32 = 114;
const ID_THEME: i32 = 115;
const ID_RESOURCE_SAVER: i32 = 116;
const ID_LOG: i32 = 117;

const HOTKEY_F11: i32 = 1001;
const HOTKEY_SETTINGS: i32 = 1002;
const HOTKEY_LIBRARY: i32 = 1003;
const HOTKEY_HIDE_UI: i32 = 1004;
const HOTKEY_LAUNCH: i32 = 1005;
const HOTKEYS: &[(i32, u32, u32)] = &[
    (HOTKEY_F11, MOD_NOREPEAT, VK_F11 as u32),
    (HOTKEY_SETTINGS, MOD_CONTROL | MOD_NOREPEAT, b'O' as u32),
    (HOTKEY_LIBRARY, MOD_CONTROL | MOD_NOREPEAT, b'B' as u32),
    (HOTKEY_HIDE_UI, MOD_CONTROL | MOD_NOREPEAT, b'H' as u32),
    (HOTKEY_LAUNCH, MOD_CONTROL | MOD_NOREPEAT, VK_RETURN as u32),
];

static mut APP_STATE: *mut App = null_mut();
static mut CLASSES_REGISTERED: bool = false;

fn instance() -> HINSTANCE {
    unsafe { GetModuleHandleW(null()) }
}

fn make_font(height: i32, weight: i32) -> HFONT {
    let face = wide("Segoe UI");
    unsafe {
        CreateFontW(
            height, 0, 0, 0, weight, FALSE as u32, FALSE as u32, FALSE as u32, 0, 0, 0, 0, 0,
            face.as_ptr(),
        )
    }
}

fn set_font(hwnd: HWND, font: HFONT) {
    if !hwnd.is_null() {
        unsafe {
            SendMessageW(hwnd, WM_SETFONT, font as WPARAM, TRUE as LPARAM);
        }
    }
}

fn control(
    parent: HWND,
    class: &str,
    text: &str,
    id: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    extra_style: DWORD,
) -> HWND {
    let class = wide(class);
    let text = wide(text);
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            text.as_ptr(),
            WS_CHILD | WS_VISIBLE | extra_style,
            x,
            y,
            width,
            height,
            parent,
            id as isize as HMENU,
            instance(),
            null_mut(),
        )
    };
    if !hwnd.is_null() {
        let empty = wide("");
        unsafe {
            // Disable the OS theme on native controls so their fills and text
            // follow the active Vortex palette instead of default white.
            SetWindowTheme(hwnd, empty.as_ptr(), empty.as_ptr());
        }
    }
    hwnd
}

fn button(parent: HWND, text: &str, id: i32, x: i32, y: i32, width: i32, height: i32) -> HWND {
    let hwnd = control(
        parent,
        "BUTTON",
        text,
        id,
        x,
        y,
        width,
        height,
        BS_PUSHBUTTON | BS_FLAT | WS_TABSTOP,
    );
    set_font(hwnd, make_font(14, 400));
    hwnd
}

fn label(parent: HWND, text: &str, x: i32, y: i32, width: i32, height: i32) -> HWND {
    let hwnd = control(parent, "STATIC", text, 0, x, y, width, height, SS_LEFT);
    set_font(hwnd, make_font(14, 400));
    hwnd
}

fn edit(parent: HWND, text: &str, id: i32, x: i32, y: i32, width: i32, height: i32) -> HWND {
    let hwnd = control(
        parent,
        "EDIT",
        text,
        id,
        x,
        y,
        width,
        height,
        ES_LEFT | WS_BORDER | WS_TABSTOP,
    );
    unsafe {
        SendMessageW(hwnd, EM_SETLIMITTEXT, 2048, 0);
    }
    set_font(hwnd, make_font(15, 400));
    hwnd
}

fn checkbox(
    parent: HWND,
    text: &str,
    id: i32,
    x: i32,
    y: i32,
    width: i32,
    checked: bool,
) -> HWND {
    let hwnd = control(
        parent,
        "BUTTON",
        text,
        id,
        x,
        y,
        width,
        22,
        BS_AUTOCHECKBOX | BS_FLAT | WS_TABSTOP,
    );
    set_check(hwnd, checked);
    set_font(hwnd, make_font(13, 400));
    hwnd
}

fn combo(
    parent: HWND,
    id: i32,
    x: i32,
    y: i32,
    width: i32,
    items: &[&str],
    selected: usize,
) -> HWND {
    let hwnd = control(
        parent,
        "COMBOBOX",
        "",
        id,
        x,
        y,
        width,
        26,
        CBS_DROPDOWNLIST | WS_VSCROLL | WS_TABSTOP,
    );
    // The collapsed combo box must not occupy the dropdown's height. Otherwise
    // each combo overlaps the following settings rows and swallows clicks.
    unsafe {
        SendMessageW(hwnd, CB_SETDROPPEDWIDTH, width as WPARAM, 0);
        SendMessageW(hwnd, CB_SETDROPPEDCONTROLHEIGHT, 220, 0);
    }
    for item in items {
        let item = wide(item);
        unsafe {
            SendMessageW(hwnd, CB_ADDSTRING, 0, item.as_ptr() as LPARAM);
        }
    }
    unsafe {
        SendMessageW(hwnd, CB_SETCURSEL, selected as WPARAM, 0);
    }
    set_font(hwnd, make_font(13, 400));
    hwnd
}

fn set_check(hwnd: HWND, checked: bool) {
    if !hwnd.is_null() {
        unsafe {
            SendMessageW(
                hwnd,
                BM_SETCHECK,
                if checked { BST_CHECKED } else { BST_UNCHECKED },
                0,
            );
        }
    }
}

fn get_check(hwnd: HWND) -> bool {
    !hwnd.is_null() && unsafe { SendMessageW(hwnd, BM_GETCHECK, 0, 0) == BST_CHECKED as LRESULT }
}

fn combo_index(hwnd: HWND) -> usize {
    if hwnd.is_null() {
        return 0;
    }
    let result = unsafe { SendMessageW(hwnd, CB_GETCURSEL, 0, 0) };
    if result < 0 { 0 } else { result as usize }
}

fn show(hwnd: HWND) {
    if !hwnd.is_null() {
        unsafe {
            ShowWindow(hwnd, SW_SHOWNORMAL);
        }
    }
}

fn hide(hwnd: HWND) {
    if !hwnd.is_null() {
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

fn set_visible(hwnd: HWND, visible: bool) {
    if hwnd.is_null() {
        return;
    }
    let currently_visible = unsafe { IsWindowVisible(hwnd) } != FALSE;
    if visible && !currently_visible {
        show(hwnd);
    } else if !visible && currently_visible {
        hide(hwnd);
    }
}

fn fill_rect(dc: HDC, rect: RECT, color: u32) {
    let brush = unsafe { CreateSolidBrush(color) };
    if brush.is_null() {
        return;
    }
    unsafe {
        FillRect(dc, &rect, brush);
        DeleteObject(brush as HGDIOBJ);
    }
}

fn blend_color(a: u32, b: u32, amount: f32) -> u32 {
    let channel = |shift: u32| {
        let av = (a >> shift) & 0xff;
        let bv = (b >> shift) & 0xff;
        (av as f32 + (bv as f32 - av as f32) * amount) as u32
    };
    rgb(channel(0), channel(8), channel(16))
}

fn fill_gradient(dc: HDC, rect: RECT, top: u32, bottom: u32) {
    // A small number of GDI strips gives the mockup's soft gradient without
    // allocating a large bitmap or adding a rendering dependency.
    let steps = 28;
    let height = (rect.bottom - rect.top).max(1);
    for index in 0..steps {
        let y0 = rect.top + height * index / steps;
        let y1 = if index + 1 == steps { rect.bottom } else { rect.top + height * (index + 1) / steps };
        let amount = index as f32 / (steps - 1) as f32;
        fill_rect(
            dc,
            RECT { left: rect.left, top: y0, right: rect.right, bottom: y1 },
            blend_color(top, bottom, amount),
        );
    }
}

fn draw_text(dc: HDC, x: i32, y: i32, text: &str, font: HFONT, color: u32, max_width: i32) {
    // GDI has no automatic ellipsis for TextOutW. Bound labels to their cards
    // instead of allowing Cyrillic text to paint over neighboring controls.
    let max_chars = (max_width.max(0) as usize / 8).max(1);
    let shortened: String = text.chars().take(max_chars).collect();
    let text = wide(&shortened);
    let count = text.len().saturating_sub(1) as i32;
    unsafe {
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, color);
        SelectObject(dc, font as HGDIOBJ);
        TextOutW(dc, x, y, text.as_ptr(), count);
    }
}

fn register_classes() -> bool {
    if unsafe { CLASSES_REGISTERED } {
        return true;
    }
    let class_name = wide(MAIN_CLASS);
    let settings_class_name = wide(SETTINGS_CLASS);
    let cursor = unsafe { LoadCursorW(null_mut(), IDC_ARROW_VALUE as *const u16) };
    let main = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(app_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance(),
        hIcon: null_mut(),
        hCursor: cursor,
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: class_name.as_ptr(),
    };
    let settings = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(app_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance(),
        hIcon: null_mut(),
        hCursor: cursor,
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: settings_class_name.as_ptr(),
    };
    unsafe {
        if RegisterClassW(&main) == 0 || RegisterClassW(&settings) == 0 {
            return false;
        }
        CLASSES_REGISTERED = true;
    }
    true
}

pub fn run(api: CefApi, store: ProfileStore, profile: GameProfile, allow_no_sandbox: bool) -> i32 {
    let data_dir = data_directory();
    let _ = std::fs::create_dir_all(&data_dir);
    // Start a clean UI log for each process. The CEF runtime log remains
    // available separately, so old UI failures cannot masquerade as current.
    let _ = std::fs::write(
        data_dir.join("vortex-ui.log"),
        format!("=== New Vortex session · build {BUILD_ID} ===\n"),
    );
    let preferences_path = data_dir.join("ui.conf");
    let preferences = UiPreferences::load(&preferences_path).unwrap_or_else(|error| {
        eprintln!("Cannot load UI preferences: {error}");
        UiPreferences::default()
    });
    let theme = preferences.theme;
    let mut app = Box::new(App {
        api,
        store,
        profile,
        hwnd: null_mut(),
        browser_hwnd: null_mut(),
        min_button: null_mut(),
        fullscreen_button: null_mut(),
        close_button: null_mut(),
        hide_ui_button: null_mut(),
        settings_button: null_mut(),
        library_button: null_mut(),
        launch_url: null_mut(),
        launch_button: null_mut(),
        add_button: null_mut(),
        back_button: null_mut(),
        forward_button: null_mut(),
        launch_hint: null_mut(),
        launch_title: null_mut(),
        paste_button: null_mut(),
        status_label: null_mut(),
        card_rects: Vec::new(),
        metrics: UiMetrics::default(),
        font: make_font(15, 400),
        title_font: make_font(18, 700),
        data_dir,
        allow_no_sandbox,
        cef_initialized: false,
        active_switches: String::new(),
        closing: false,
        returning_to_library: false,
        launch_mode: true,
        settings_open: false,
        settings_hwnd: null_mut(),
        settings_rect: RECT::default(),
        ui_hidden: false,
        fullscreen: false,
        restore_ui_on_fullscreen_exit: false,
        last_fullscreen_toggle: None,
        saved_rect: RECT::default(),
        saved_style: 0,
        last_cef_fullscreen: false,
        fullscreen_from_cef: false,
        last_title: String::new(),
        last_update: Instant::now(),
        last_load_state: -1,
        error_reported: false,
        pending_launch: None,
        closing_since: None,
        theme,
        preferences_path,
        settings: SettingsControls::new(),
        panel_brush: null_mut(),
        edit_brush: null_mut(),
        accent_brush: null_mut(),
        quit_code: 0,
    });
    if !register_classes() {
        return 1;
    }
    let class = wide(MAIN_CLASS);
    let title = wide(&format!("Vortex [{BUILD_ID}]"));
    // Do not publish APP_STATE until CreateWindowExW has finished. During
    // creation Windows can send WM_SIZE/WM_PAINT before any controls exist.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_APPWINDOW,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP
                | WS_THICKFRAME
                | WS_MINIMIZEBOX
                | WS_MAXIMIZEBOX
                | WS_SYSMENU
                | WS_CLIPCHILDREN
                | WS_CLIPSIBLINGS,
            100,
            100,
            1280,
            800,
            null_mut(),
            null_mut(),
            instance(),
            null_mut(),
        )
    };
    if hwnd.is_null() {
        return 1;
    }
    app.hwnd = hwnd;
    unsafe {
        APP_STATE = (&mut *app) as *mut App;
    }
    app.create_controls();
    app.log(&format!("=== Сеанс Vortex, сборка {BUILD_ID} ==="));
    app.register_hotkeys();
    unsafe {
        ShowWindow(hwnd, SW_SHOWNORMAL);
        UpdateWindow(hwnd);
        SetTimer(hwnd, TIMER_ID, 250, None);
        // A short timer wakes GetMessageW even when the page is idle, so CEF
        // does not starve while no native input messages are arriving.
        SetTimer(hwnd, CEF_TIMER_ID, 10, None);
    }
    if app.profile.url.is_empty() {
        app.show_launch();
    } else {
        let url = app.profile.url.clone();
        app.launch(&url);
    }

    let mut msg: MSG = unsafe { zeroed() };
    loop {
        let result = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
        if result <= 0 {
            app.quit_code = if result == 0 { msg.wParam as i32 } else { 1 };
            break;
        }
        let focus = unsafe { GetFocus() };
        let settings_focus = app.settings.all.iter().any(|control| *control == focus);
        let native_focus = focus == hwnd
            || focus == app.launch_url
            || focus == app.paste_button
            || focus == app.launch_button
            || settings_focus;
        // IsDialogMessage is useful for the native edit/buttons, but must not
        // steal keyboard input while CEF's browser child owns the focus.
        let dialog_parent = if settings_focus { app.settings_hwnd } else { hwnd };
        let dialog_handled = native_focus
            && unsafe { IsDialogMessageW(dialog_parent, &msg) } != FALSE;
        if !dialog_handled {
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        // CEF and the native window share the UI thread. Pump after every
        // dispatched message as well as from the short timer below.
        app.api.do_message_loop_work();
    }
    unsafe {
        KillTimer(hwnd, TIMER_ID);
        KillTimer(hwnd, CEF_TIMER_ID);
        // CEF can still deliver parent-window messages during shutdown. Do not
        // dispatch them into an App whose HWND is already being destroyed.
        APP_STATE = null_mut();
    }
    app.unregister_hotkeys();
    let stats = app.api.stats();
    if stats.browser_ready != 0 || stats.browser_pending != 0 {
        app.api.close_browser(true);
        for _ in 0..100 {
            let stats = app.api.stats();
            if stats.browser_ready == 0 && stats.browser_pending == 0 {
                break;
            }
            app.api.do_message_loop_work();
            std::thread::sleep(Duration::from_millis(10));
        }
        let stats = app.api.stats();
        if stats.browser_ready != 0 || stats.browser_pending != 0 {
            app.log("CEF browser did not finish closing before shutdown");
        }
    }
    app.api.shutdown();
    app.quit_code
}

pub fn activate_existing_window() {
    let class = wide(MAIN_CLASS);
    unsafe {
        let hwnd = FindWindowW(class.as_ptr(), null());
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
}

fn data_directory() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    base.join("Vortex")
}

#[derive(Default, PartialEq)]
struct UiMetrics {
    fps: i32,
    frame_time_ms: f64,
    input_latency_ms: f64,
    cpu_percent: Option<f32>,
    gpu_percent: Option<f32>,
    ram_percent: Option<f32>,
    memory_mb: u64,
}

struct Palette {
    background: u32,
    sidebar: u32,
    panel: u32,
    card: u32,
    accent: u32,
    secondary: u32,
    text: u32,
    muted: u32,
    border: u32,
    on_accent: u32,
}

fn palette(theme: UiTheme) -> Palette {
    match theme {
        UiTheme::Warm => Palette {
            background: RGB_WARM_BACKGROUND,
            sidebar: RGB_WARM_SIDEBAR,
            panel: RGB_WARM_PANEL,
            card: RGB_WARM_CARD,
            accent: RGB_WARM_ACCENT,
            secondary: rgb(0xD8, 0x8A, 0x4A),
            text: RGB_WARM_TEXT,
            muted: RGB_WARM_MUTED,
            border: RGB_WARM_BORDER,
            on_accent: RGB_WARM_ON_ACCENT,
        },
        UiTheme::GreenBlue => Palette {
            background: RGB_GREEN_BLUE_BACKGROUND,
            sidebar: RGB_GREEN_BLUE_SIDEBAR,
            panel: RGB_GREEN_BLUE_PANEL,
            card: RGB_GREEN_BLUE_CARD,
            accent: RGB_GREEN_BLUE_ACCENT,
            secondary: RGB_GREEN_BLUE_SECONDARY,
            text: RGB_GREEN_BLUE_TEXT,
            muted: RGB_GREEN_BLUE_MUTED,
            border: RGB_GREEN_BLUE_BORDER,
            on_accent: rgb(0xFF, 0xFF, 0xFF),
        },
        UiTheme::Midnight => Palette {
            background: rgb(0x0D, 0x12, 0x20),
            sidebar: rgb(0x13, 0x1C, 0x2D),
            panel: rgb(0x18, 0x23, 0x38),
            card: rgb(0x20, 0x2E, 0x45),
            accent: rgb(0x55, 0xB7, 0xFF),
            secondary: rgb(0x7B, 0x83, 0xFF),
            text: rgb(0xEA, 0xF2, 0xFF),
            muted: rgb(0x9E, 0xAE, 0xC7),
            border: rgb(0x2D, 0x3C, 0x56),
            on_accent: rgb(0x08, 0x18, 0x2A),
        },
        UiTheme::Violet => Palette {
            background: rgb(0x1B, 0x12, 0x26),
            sidebar: rgb(0x25, 0x18, 0x32),
            panel: rgb(0x2B, 0x1D, 0x38),
            card: rgb(0x36, 0x24, 0x48),
            accent: rgb(0xC0, 0x84, 0xFC),
            secondary: rgb(0xF4, 0x72, 0xB6),
            text: rgb(0xFB, 0xF5, 0xFF),
            muted: rgb(0xC0, 0xAE, 0xCF),
            border: rgb(0x49, 0x34, 0x5D),
            on_accent: rgb(0x25, 0x13, 0x38),
        },
        UiTheme::Forest => Palette {
            background: rgb(0x10, 0x1B, 0x19),
            sidebar: rgb(0x16, 0x28, 0x22),
            panel: rgb(0x1D, 0x33, 0x2B),
            card: rgb(0x25, 0x42, 0x35),
            accent: rgb(0x54, 0xD1, 0x9A),
            secondary: rgb(0x9E, 0xCF, 0x61),
            text: rgb(0xE8, 0xF6, 0xEF),
            muted: rgb(0xA7, 0xC5, 0xB4),
            border: rgb(0x31, 0x53, 0x43),
            on_accent: rgb(0x10, 0x2A, 0x1E),
        },
        UiTheme::Crimson => Palette {
            background: rgb(0x21, 0x14, 0x18),
            sidebar: rgb(0x2E, 0x1A, 0x20),
            panel: rgb(0x38, 0x21, 0x26),
            card: rgb(0x46, 0x2A, 0x31),
            accent: rgb(0xFF, 0x75, 0x8F),
            secondary: rgb(0xFF, 0xA3, 0x6C),
            text: rgb(0xFF, 0xF0, 0xF2),
            muted: rgb(0xD0, 0xA8, 0xB0),
            border: rgb(0x5B, 0x38, 0x41),
            on_accent: rgb(0x3A, 0x15, 0x20),
        },
    }
}

struct App {
    api: CefApi,
    store: ProfileStore,
    profile: GameProfile,
    hwnd: HWND,
    browser_hwnd: HWND,
    min_button: HWND,
    fullscreen_button: HWND,
    close_button: HWND,
    hide_ui_button: HWND,
    settings_button: HWND,
    library_button: HWND,
    launch_url: HWND,
    launch_button: HWND,
    add_button: HWND,
    back_button: HWND,
    forward_button: HWND,
    launch_hint: HWND,
    launch_title: HWND,
    paste_button: HWND,
    status_label: HWND,
    card_rects: Vec<(String, String, RECT)>,
    metrics: UiMetrics,
    font: HFONT,
    title_font: HFONT,
    data_dir: PathBuf,
    allow_no_sandbox: bool,
    cef_initialized: bool,
    active_switches: String,
    closing: bool,
    returning_to_library: bool,
    launch_mode: bool,
    settings_open: bool,
    settings_hwnd: HWND,
    settings_rect: RECT,
    ui_hidden: bool,
    fullscreen: bool,
    restore_ui_on_fullscreen_exit: bool,
    last_fullscreen_toggle: Option<Instant>,
    saved_rect: RECT,
    saved_style: isize,
    last_cef_fullscreen: bool,
    fullscreen_from_cef: bool,
    last_title: String,
    last_update: Instant,
    last_load_state: i32,
    error_reported: bool,
    pending_launch: Option<String>,
    closing_since: Option<Instant>,
    theme: UiTheme,
    preferences_path: PathBuf,
    settings: SettingsControls,
    panel_brush: HBRUSH,
    edit_brush: HBRUSH,
    accent_brush: HBRUSH,
    quit_code: i32,
}

impl App {
    fn create_controls(&mut self) {
        self.update_brushes();
        let w = 1280;
        self.min_button = button(self.hwnd, "—", IDMinimum, w - 152, 8, 36, 28);
        self.fullscreen_button = button(self.hwnd, "□", IDFullscreen, w - 108, 8, 36, 28);
        self.close_button = button(self.hwnd, "×", IDClose, w - 64, 8, 36, 28);
        self.back_button = button(self.hwnd, "←", IDBack, w - 566, 8, 36, 28);
        self.forward_button = button(self.hwnd, "→", IDForward, w - 520, 8, 36, 28);
        self.hide_ui_button = button(self.hwnd, "Скрыть", IDHideUi, w - 252, 8, 88, 28);
        self.library_button = button(self.hwnd, "Библиотека", IDLibrary, w - 394, 8, 132, 28);
        self.settings_button = button(self.hwnd, "⚙", IDSettings, 18, 650, 44, 44);
        set_font(self.settings_button, make_font(20, 400));

        self.launch_title = label(self.hwnd, "ВАШИ ИГРЫ, НАТИВНО.", 370, 154, 700, 28);
        self.launch_hint = label(
            self.hwnd,
            "Вставьте HTTP(S)-ссылку. Vortex сохранит карточку и откроет игру без вкладок браузера.",
            370,
            192,
            820,
            28,
        );
        self.launch_url = edit(self.hwnd, "", IDEditUrl, 370, 244, 620, 40);
        self.paste_button = button(self.hwnd, "Вставить", IDPaste, 1000, 244, 110, 40);
        self.launch_button = button(self.hwnd, "Запустить", IDLaunch, 1120, 244, 130, 40);
        self.add_button = button(self.hwnd, "Добавить", IDAdd, 1000, 292, 110, 36);
        self.status_label = label(self.hwnd, "", 370, TITLE_HEIGHT + 5, 800, 24);
        set_font(self.launch_title, self.title_font);
        set_font(self.launch_hint, self.font);
        set_font(self.library_button, self.font);
        set_font(self.hide_ui_button, self.font);
        set_font(self.launch_url, self.font);
        set_font(self.paste_button, self.font);
        set_font(self.launch_button, self.font);
        set_font(self.add_button, self.font);
        set_font(self.back_button, self.font);
        set_font(self.forward_button, self.font);
        set_font(self.status_label, make_font(14, 400));

        self.settings.profile = self.profile.clone();
        self.settings.theme = self.theme;
        let settings_class = wide(SETTINGS_CLASS);
        let settings_title = wide("Настройки");
        self.settings_hwnd = unsafe {
            CreateWindowExW(
                0,
                settings_class.as_ptr(),
                settings_title.as_ptr(),
                WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                SIDEBAR_WIDTH,
                TITLE_HEIGHT,
                900,
                600,
                self.hwnd,
                null_mut(),
                instance(),
                null_mut(),
            )
        };
        if self.settings_hwnd.is_null() {
            self.log("Не удалось создать native-панель настроек");
        } else {
            self.settings.create(self.settings_hwnd);
        }
        self.layout();
    }

    fn update_brushes(&mut self) {
        let p = palette(self.theme);
        unsafe {
            if !self.panel_brush.is_null() {
                DeleteObject(self.panel_brush as HGDIOBJ);
            }
            if !self.edit_brush.is_null() {
                DeleteObject(self.edit_brush as HGDIOBJ);
            }
            if !self.accent_brush.is_null() {
                DeleteObject(self.accent_brush as HGDIOBJ);
            }
        }
        self.panel_brush = unsafe { CreateSolidBrush(p.panel) };
        self.edit_brush = unsafe { CreateSolidBrush(p.card) };
        self.accent_brush = unsafe { CreateSolidBrush(p.accent) };
    }

    fn layout(&mut self) {
        let mut rect: RECT = unsafe { zeroed() };
        unsafe {
            GetClientRect(self.hwnd, &mut rect);
        }
        let w = (rect.right - rect.left).max(1);
        let h = (rect.bottom - rect.top).max(1);
        let content_x = SIDEBAR_WIDTH + 28;
        let content_width = (w - content_x - 28).max(300);
        let controls_width = content_width.min(900);
        let start_x = content_x + (content_width - controls_width) / 2;
        let input_width = (controls_width - 260).max(140);

        self.card_rects.clear();
        if !self.ui_hidden {
            let cards: Vec<(String, String)> = self
                .store
                .profiles()
                .values()
                .filter(|profile| !profile.url.is_empty())
                .map(|profile| (profile.name.clone(), profile.url.clone()))
                .collect();
            for (index, (name, url)) in cards.iter().enumerate().take(MAX_VISIBLE_CARDS) {
                let top = 112 + index as i32 * (CARD_HEIGHT + CARD_GAP);
                if top + CARD_HEIGHT > h - STATS_BAR_HEIGHT - 8 {
                    break;
                }
                self.card_rects.push((
                    name.clone(),
                    url.clone(),
                    RECT {
                        left: 16,
                        top,
                        right: SIDEBAR_WIDTH - 16,
                        bottom: top + CARD_HEIGHT,
                    },
                ));
            }
        }

        unsafe {
            MoveWindow(self.min_button, w - 152, 8, 36, 28, FALSE);
            MoveWindow(self.fullscreen_button, w - 108, 8, 36, 28, FALSE);
            MoveWindow(self.close_button, w - 64, 8, 36, 28, FALSE);
            MoveWindow(self.back_button, w - 566, 8, 36, 28, FALSE);
            MoveWindow(self.forward_button, w - 520, 8, 36, 28, FALSE);
            MoveWindow(self.hide_ui_button, w - 252, 8, 88, 28, FALSE);
            MoveWindow(self.library_button, w - 394, 8, 132, 28, FALSE);
            MoveWindow(
                self.settings_button,
                18,
                h - STATS_BAR_HEIGHT - 56,
                44,
                44,
                FALSE,
            );
            MoveWindow(self.launch_title, start_x, 154, controls_width, 28, FALSE);
            MoveWindow(self.launch_hint, start_x, 192, controls_width, 28, FALSE);
            MoveWindow(self.launch_url, start_x, 244, input_width, 40, FALSE);
            MoveWindow(self.paste_button, start_x + input_width + 10, 244, 110, 40, FALSE);
            MoveWindow(self.launch_button, start_x + input_width + 130, 244, 130, 40, FALSE);
            MoveWindow(self.add_button, start_x + input_width + 130, 292, 130, 36, FALSE);
            MoveWindow(self.status_label, content_x, TITLE_HEIGHT + 5, content_width, 24, FALSE);
            if self.browser_hwnd.is_null() {
                self.browser_hwnd = self.api.browser_hwnd();
            }
            if !self.browser_hwnd.is_null() {
                let (x, y, browser_w, browser_h) = if self.ui_hidden {
                    (0, 0, w, h)
                } else if !self.launch_mode {
                    (
                        SIDEBAR_WIDTH,
                        TITLE_HEIGHT + STATUS_HEIGHT,
                        (w - SIDEBAR_WIDTH).max(1),
                        (h - TITLE_HEIGHT - STATUS_HEIGHT - STATS_BAR_HEIGHT).max(1),
                    )
                } else {
                    (0, TITLE_HEIGHT, w, (h - TITLE_HEIGHT - STATS_BAR_HEIGHT).max(1))
                };
                MoveWindow(self.browser_hwnd, x, y, browser_w, browser_h, FALSE);
            }
        }
        self.settings_rect = if self.settings_open && !self.ui_hidden {
            // Settings replace the whole content area, rather than being
            // squeezed into the library sidebar or floated over the game.
            let available = RECT {
                left: 0,
                top: TITLE_HEIGHT,
                right: w,
                bottom: (h - STATS_BAR_HEIGHT).max(TITLE_HEIGHT),
            };
            unsafe {
                MoveWindow(
                    self.settings_hwnd,
                    available.left,
                    available.top,
                    (available.right - available.left).max(1),
                    (available.bottom - available.top).max(1),
                    FALSE,
                );
            }
            self.settings.layout(available)
        } else {
            RECT::default()
        };
        self.update_visibility();
    }

    fn update_visibility(&mut self) {
        let chrome = !self.ui_hidden;
        set_visible(self.min_button, chrome);
        set_visible(self.fullscreen_button, chrome);
        set_visible(self.close_button, chrome);
        // Keep the one-click hide control in the launcher/library only; during
        // gameplay it was an easy accidental tap over the page. Ctrl+H remains
        // available for explicit interface toggling.
        set_visible(self.hide_ui_button, chrome && self.launch_mode);
        set_visible(self.back_button, chrome && !self.launch_mode && !self.settings_open);
        set_visible(self.forward_button, chrome && !self.launch_mode && !self.settings_open);
        set_visible(
            self.library_button,
            chrome && !self.launch_mode && !self.settings_open,
        );
        set_visible(self.settings_button, chrome && !self.settings_open);
        for hwnd in [
            self.launch_title,
            self.launch_hint,
            self.launch_url,
            self.paste_button,
            self.launch_button,
            self.add_button,
        ] {
            set_visible(hwnd, chrome && self.launch_mode && !self.settings_open);
        }
        set_visible(
            self.status_label,
            chrome && !self.launch_mode && !self.settings_open,
        );
        set_visible(self.settings_hwnd, chrome && self.settings_open);
        self.settings.set_visible(chrome && self.settings_open);
        // Hiding the native interface must not hide the game itself. The browser
        // is moved to the full client area by layout() in that mode.
        set_visible(
            self.browser_hwnd,
            !self.launch_mode && !self.settings_open && !self.browser_hwnd.is_null(),
        );
    }

    fn show_launch(&mut self) {
        self.launch_mode = true;
        self.returning_to_library = false;
        self.last_load_state = -1;
        self.error_reported = false;
        set_window_text(self.status_label, "");
        self.layout();
        unsafe {
            SetFocus(self.launch_url);
        }
    }

    fn hide_launch(&mut self) {
        self.launch_mode = false;
        self.returning_to_library = false;
        // Launching from a fullscreen library screen also enters game-only
        // presentation. Do not hide a panel the user had already hidden.
        if self.fullscreen && !self.ui_hidden {
            self.restore_ui_on_fullscreen_exit = true;
            self.ui_hidden = true;
        }
        self.layout();
    }

    fn paste_url(&mut self) {
        if !self.launch_mode || self.ui_hidden {
            return;
        }
        unsafe {
            SendMessageW(self.launch_url, WM_PASTE, 0, 0);
            SetFocus(self.launch_url);
        }
    }

    fn add_url(&mut self, url: &str) {
        let normalized = match normalize_url(url) {
            Ok(url) => url,
            Err(error) => {
                self.report_error("Некорректная ссылка", &localize_error(&error));
                return;
            }
        };
        let profile = match self.store.profile_for_url(&normalized) {
            Ok(profile) => profile,
            Err(error) => {
                self.report_error("Не удалось сохранить профиль", &localize_error(&error));
                return;
            }
        };
        self.profile = profile.clone();
        set_window_text(
            self.launch_hint,
            "Карточка сохранена локально. Нажмите «Запустить», чтобы открыть игру.",
        );
        self.log(&format!("Сохранена карточка: {}", normalized));
        self.layout();
        unsafe {
            InvalidateRect(self.hwnd, null(), FALSE);
        }
    }

    fn card_at(&self, x: i32, y: i32) -> Option<String> {
        self.card_rects
            .iter()
            .find(|(_, _, rect)| {
                x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom
            })
            .map(|(_, url, _)| url.clone())
    }

    fn ensure_cef_initialized(&mut self, profile: &GameProfile) -> Result<(), String> {
        if self.cef_initialized {
            return Ok(());
        }
        if !self.api.sandbox_available() && !self.allow_no_sandbox {
            return Err("CEF sandbox недоступен. Незашифрованный запуск запрещён.".into());
        }
        let cache = self.data_dir.join("Cache");
        let root = self.data_dir.join("User Data");
        let log = self.data_dir.join("cef.log");
        std::fs::create_dir_all(&cache)
            .map_err(|e| format!("Не удалось создать кэш: {e}"))?;
        std::fs::create_dir_all(&root)
            .map_err(|e| format!("Не удалось создать профиль CEF: {e}"))?;
        let previous_log = self.data_dir.join("cef.previous.log");
        if log.exists() {
            let _ = std::fs::remove_file(&previous_log);
            let _ = std::fs::rename(&log, &previous_log);
        }
        let switches = profile.to_switches().join("\n");
        self.api
            .initialize(&cache, &root, &log, &switches, self.allow_no_sandbox)
            .map_err(|error| {
                format!(
                    "Не удалось инициализировать CEF: {error}\nДиагностика CEF: {}",
                    log.display()
                )
            })?;
        self.active_switches = switches;
        self.cef_initialized = true;
        if let Err(error) = process::set_priority(profile.process_priority) {
            self.log(&format!("Не удалось задать приоритет: {error}"));
        }
        if let Err(error) = process::apply_gpu_preference(profile.gpu_preference) {
            self.log(&format!("Не удалось сохранить предпочтение GPU: {error}"));
        }
        self.log("CEF инициализирован; журнал: cef.log");
        Ok(())
    }

    fn launch(&mut self, url: &str) {
        let normalized = match normalize_url(url) {
            Ok(url) => url,
            Err(error) => {
                self.report_error("Некорректная ссылка", &localize_error(&error));
                return;
            }
        };
        let profile = match self.store.profile_for_url(&normalized) {
            Ok(profile) => profile,
            Err(error) => {
                self.report_error("Не удалось открыть профиль", &localize_error(&error));
                return;
            }
        };
        let stats = self.api.stats();
        if stats.browser_ready != 0 || stats.browser_pending != 0 {
            self.pending_launch = Some(normalized);
            self.show_library();
            return;
        }
        let switches = profile.to_switches().join("\n");
        if self.cef_initialized && switches != self.active_switches {
            self.report_error(
                "Перезапуск требуется",
                "Этот профиль меняет флаги Chromium. Закройте Vortex и запустите его заново.",
            );
            return;
        }
        if let Err(error) = self.ensure_cef_initialized(&profile) {
            self.report_error("Ошибка CEF", &error);
            set_window_text(self.status_label, &error);
            return;
        }
        let webgl = profile.hardware_acceleration
            && profile.graphics_backend != GraphicsBackend::Software;
        if let Err(error) = self.api.create_browser(
            self.hwnd as *mut c_void,
            &normalized,
            webgl,
            profile.monitor,
        ) {
            self.report_error("Не удалось открыть игру", &error);
            set_window_text(self.status_label, &error);
            return;
        }
        self.profile = profile.clone();
        self.hide_launch();
        self.last_title.clear();
        self.last_cef_fullscreen = false;
        self.fullscreen_from_cef = false;
        self.last_load_state = 0;
        self.error_reported = false;
        set_window_text(self.status_label, "Загрузка игры…");
        self.log(&format!("Запуск: {}", normalized));
        self.layout();
    }

    fn show_library(&mut self) {
        if self.launch_mode || self.closing {
            return;
        }
        // The library is native UI, so leaving a game fullscreen must also
        // restore the native controls before the browser is closed.
        if self.fullscreen {
            self.set_fullscreen(false, false);
        }
        if self.settings_open {
            self.close_settings();
        }
        let stats = self.api.stats();
        if stats.browser_ready != 0 || stats.browser_pending != 0 {
            self.returning_to_library = true;
            self.api.close_browser(true);
        } else {
            self.finish_library();
        }
    }

    fn finish_library(&mut self) {
        self.returning_to_library = false;
        if !self.browser_hwnd.is_null() {
            unsafe {
                ShowWindow(self.browser_hwnd, SW_HIDE);
            }
        }
        self.browser_hwnd = null_mut();
        self.last_title.clear();
        self.last_cef_fullscreen = false;
        self.fullscreen_from_cef = false;
        let pending = self.pending_launch.take();
        self.show_launch();
        if let Some(url) = pending {
            self.launch(&url);
        }
    }

    fn request_close(&mut self) {
        if self.closing {
            return;
        }
        self.closing = true;
        self.error_reported = false;
        self.closing_since = Some(Instant::now());
        let stats = self.api.stats();
        if stats.browser_ready != 0 || stats.browser_pending != 0 {
            // Do not let a page's beforeunload handler trap the native window.
            // The user explicitly requested application shutdown.
            self.api.close_browser(true);
        } else {
            unsafe {
                DestroyWindow(self.hwnd);
            }
        }
    }

    fn set_fullscreen(&mut self, enabled: bool, from_cef: bool) {
        if self.fullscreen == enabled {
            if from_cef {
                self.fullscreen_from_cef = true;
            }
            return;
        }
        if enabled {
            // Fullscreen game playback is content-only. Remember whether we
            // hid the controls ourselves so a manual hide preference survives.
            self.restore_ui_on_fullscreen_exit = !self.launch_mode && !self.ui_hidden;
            if self.restore_ui_on_fullscreen_exit {
                self.ui_hidden = true;
            }
            unsafe {
                GetWindowRect(self.hwnd, &mut self.saved_rect);
                self.saved_style = GetWindowLongPtrW(self.hwnd, GWL_STYLE);
                let mut info: MONITORINFO = zeroed();
                info.cbSize = size_of::<MONITORINFO>() as u32;
                let monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
                let rect = if !monitor.is_null() && GetMonitorInfoW(monitor, &mut info) != FALSE {
                    info.rcMonitor
                } else {
                    let mut work: RECT = zeroed();
                    if SystemParametersInfoW(
                        SPI_GETWORKAREA,
                        0,
                        &mut work as *mut RECT as *mut c_void,
                        FALSE,
                    ) == FALSE
                    {
                        work = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
                    }
                    work
                };
                SetWindowLongPtrW(
                    self.hwnd,
                    GWL_STYLE,
                    (WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS) as isize,
                );
                // Do not pass a truncated 32-bit HWND_TOPMOST sentinel on
                // x64. Z-order is independent from covering the monitor.
                SetWindowPos(
                    self.hwnd,
                    null_mut(),
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_NOZORDER,
                );
                SetForegroundWindow(self.hwnd);
            }
            self.fullscreen = true;
            self.fullscreen_from_cef = from_cef;
        } else {
            unsafe {
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, self.saved_style);
                SetWindowPos(
                    self.hwnd,
                    null_mut(),
                    self.saved_rect.left,
                    self.saved_rect.top,
                    self.saved_rect.right - self.saved_rect.left,
                    self.saved_rect.bottom - self.saved_rect.top,
                    SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_NOZORDER,
                );
            }
            self.fullscreen = false;
            self.fullscreen_from_cef = false;
            if self.restore_ui_on_fullscreen_exit {
                self.ui_hidden = false;
            }
            self.restore_ui_on_fullscreen_exit = false;
        }
        self.layout();
        unsafe {
            InvalidateRect(self.hwnd, null(), FALSE);
            if self.ui_hidden && !self.browser_hwnd.is_null() {
                SetFocus(self.browser_hwnd);
            } else if self.launch_mode && !self.ui_hidden {
                SetFocus(self.launch_url);
            }
        }
    }

    fn toggle_fullscreen(&mut self) {
        // F11 can arrive through both RegisterHotKey and CefKeyboardHandler
        // when the browser owns focus. Do not toggle twice for one press.
        if self
            .last_fullscreen_toggle
            .is_some_and(|last| last.elapsed() < Duration::from_millis(250))
        {
            return;
        }
        self.last_fullscreen_toggle = Some(Instant::now());
        self.set_fullscreen(!self.fullscreen, false);
    }

    fn on_timer(&mut self) {
        let stats = self.api.stats();
        let navigation = if stats.browser_ready != 0 {
            self.api.navigation()
        } else {
            0
        };
        unsafe {
            EnableWindow(
                self.back_button,
                ((navigation & 1 != 0) && !self.ui_hidden) as i32,
            );
            EnableWindow(
                self.forward_button,
                ((navigation & 2 != 0) && !self.ui_hidden) as i32,
            );
        }
        if stats.browser_ready != 0 {
            if self.browser_hwnd.is_null() && !self.closing && !self.returning_to_library {
                self.browser_hwnd = self.api.browser_hwnd();
                if !self.browser_hwnd.is_null() {
                    // CEF creates a windowed browser with a 1x1 initial rect.
                    // Apply the real layout and focus it as soon as its HWND is
                    // available so keyboard and mouse input reach the game page.
                    self.layout();
                    unsafe { SetFocus(self.browser_hwnd) };
                }
            }
            let title = self.api.title();
            if !title.is_empty() && title != self.last_title {
                self.last_title = title.clone();
                set_window_text(self.hwnd, &format!("{} — Vortex [{BUILD_ID}]", title));
            }
            let cef_fullscreen = stats.fullscreen != 0;
            if cef_fullscreen != self.last_cef_fullscreen {
                self.last_cef_fullscreen = cef_fullscreen;
                if cef_fullscreen && !self.fullscreen {
                    self.set_fullscreen(true, true);
                } else if !cef_fullscreen && self.fullscreen && self.fullscreen_from_cef {
                    self.set_fullscreen(false, false);
                }
            }
            if stats.load_state != self.last_load_state {
                self.last_load_state = stats.load_state;
                match stats.load_state {
                    0 => {
                        set_window_text(self.status_label, "Загрузка игры…");
                        self.log("Загрузка страницы");
                    }
                    1 => {
                        set_window_text(self.status_label, "Страница загружена");
                        self.log("Страница загружена");
                    }
                    _ => {
                        set_window_text(self.status_label, "Ошибка загрузки");
                        self.log("Ошибка загрузки страницы");
                    }
                }
                unsafe {
                    InvalidateRect(self.hwnd, null(), FALSE);
                }
            }
            if stats.load_state == 2
                && !self.error_reported
                && !self.returning_to_library
                && !self.closing
            {
                self.error_reported = true;
                let error = self.api.error();
                let error = if error.is_empty() {
                    format!("CEF error code {}", stats.last_error)
                } else {
                    error
                };
                self.log(&error);
                set_window_text(self.status_label, &error);
                // A website's HTTP 404 or network failure is a page-level
                // problem, not an application-fatal error. Keep the game
                // window usable and put the full URL in the CEF journal.
                unsafe {
                    InvalidateRect(self.hwnd, null(), FALSE);
                }
            }
        } else if stats.browser_pending != 0 && !self.launch_mode && self.last_load_state != 0 {
            self.last_load_state = 0;
            set_window_text(self.status_label, "Создание окна игры…");
        }

        if self.returning_to_library
            && !self.closing
            && stats.browser_ready == 0
            && stats.browser_pending == 0
        {
            self.finish_library();
            return;
        }
        if self.closing {
            if stats.browser_ready == 0 && stats.browser_pending == 0 {
                unsafe {
                    DestroyWindow(self.hwnd);
                }
                return;
            }
            if !self.error_reported
                && self.closing_since.is_some_and(|since| since.elapsed() > Duration::from_secs(5))
            {
                // Keep pumping CEF instead of destroying its parent and then
                // shutting down with a live browser. This was the source of
                // repeated "browser did not finish closing" entries.
                self.error_reported = true;
                self.log("Ожидание закрытия CEF дольше 5 секунд; окно оставлено активным, закрытие продолжает ожидание.");
                set_window_text(self.status_label, "Завершение работы CEF…");
                unsafe {
                    InvalidateRect(self.hwnd, null(), FALSE);
                }
            }
        }
        if self.last_update.elapsed() >= Duration::from_millis(500) {
            self.last_update = Instant::now();
            let metrics = UiMetrics {
                fps: if self.profile.monitor && stats.browser_ready != 0 {
                    stats.fps
                } else {
                    0
                },
                frame_time_ms: stats.frame_time_us as f64 / 1000.0,
                input_latency_ms: stats.input_latency_us as f64 / 1000.0,
                cpu_percent: process::cpu_usage_percent(),
                gpu_percent: process::gpu_utilization_percent(),
                ram_percent: process::memory_load_percent(),
                memory_mb: process::process_memory_mb(),
            };
            let changed = metrics != self.metrics;
            self.metrics = metrics;
            if changed && !self.ui_hidden {
                let mut client: RECT = unsafe { zeroed() };
                unsafe {
                    GetClientRect(self.hwnd, &mut client);
                    let update = RECT {
                        left: 0,
                        top: (client.bottom - STATS_BAR_HEIGHT).max(0),
                        right: client.right,
                        bottom: client.bottom,
                    };
                    InvalidateRect(self.hwnd, &update, FALSE);
                }
            }
        }
    }

    fn paint(&self) {
        let mut paint: PAINTSTRUCT = unsafe { zeroed() };
        let dc = unsafe { BeginPaint(self.hwnd, &mut paint) };
        if dc.is_null() {
            return;
        }
        let mut rect: RECT = unsafe { zeroed() };
        unsafe {
            GetClientRect(self.hwnd, &mut rect);
        }
        // Do not BitBlt a full-window bitmap here. With WS_CLIPCHILDREN that
        // could paint over CEF or standard child controls and leave black
        // rectangles. The parent only paints its own exposed GDI regions.
        self.paint_content(dc, rect);
        unsafe {
            EndPaint(self.hwnd, &paint);
        }
    }

    fn paint_content(&self, dc: HDC, rect: RECT) {
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        let p = palette(self.theme);
        if self.ui_hidden {
            fill_rect(dc, rect, rgb(0x08, 0x0B, 0x10));
            return;
        }
        fill_gradient(dc, rect, p.background, p.secondary);
        fill_rect(
            dc,
            RECT { left: 0, top: 0, right: w, bottom: TITLE_HEIGHT },
            p.panel,
        );
        fill_rect(
            dc,
            RECT { left: 0, top: TITLE_HEIGHT, right: w, bottom: TITLE_HEIGHT + 1 },
            p.border,
        );
        draw_text(dc, 20, 11, "Vortex", self.title_font, p.text, 100);
        draw_text(dc, 95, 15, &format!("build {BUILD_ID}"), self.font, p.muted, 150);
        draw_text(dc, 260, 15, "НАТИВНАЯ БИБЛИОТЕКА", self.font, p.muted, 250);

        if !self.ui_hidden {
            fill_rect(
                dc,
                RECT {
                    left: 0,
                    top: TITLE_HEIGHT,
                    right: SIDEBAR_WIDTH,
                    bottom: (h - STATS_BAR_HEIGHT).max(TITLE_HEIGHT),
                },
                p.sidebar,
            );
            draw_text(dc, 22, 64, "Мои игры", self.title_font, p.text, 290);
            draw_text(dc, 22, 90, "История сохраняется локально", self.font, p.muted, 290);
            if self.card_rects.is_empty() {
                draw_text(dc, 22, 142, "Пока нет сохранённых игр", self.font, p.text, 290);
                draw_text(dc, 22, 174, "Вставьте ссылку справа,", self.font, p.muted, 290);
                draw_text(dc, 22, 198, "чтобы создать первую карточку.", self.font, p.muted, 290);
            }
            let browser_state = self.api.stats();
            for (name, url, card) in &self.card_rects {
                fill_rect(dc, *card, p.card);
                fill_rect(
                    dc,
                    RECT {
                        left: card.left,
                        top: card.top,
                        right: card.left + 5,
                        bottom: card.bottom,
                    },
                    p.accent,
                );
                draw_text(
                    dc,
                    card.left + 18,
                    card.top + 13,
                    name,
                    self.title_font,
                    p.text,
                    card.right - card.left - 34,
                );
                let host = url
                    .split_once("://")
                    .map(|(_, rest)| rest)
                    .unwrap_or(url)
                    .split(|c| matches!(c, '/' | '?' | '#'))
                    .next()
                    .unwrap_or(url);
                draw_text(
                    dc,
                    card.left + 18,
                    card.top + 43,
                    host,
                    self.font,
                    p.muted,
                    card.right - card.left - 34,
                );
                let is_active = self.profile.url.as_str() == url.as_str()
                    && (browser_state.browser_ready != 0 || browser_state.browser_pending != 0);
                let (card_status, status_color) = if !is_active {
                    ("Сохранено · нажмите, чтобы открыть", p.accent)
                } else if browser_state.browser_pending != 0 || browser_state.load_state == 0 {
                    ("Загрузка…", p.secondary)
                } else if browser_state.load_state == 1 {
                    ("Запущена · нажмите, чтобы открыть", p.accent)
                } else {
                    ("Ошибка загрузки · нажмите, чтобы повторить", p.secondary)
                };
                draw_text(
                    dc,
                    card.left + 18,
                    card.top + 67,
                    card_status,
                    self.font,
                    status_color,
                    card.right - card.left - 34,
                );
            }
        }

        if self.launch_mode {
            let content = RECT {
                left: SIDEBAR_WIDTH,
                top: TITLE_HEIGHT,
                right: w,
                bottom: h - STATS_BAR_HEIGHT,
            };
            // Keep the label background opaque and identical to the static
            // controls' WM_CTLCOLORSTATIC brush. Transparent labels over a
            // gradient caused the flickering/black rectangles in the old UI.
            fill_rect(dc, content, p.panel);
            draw_text(
                dc,
                SIDEBAR_WIDTH + 28,
                104,
                "ЛОКАЛЬНЫЙ ПРОФИЛЬ  /  CEF  /  БЕЗ ВКЛАДОК",
                self.font,
                p.muted,
                w - SIDEBAR_WIDTH - 56,
            );
        } else {
            fill_rect(
                dc,
                RECT {
                    left: SIDEBAR_WIDTH,
                    top: TITLE_HEIGHT,
                    right: w,
                    bottom: h - STATS_BAR_HEIGHT,
                },
                p.panel,
            );
        }

        // The strip is outside the CEF child window, so it remains visible
        // while the game loads and while it is running.
        let bar_top = h - STATS_BAR_HEIGHT;
        fill_rect(
            dc,
            RECT { left: 0, top: bar_top, right: w, bottom: h },
            p.panel,
        );
        fill_rect(
            dc,
            RECT { left: 0, top: bar_top, right: w, bottom: bar_top + 1 },
            p.border,
        );
        let fps = if self.profile.monitor && !self.launch_mode && self.metrics.fps > 0 {
            format!("{} FPS", self.metrics.fps)
        } else {
            "—".to_string()
        };
        let cpu = self
            .metrics
            .cpu_percent
            .map(|value| format!("{value:.0}%"))
            .unwrap_or_else(|| "—".to_string());
        let gpu = self
            .metrics
            .gpu_percent
            .map(|value| format!("{value:.0}%"))
            .unwrap_or_else(|| {
                if self.metrics.frame_time_ms > 0.0 {
                    format!("{:.1} мс", self.metrics.frame_time_ms)
                } else {
                    "—".to_string()
                }
            });
        let ram = match self.metrics.ram_percent {
            Some(percent) => format!("{} МБ · {}%", self.metrics.memory_mb, percent as i32),
            None => format!("{} МБ", self.metrics.memory_mb),
        };
        let input = if self.metrics.input_latency_ms > 0.0 {
            format!("{:.1} мс", self.metrics.input_latency_ms)
        } else {
            "—".to_string()
        };
        let values = [fps, cpu, gpu, ram, input];
        let labels = ["FPS", "ЦП", "GPU / кадр", "ОП / процесс", "Ввод"];
        let first_x = 70;
        let column_width = ((w - first_x - 18) / 5).max(1);
        for (index, (label, value)) in labels.iter().zip(values.iter()).enumerate() {
            let x = first_x + index as i32 * column_width;
            if index > 0 {
                fill_rect(
                    dc,
                    RECT { left: x - 12, top: bar_top + 14, right: x - 11, bottom: h - 14 },
                    p.border,
                );
            }
            draw_text(dc, x, bar_top + 12, label, self.font, p.muted, column_width - 20);
            draw_text(dc, x, bar_top + 39, value, self.title_font, p.text, column_width - 20);
        }

    }

    fn paint_settings(&self) {
        if self.settings_hwnd.is_null() {
            return;
        }
        let mut paint: PAINTSTRUCT = unsafe { zeroed() };
        let dc = unsafe { BeginPaint(self.settings_hwnd, &mut paint) };
        if dc.is_null() {
            return;
        }
        let mut rect: RECT = unsafe { zeroed() };
        unsafe {
            GetClientRect(self.settings_hwnd, &mut rect);
        }
        let p = palette(self.theme);
        fill_rect(dc, rect, p.panel);
        fill_rect(
            dc,
            RECT { left: 0, top: 0, right: rect.right, bottom: 1 },
            p.border,
        );
        unsafe {
            EndPaint(self.settings_hwnd, &paint);
        }
    }

    fn hit_test(&self, lparam: LPARAM) -> i32 {
        if self.ui_hidden || self.fullscreen {
            // A fullscreen window has no resize border or draggable caption.
            return HTCLIENT;
        }
        let x = (lparam as u64 & 0xffff) as u16 as i16 as i32;
        let y = ((lparam as u64 >> 16) & 0xffff) as u16 as i16 as i32;
        let mut point = POINT { x, y };
        unsafe {
            ScreenToClient(self.hwnd, &mut point);
        }
        let mut rect: RECT = unsafe { zeroed() };
        unsafe {
            GetClientRect(self.hwnd, &mut rect);
        }
        let border = 5;
        if point.x < rect.left + border {
            return if point.y < rect.top + border {
                HTTOPLEFT
            } else if point.y > rect.bottom - border {
                HTBOTTOMLEFT
            } else {
                HTLEFT
            };
        }
        if point.x > rect.right - border {
            return if point.y < rect.top + border {
                HTTOPRIGHT
            } else if point.y > rect.bottom - border {
                HTBOTTOMRIGHT
            } else {
                HTRIGHT
            };
        }
        if point.y < rect.top + border {
            return HTTOP;
        }
        if point.y > rect.bottom - border {
            return HTBOTTOM;
        }
        if point.y < rect.top + TITLE_HEIGHT { HTCAPTION } else { HTCLIENT }
    }

    fn open_settings(&mut self) {
        if self.ui_hidden {
            self.toggle_ui_visibility();
        }
        self.settings_open = true;
        self.settings.populate(&self.profile, self.theme);
        self.layout();
        unsafe {
            InvalidateRect(self.hwnd, null(), FALSE);
            SetFocus(self.settings.name_edit);
        }
    }

    fn close_settings(&mut self) {
        let was_open = self.settings_open;
        let saved_theme = self.settings.theme;
        self.settings_open = false;
        if was_open && self.theme != saved_theme {
            self.theme = saved_theme;
            self.update_brushes();
        }
        self.layout();
        unsafe {
            InvalidateRect(self.hwnd, null(), FALSE);
        }
        if self.launch_mode {
            unsafe {
                SetFocus(self.launch_url);
            }
        }
    }

    fn save_settings(&mut self) {
        let updated = match self.settings.read_profile() {
            Ok(profile) => profile,
            Err(error) => {
                message_box(self.hwnd, &error, "Vortex — настройки", MB_ICONWARNING);
                return;
            }
        };
        let new_theme = self.settings.selected_theme();
        if let Err(error) = self.store.upsert(updated.clone()) {
            self.report_error("Не удалось сохранить настройки", &localize_error(&error));
            return;
        }
        self.profile = updated.clone();
        self.settings.profile = updated.clone();
        self.theme = new_theme;
        self.settings.theme = new_theme;
        let preferences = UiPreferences { theme: new_theme };
        if let Err(error) = preferences.save(&self.preferences_path) {
            self.log(&format!("Не удалось сохранить тему: {error}"));
        }
        self.update_brushes();
        if let Err(error) = process::set_priority(updated.process_priority) {
            self.log(&format!("Не удалось задать приоритет: {error}"));
        }
        if let Err(error) = process::apply_gpu_preference(updated.gpu_preference) {
            self.log(&format!("Не удалось сохранить предпочтение GPU: {error}"));
        }
        let switches = updated.to_switches().join("\n");
        if self.cef_initialized && switches != self.active_switches {
            message_box(
                self.hwnd,
                "Настройки сохранены. Перезапустите Vortex, чтобы применить флаги графики.",
                "Vortex — перезапуск",
                MB_ICONINFORMATION,
            );
        }
        self.log("Настройки сохранены");
        self.close_settings();
        unsafe {
            InvalidateRect(self.hwnd, null(), FALSE);
        }
    }

    fn show_log(&mut self) {
        let mut text = self.api.log();
        for (title, path) in [
            ("Vortex UI", self.data_dir.join("vortex-ui.log")),
            ("CEF runtime", self.data_dir.join("cef.log")),
        ] {
            let local = std::fs::read_to_string(path).unwrap_or_default();
            if !local.is_empty() {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&format!("--- {title} ---\n"));
                text.push_str(&local);
            }
        }
        if text.trim().is_empty() {
            text = format!(
                "Журнал пока пуст. После ошибки прикрепите файлы:\n{}\\vortex-ui.log\n{}\\cef.log",
                self.data_dir.display(),
                self.data_dir.display(),
            );
        }
        // Keep MessageBox responsive even after a noisy page.
        if text.len() > 12000 {
            let mut start = text.len() - 12000;
            while start < text.len() && !text.is_char_boundary(start) {
                start += 1;
            }
            text = format!("…\n{}", &text[start..]);
        }
        message_box(self.hwnd, &text, "Vortex — журнал CEF", MB_ICONINFORMATION);
    }

    fn toggle_ui_visibility(&mut self) {
        self.ui_hidden = !self.ui_hidden;
        // An explicit Ctrl+H/button choice takes precedence over the automatic
        // fullscreen hide until the next fullscreen transition.
        if self.fullscreen {
            self.restore_ui_on_fullscreen_exit = false;
        }
        self.log(if self.ui_hidden {
            "Интерфейс скрыт. Ctrl+H вернёт его."
        } else {
            "Интерфейс восстановлен."
        });
        self.layout();
        unsafe {
            InvalidateRect(self.hwnd, null(), FALSE);
            if self.ui_hidden && !self.browser_hwnd.is_null() {
                SetFocus(self.browser_hwnd);
            } else if self.launch_mode {
                SetFocus(self.launch_url);
            }
        }
    }

    fn register_hotkeys(&mut self) {
        for (id, modifiers, key) in HOTKEYS {
            if unsafe { RegisterHotKey(self.hwnd, *id, *modifiers, *key) } == FALSE {
                self.log(&format!("Не удалось зарегистрировать горячую клавишу {id}: {}", unsafe {
                    GetLastError()
                }));
            }
        }
    }

    fn unregister_hotkeys(&mut self) {
        for (id, _, _) in HOTKEYS {
            unsafe {
                UnregisterHotKey(self.hwnd, *id);
            }
        }
    }

    fn handle_hotkey(&mut self, id: i32) -> bool {
        match id {
            HOTKEY_F11 => self.toggle_fullscreen(),
            HOTKEY_SETTINGS => {
                if self.settings_open { self.close_settings() } else { self.open_settings() }
            }
            HOTKEY_LIBRARY => self.show_library(),
            HOTKEY_HIDE_UI => self.toggle_ui_visibility(),
            HOTKEY_LAUNCH => {
                if self.launch_mode {
                    let url = window_text(self.launch_url);
                    self.launch(&url);
                }
            }
            _ => return false,
        }
        true
    }

    fn report_error(&mut self, title: &str, error: &str) {
        self.log(&format!("{title}: {error}"));
        message_box(self.hwnd, error, title, MB_ICONERROR);
    }

    fn log(&self, message: &str) {
        eprintln!("[Vortex] {message}");
        if std::fs::create_dir_all(&self.data_dir).is_err() {
            return;
        }
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.data_dir.join("vortex-ui.log"))
        {
            let _ = writeln!(file, "{message}");
        }
    }

    fn is_settings_command(&self, id: i32) -> bool {
        matches!(
            id,
            ID_PROFILE_NAME
                | ID_BACKEND
                | ID_GPU
                | ID_FRAME
                | ID_VSYNC
                | ID_LOW_LATENCY
                | ID_HARDWARE
                | ID_WEBGPU
                | ID_PRIORITY
                | ID_CACHE
                | ID_SHADER
                | ID_CACHE_SIZE
                | ID_MONITOR
                | ID_BACKGROUND
                | ID_UNSUPPORTED
                | ID_THEME
                | ID_RESOURCE_SAVER
                | ID_LOG
                | IDSave
                | IDCancel
                | IDAuto
        )
    }
}

impl Drop for App {
    fn drop(&mut self) {
        unsafe {
            if !self.panel_brush.is_null() {
                DeleteObject(self.panel_brush as HGDIOBJ);
            }
            if !self.edit_brush.is_null() {
                DeleteObject(self.edit_brush as HGDIOBJ);
            }
            if !self.accent_brush.is_null() {
                DeleteObject(self.accent_brush as HGDIOBJ);
            }
            DeleteObject(self.font as HGDIOBJ);
            DeleteObject(self.title_font as HGDIOBJ);
        }
    }
}

fn localize_error(error: &str) -> String {
    let mut result = error.to_string();
    for (english, russian) in [
        ("enter a game URL", "Введите ссылку на игру"),
        ("URL contains whitespace or control characters", "Ссылка содержит пробелы или управляющие символы"),
        ("only HTTP and HTTPS game URLs are allowed", "Разрешены только HTTP и HTTPS"),
        ("URL must use HTTP or HTTPS", "Ссылка должна использовать HTTP или HTTPS"),
        ("URL must contain a host and must not contain credentials", "Укажите хост без имени пользователя и пароля"),
        ("invalid URL port", "Некорректный порт"),
        ("invalid URL host", "Некорректный хост"),
        ("Cache size must be a whole number of megabytes", "Размер кэша должен быть целым числом мегабайт"),
    ] {
        result = result.replace(english, russian);
    }
    result
}

unsafe extern "system" fn app_wnd_proc(hwnd: HWND, message: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if APP_STATE.is_null() {
        return DefWindowProcW(hwnd, message, wparam, lparam);
    }
    let app = &mut *APP_STATE;
    if !app.settings_hwnd.is_null() && hwnd == app.settings_hwnd {
        match message {
            WM_PAINT => {
                app.paint_settings();
                return 0;
            }
            WM_ERASEBKGND => return 1,
            WM_CLOSE => {
                app.close_settings();
                return 0;
            }
            WM_SIZE => return 0,
            WM_NCHITTEST => return HTCLIENT as LRESULT,
            WM_DESTROY => return DefWindowProcW(hwnd, message, wparam, lparam),
            _ => {}
        }
    }
    match message {
        WM_CLOSE => {
            if app.closing {
                // request_close() has already forced the browser close. A
                // second notification must not re-enter CloseBrowser from
                // inside the window procedure; the timer finishes destruction.
            } else if app.returning_to_library {
                // Closing the browser for the library transition must not be
                // mistaken for a request to terminate Vortex.
            } else {
                app.request_close();
            }
            0
        }
        WM_DESTROY => {
            app.unregister_hotkeys();
            PostQuitMessage(0);
            0
        }
        WM_SIZE => {
            app.layout();
            0
        }
        WM_PAINT => {
            app.paint();
            0
        }
        WM_ERASEBKGND => 1,
        WM_TIMER => {
            if wparam == TIMER_ID {
                app.on_timer();
            } else if wparam == CEF_TIMER_ID {
                app.api.do_message_loop_work();
            }
            0
        }
        WM_LBUTTONDOWN => {
            if !app.settings_open && !app.ui_hidden {
                let x = (lparam as u32 & 0xffff) as u16 as i16 as i32;
                let y = ((lparam as u32 >> 16) & 0xffff) as u16 as i16 as i32;
                if let Some(url) = app.card_at(x, y) {
                    app.launch(&url);
                }
            }
            0
        }
        WM_KEYDOWN => {
            let control = unsafe { GetKeyState(VK_CONTROL as i32) } < 0;
            match wparam {
                VK_F11 => {
                    app.toggle_fullscreen();
                    0
                }
                VK_ESCAPE => {
                    if app.settings_open {
                        app.close_settings();
                        0
                    } else {
                        // Escape belongs to the game (menus, brightness and
                        // other in-game controls), never to application exit.
                        DefWindowProcW(hwnd, message, wparam, lparam)
                    }
                }
                _ if control && wparam == b'O' as usize => {
                    if app.settings_open { app.close_settings() } else { app.open_settings() }
                    0
                }
                _ if control && wparam == b'V' as usize => {
                    if app.launch_mode {
                        app.paste_url();
                    }
                    0
                }
                _ if control && wparam == b'B' as usize => {
                    app.show_library();
                    0
                }
                _ if control && wparam == b'H' as usize => {
                    app.toggle_ui_visibility();
                    0
                }
                _ if control && wparam == VK_RETURN => {
                    if app.launch_mode {
                        let url = window_text(app.launch_url);
                        app.launch(&url);
                    }
                    0
                }
                _ => DefWindowProcW(hwnd, message, wparam, lparam),
            }
        }
        WM_HOTKEY => {
            if !app.handle_hotkey(wparam as i32) {
                return DefWindowProcW(hwnd, message, wparam, lparam);
            }
            0
        }
        WM_NCHITTEST => app.hit_test(lparam) as LRESULT,
        WM_SYSCOMMAND => {
            match wparam & 0xfff0 {
                SC_CLOSE => app.request_close(),
                SC_MINIMIZE => return DefWindowProcW(hwnd, message, wparam, lparam),
                SC_MAXIMIZE => app.set_fullscreen(true, false),
                SC_RESTORE => {
                    if app.fullscreen {
                        app.set_fullscreen(false, false);
                    } else {
                        // Let Windows complete the taskbar/Alt+Tab restore path;
                        // consuming SC_RESTORE left the popup minimized on some systems.
                        return DefWindowProcW(hwnd, message, wparam, lparam);
                    }
                }
                _ => return DefWindowProcW(hwnd, message, wparam, lparam),
            }
            0
        }
        WM_COMMAND => {
            let id = (wparam & 0xffff) as i32;
            let notification = (wparam >> 16) as u32;
            if app.is_settings_command(id) {
                if id == ID_THEME && notification == CBN_SELCHANGE {
                    app.theme = app.settings.selected_theme();
                    app.update_brushes();
                    app.layout();
                    unsafe {
                        InvalidateRect(app.hwnd, null(), FALSE);
                        InvalidateRect(app.settings_hwnd, null(), FALSE);
                        for control in &app.settings.all {
                            InvalidateRect(*control, null(), FALSE);
                        }
                    }
                    return 0;
                }
                if notification == BN_CLICKED {
                    match id {
                        IDSave => app.save_settings(),
                        IDCancel => app.close_settings(),
                        IDAuto => app.settings.auto_preset(),
                        ID_LOG => app.show_log(),
                        _ => {}
                    }
                }
                return 0;
            }
            if notification != BN_CLICKED {
                return DefWindowProcW(hwnd, message, wparam, lparam);
            }
            match id {
                IDClose => app.request_close(),
                IDMinimum => {
                    PostMessageW(hwnd, WM_SYSCOMMAND, SC_MINIMIZE, 0);
                }
                IDFullscreen => app.toggle_fullscreen(),
                IDHideUi => app.toggle_ui_visibility(),
                IDSettings => {
                    if app.settings_open { app.close_settings() } else { app.open_settings() }
                }
                IDLibrary => app.show_library(),
                IDPaste => app.paste_url(),
                IDAdd => {
                    if app.launch_mode {
                        let url = window_text(app.launch_url);
                        app.add_url(&url);
                    }
                }
                IDBack => app.api.go_back(),
                IDForward => app.api.go_forward(),
                IDLaunch => {
                    if app.launch_mode {
                        let url = window_text(app.launch_url);
                        app.launch(&url);
                    }
                }
                _ => return DefWindowProcW(hwnd, message, wparam, lparam),
            }
            0
        }
        WM_CTLCOLORBTN | WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let dc = wparam as HDC;
            let p = palette(app.theme);
            let (text_color, background_color, brush) = match message {
                WM_CTLCOLORBTN => {
                    let button_hwnd = lparam as HWND;
                    if button_hwnd == app.paste_button
                        || button_hwnd == app.add_button
                        || button_hwnd == app.launch_button
                    {
                        (p.on_accent, p.accent, app.accent_brush)
                    } else {
                        (p.text, p.panel, app.panel_brush)
                    }
                }
                WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => (p.text, p.card, app.edit_brush),
                // Match both the returned brush and GDI's text background;
                // setting only the brush left white rectangles behind labels.
                _ => (p.text, p.panel, app.panel_brush),
            };
            unsafe {
                SetBkMode(dc, OPAQUE);
                SetBkColor(dc, background_color);
                SetTextColor(dc, text_color);
            }
            brush as LRESULT
        }
        WM_APP_SETTINGS => {
            app.open_settings();
            0
        }
        WM_APP_LAUNCH => {
            let url = window_text(app.launch_url);
            app.launch(&url);
            0
        }
        WM_APP_TOGGLE_FULLSCREEN => {
            app.toggle_fullscreen();
            0
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingItem {
    Title,
    Close,
    ProfileLabel,
    ProfileEdit,
    BackendLabel,
    BackendCombo,
    GpuLabel,
    GpuCombo,
    FrameLabel,
    FrameCombo,
    PriorityLabel,
    PriorityCombo,
    CacheLabel,
    CacheEdit,
    HardwareCheck,
    WebgpuCheck,
    LowLatencyCheck,
    VsyncCheck,
    CacheCheck,
    ShaderCheck,
    MonitorCheck,
    BackgroundCheck,
    UnsupportedCheck,
    ResourceSaverCheck,
    ThemeLabel,
    ThemeCombo,
    AutoButton,
    SaveButton,
    LogButton,
    CancelButton,
    Note,
}

struct SettingsControls {
    profile: GameProfile,
    theme: UiTheme,
    all: Vec<HWND>,
    items: Vec<(HWND, SettingItem)>,
    name_edit: HWND,
    backend_combo: HWND,
    gpu_combo: HWND,
    frame_combo: HWND,
    priority_combo: HWND,
    cache_size_edit: HWND,
    vsync_check: HWND,
    low_latency_check: HWND,
    hardware_check: HWND,
    webgpu_check: HWND,
    cache_check: HWND,
    shader_check: HWND,
    monitor_check: HWND,
    background_check: HWND,
    unsupported_check: HWND,
    resource_saver_check: HWND,
    theme_combo: HWND,
}

impl SettingsControls {
    fn new() -> Self {
        Self {
            profile: GameProfile::default(),
            theme: UiTheme::Warm,
            all: Vec::new(),
            items: Vec::new(),
            name_edit: null_mut(),
            backend_combo: null_mut(),
            gpu_combo: null_mut(),
            frame_combo: null_mut(),
            priority_combo: null_mut(),
            cache_size_edit: null_mut(),
            vsync_check: null_mut(),
            low_latency_check: null_mut(),
            hardware_check: null_mut(),
            webgpu_check: null_mut(),
            cache_check: null_mut(),
            shader_check: null_mut(),
            monitor_check: null_mut(),
            background_check: null_mut(),
            unsupported_check: null_mut(),
            resource_saver_check: null_mut(),
            theme_combo: null_mut(),
        }
    }

    fn create(&mut self, parent: HWND) {
        let mut all = Vec::new();
        let mut items = Vec::new();
        macro_rules! track {
            ($item:expr, $value:expr) => {{
                let hwnd = $value;
                all.push(hwnd);
                items.push((hwnd, $item));
                hwnd
            }};
        }

        let title = track!(SettingItem::Title, label(parent, "Настройки", 24, 14, 300, 28));
        set_font(title, make_font(18, 700));
        track!(SettingItem::Close, button(parent, "×", IDCancel, 844, 14, 32, 28));

        track!(SettingItem::ProfileLabel, label(parent, "Название", 24, 58, 120, 20));
        self.name_edit = track!(SettingItem::ProfileEdit, edit(parent, "", ID_PROFILE_NAME, 154, 54, 700, 30));

        track!(SettingItem::BackendLabel, label(parent, "Графика", 24, 104, 300, 20));
        self.backend_combo = track!(SettingItem::BackendCombo, combo(
            parent, ID_BACKEND, 24, 126, 300,
            &["Авто", "Direct3D 11 / ANGLE", "Программная (без WebGL)"], 0,
        ));
        track!(SettingItem::GpuLabel, label(parent, "Видеокарта", 348, 104, 300, 20));
        self.gpu_combo = track!(SettingItem::GpuCombo, combo(
            parent, ID_GPU, 348, 126, 300,
            &["Системная", "Высокая производительность", "Минимум энергии"], 0,
        ));

        track!(SettingItem::FrameLabel, label(parent, "Кадры", 24, 150, 300, 20));
        self.frame_combo = track!(SettingItem::FrameCombo, combo(
            parent, ID_FRAME, 24, 172, 300,
            &["Системный / VSync", "Низкая латентность", "Без ограничения (эксперимент)"], 0,
        ));
        track!(SettingItem::PriorityLabel, label(parent, "Приоритет", 348, 150, 300, 20));
        self.priority_combo = track!(SettingItem::PriorityCombo, combo(
            parent, ID_PRIORITY, 348, 172, 300,
            &["Обычный", "Выше обычного", "Высокий", "Ниже обычного", "Фоновый"], 0,
        ));

        track!(SettingItem::CacheLabel, label(parent, "Кэш, МБ", 24, 196, 300, 20));
        self.cache_size_edit = track!(SettingItem::CacheEdit, edit(parent, "256", ID_CACHE_SIZE, 24, 218, 300, 28));
        unsafe {
            SendMessageW(self.cache_size_edit, EM_SETLIMITTEXT, 4, 0);
        }
        track!(SettingItem::ThemeLabel, label(parent, "Тема", 348, 196, 300, 20));
        self.theme_combo = track!(SettingItem::ThemeCombo, combo(
            parent, ID_THEME, 348, 218, 300,
            &[
                "Тёплая / оранжевая",
                "Зелёный + синий",
                "Ночная / голубая",
                "Фиолетовая",
                "Лесная",
                "Бордовая",
            ],
            0,
        ));

        self.hardware_check = track!(SettingItem::HardwareCheck, checkbox(parent, "Аппаратное ускорение / WebGL", ID_HARDWARE, 24, 282, 300, true));
        self.webgpu_check = track!(SettingItem::WebgpuCheck, checkbox(parent, "WebGPU (экспериментально)", ID_WEBGPU, 24, 312, 300, false));
        self.low_latency_check = track!(SettingItem::LowLatencyCheck, checkbox(parent, "Низкая латентность ввода", ID_LOW_LATENCY, 24, 342, 300, false));
        self.vsync_check = track!(SettingItem::VsyncCheck, checkbox(parent, "VSync", ID_VSYNC, 24, 372, 300, true));
        self.cache_check = track!(SettingItem::CacheCheck, checkbox(parent, "Постоянный кэш браузера", ID_CACHE, 24, 402, 300, true));

        self.shader_check = track!(SettingItem::ShaderCheck, checkbox(parent, "Кэш шейдеров на диске", ID_SHADER, 348, 282, 300, true));
        self.monitor_check = track!(SettingItem::MonitorCheck, checkbox(parent, "Мониторинг FPS и памяти", ID_MONITOR, 348, 312, 300, true));
        self.background_check = track!(SettingItem::BackgroundCheck, checkbox(parent, "Не ограничивать фоновые задачи", ID_BACKGROUND, 348, 342, 300, false));
        self.unsupported_check = track!(SettingItem::UnsupportedCheck, checkbox(parent, "Игнорировать блокировку GPU (риск)", ID_UNSUPPORTED, 348, 372, 300, false));
        self.resource_saver_check = track!(SettingItem::ResourceSaverCheck, checkbox(parent, "Экономичный режим", ID_RESOURCE_SAVER, 348, 402, 300, true));

        track!(SettingItem::AutoButton, button(parent, "Экономичный профиль", IDAuto, 24, 446, 300, 30));
        track!(SettingItem::SaveButton, button(parent, "Сохранить", IDSave, 348, 446, 300, 30));
        track!(SettingItem::LogButton, button(parent, "Журнал CEF", ID_LOG, 24, 484, 300, 30));
        track!(SettingItem::CancelButton, button(parent, "Отмена", IDCancel, 348, 484, 300, 30));
        let note = track!(SettingItem::Note, label(
            parent,
            "Графические флаги применяются после перезапуска. GPU / кадр — время rAF.",
            24, 522, 700, 32,
        ));
        set_font(note, make_font(12, 400));

        self.all = all;
        self.items = items;
        let mut rect: RECT = unsafe { zeroed() };
        unsafe {
            GetClientRect(parent, &mut rect);
        }
        self.layout(rect);
        self.set_visible(false);
    }

    fn layout(&mut self, available: RECT) -> RECT {
        let width = (available.right - available.left).max(320);
        let height = (available.bottom - available.top).max(240);
        let margin = 24;
        let gap = 24;
        let col_width = ((width - margin * 2 - gap) / 2).max(160);
        let right_x = margin + col_width + gap;
        let compact = height < 600;
        let first_row = if compact { 96 } else { 104 };
        let row_step = if compact { 42 } else { 46 };
        let option_start = if compact { 264 } else { 282 };
        let option_step = if compact { 26 } else { 30 };
        let action_y = if compact { 406 } else { 446 };
        let action2_y = action_y + 38;
        let note_y = action2_y + 38;
        let mut positions = Vec::new();
        macro_rules! put {
            ($item:expr, $x:expr, $y:expr, $w:expr, $h:expr) => {
                positions.push(($item, RECT {
                    left: $x,
                    top: $y,
                    right: $x + $w,
                    bottom: $y + $h,
                }));
            };
        }
        put!(SettingItem::Title, margin, 14, (width - margin * 2 - 48).max(120), 28);
        put!(SettingItem::Close, width - margin - 32, 14, 32, 28);
        put!(SettingItem::ProfileLabel, margin, 58, 120, 20);
        put!(SettingItem::ProfileEdit, margin + 130, 54, (width - margin * 2 - 130).max(100), 30);

        put!(SettingItem::BackendLabel, margin, first_row, col_width, 20);
        put!(SettingItem::BackendCombo, margin, first_row + 22, col_width, 28);
        put!(SettingItem::GpuLabel, right_x, first_row, col_width, 20);
        put!(SettingItem::GpuCombo, right_x, first_row + 22, col_width, 28);
        put!(SettingItem::FrameLabel, margin, first_row + row_step, col_width, 20);
        put!(SettingItem::FrameCombo, margin, first_row + row_step + 22, col_width, 28);
        put!(SettingItem::PriorityLabel, right_x, first_row + row_step, col_width, 20);
        put!(SettingItem::PriorityCombo, right_x, first_row + row_step + 22, col_width, 28);
        put!(SettingItem::CacheLabel, margin, first_row + row_step * 2, col_width, 20);
        put!(SettingItem::CacheEdit, margin, first_row + row_step * 2 + 22, col_width, 28);
        put!(SettingItem::ThemeLabel, right_x, first_row + row_step * 2, col_width, 20);
        put!(SettingItem::ThemeCombo, right_x, first_row + row_step * 2 + 22, col_width, 28);

        let left_checks = [
            SettingItem::HardwareCheck,
            SettingItem::WebgpuCheck,
            SettingItem::LowLatencyCheck,
            SettingItem::VsyncCheck,
            SettingItem::CacheCheck,
        ];
        let right_checks = [
            SettingItem::ShaderCheck,
            SettingItem::MonitorCheck,
            SettingItem::BackgroundCheck,
            SettingItem::UnsupportedCheck,
            SettingItem::ResourceSaverCheck,
        ];
        for (index, item) in left_checks.iter().enumerate() {
            put!(*item, margin, option_start + index as i32 * option_step, col_width, 22);
        }
        for (index, item) in right_checks.iter().enumerate() {
            put!(*item, right_x, option_start + index as i32 * option_step, col_width, 22);
        }
        put!(SettingItem::AutoButton, margin, action_y, col_width, 30);
        put!(SettingItem::SaveButton, right_x, action_y, col_width, 30);
        put!(SettingItem::LogButton, margin, action2_y, col_width, 30);
        put!(SettingItem::CancelButton, right_x, action2_y, col_width, 30);
        put!(SettingItem::Note, margin, note_y, (width - margin * 2).max(120), 32);

        for (hwnd, item) in &self.items {
            if let Some((_, rect)) = positions.iter().find(|(candidate, _)| candidate == item) {
                unsafe {
                    MoveWindow(*hwnd, rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top, FALSE);
                }
            }
        }
        available
    }

    fn set_visible(&self, visible: bool) {
        for hwnd in &self.all {
            set_visible(*hwnd, visible);
        }
    }

    fn populate(&mut self, profile: &GameProfile, theme: UiTheme) {
        self.profile = profile.clone();
        self.theme = theme;
        set_window_text(self.name_edit, &profile.name);
        let backend = match profile.graphics_backend {
            GraphicsBackend::Auto => 0,
            GraphicsBackend::D3D11 => 1,
            GraphicsBackend::Software => 2,
        };
        let gpu = match profile.gpu_preference {
            GpuPreference::System => 0,
            GpuPreference::HighPerformance => 1,
            GpuPreference::MinimumPower => 2,
        };
        let frame = match profile.frame_mode {
            FrameMode::System => 0,
            FrameMode::LowLatency => 1,
            FrameMode::Uncapped => 2,
        };
        let priority = match profile.process_priority {
            ProcessPriority::Normal => 0,
            ProcessPriority::AboveNormal => 1,
            ProcessPriority::High => 2,
            ProcessPriority::BelowNormal => 3,
            ProcessPriority::Idle => 4,
        };
        unsafe {
            SendMessageW(self.backend_combo, CB_SETCURSEL, backend, 0);
            SendMessageW(self.gpu_combo, CB_SETCURSEL, gpu, 0);
            SendMessageW(self.frame_combo, CB_SETCURSEL, frame, 0);
            SendMessageW(self.priority_combo, CB_SETCURSEL, priority, 0);
            SendMessageW(self.theme_combo, CB_SETCURSEL, theme.index(), 0);
        }
        set_check(self.vsync_check, profile.vsync);
        set_check(self.low_latency_check, profile.low_latency);
        set_check(self.hardware_check, profile.hardware_acceleration);
        set_check(self.webgpu_check, profile.webgpu);
        set_check(self.cache_check, profile.cache_enabled);
        set_check(self.shader_check, profile.shader_cache_enabled);
        set_check(self.monitor_check, profile.monitor);
        set_check(self.background_check, profile.disable_background_throttling);
        set_check(self.unsupported_check, profile.allow_unsupported_gpu);
        set_check(self.resource_saver_check, profile.resource_saver);
        set_window_text(self.cache_size_edit, &profile.cache_size_mb.to_string());
    }

    fn selected_theme(&self) -> UiTheme {
        UiTheme::from_index(combo_index(self.theme_combo))
    }

    fn read_profile(&self) -> Result<GameProfile, String> {
        let mut profile = self.profile.clone();
        profile.name = window_text(self.name_edit);
        profile.graphics_backend = match combo_index(self.backend_combo) {
            1 => GraphicsBackend::D3D11,
            2 => GraphicsBackend::Software,
            _ => GraphicsBackend::Auto,
        };
        profile.gpu_preference = match combo_index(self.gpu_combo) {
            1 => GpuPreference::HighPerformance,
            2 => GpuPreference::MinimumPower,
            _ => GpuPreference::System,
        };
        profile.frame_mode = match combo_index(self.frame_combo) {
            1 => FrameMode::LowLatency,
            2 => FrameMode::Uncapped,
            _ => FrameMode::System,
        };
        profile.process_priority = match combo_index(self.priority_combo) {
            1 => ProcessPriority::AboveNormal,
            2 => ProcessPriority::High,
            3 => ProcessPriority::BelowNormal,
            4 => ProcessPriority::Idle,
            _ => ProcessPriority::Normal,
        };
        profile.vsync = get_check(self.vsync_check);
        profile.low_latency = get_check(self.low_latency_check);
        profile.hardware_acceleration = get_check(self.hardware_check);
        profile.webgpu = get_check(self.webgpu_check);
        profile.cache_enabled = get_check(self.cache_check);
        profile.shader_cache_enabled = get_check(self.shader_check);
        profile.monitor = get_check(self.monitor_check);
        profile.disable_background_throttling = get_check(self.background_check);
        profile.allow_unsupported_gpu = get_check(self.unsupported_check);
        profile.resource_saver = get_check(self.resource_saver_check);
        profile.cache_size_mb = window_text(self.cache_size_edit)
            .trim()
            .parse::<u32>()
            .map_err(|_| "Размер кэша должен быть целым числом мегабайт".to_string())?;
        profile.validate().map_err(|error| localize_error(&error))?;
        Ok(profile)
    }

    fn auto_preset(&mut self) {
        let mut profile = self.profile.clone();
        profile.apply_preset(Preset::Efficient);
        self.populate(&profile, self.theme);
    }
}
