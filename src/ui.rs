#![cfg(windows)]
#![allow(non_snake_case, static_mut_refs)]

use std::ffi::c_void;
use std::mem::zeroed;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use crate::cef::CefApi;
use crate::model::*;
use crate::process;
use crate::win32::*;

const TITLE_HEIGHT: i32 = 44;
const STATS_BAR_HEIGHT: i32 = 78;
const SIDEBAR_WIDTH: i32 = 292;
const CARD_HEIGHT: i32 = 104;
const CARD_GAP: i32 = 12;
const MAX_VISIBLE_CARDS: usize = 6;
const TIMER_ID: usize = 1;
const SETTINGS_BUTTON_CLASS: &str = "VortexSettingsButton";
const MAIN_CLASS: &str = "VortexMainWindow";
const SETTINGS_CLASS: &str = "VortexSettingsWindow";

static mut APP_STATE: *mut App = null_mut();
static mut SETTINGS_STATE: *mut SettingsDialog = null_mut();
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
    unsafe {
        SendMessageW(hwnd, WM_SETFONT, font as WPARAM, TRUE as LPARAM);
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
    unsafe {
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
    }
}

fn button(parent: HWND, text: &str, id: i32, x: i32, y: i32, width: i32, height: i32) -> HWND {
    let hwnd = control(parent, "BUTTON", text, id, x, y, width, height, BS_PUSHBUTTON | WS_TABSTOP);
    set_font(hwnd, make_font(15, 400));
    hwnd
}

fn label(parent: HWND, text: &str, x: i32, y: i32, width: i32, height: i32) -> HWND {
    control(parent, "STATIC", text, 0, x, y, width, height, SS_LEFT)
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

fn draw_text(dc: HDC, x: i32, y: i32, text: &str, font: HFONT, color: u32, max_width: i32) {
    // Win32 GDI has no automatic ellipsis for TextOutW. Keep card labels
    // bounded without clipping other controls or allocating a large surface.
    let max_chars = (max_width.max(0) as usize / 8).max(1);
    let shortened: String = text.chars().take(max_chars).collect();
    let text = wide(&shortened);
    unsafe {
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, color);
        SelectObject(dc, font as HGDIOBJ);
        TextOutW(dc, x, y, text.as_ptr(), text.len() as i32 - 1);
    }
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
    set_font(hwnd, make_font(16, 400));
    hwnd
}

fn checkbox(parent: HWND, text: &str, id: i32, x: i32, y: i32, checked: bool) -> HWND {
    let hwnd = control(
        parent,
        "BUTTON",
        text,
        id,
        x,
        y,
        360,
        24,
        BS_AUTOCHECKBOX | WS_TABSTOP,
    );
    set_check(hwnd, checked);
    set_font(hwnd, make_font(15, 400));
    hwnd
}

fn combo(parent: HWND, id: i32, x: i32, y: i32, width: i32, items: &[&str], selected: usize) -> HWND {
    let hwnd = control(
        parent,
        "COMBOBOX",
        "",
        id,
        x,
        y,
        width,
        220,
        CBS_DROPDOWNLIST | WS_VSCROLL | WS_TABSTOP,
    );
    for item in items {
        let item = wide(item);
        unsafe {
            SendMessageW(hwnd, CB_ADDSTRING, 0, item.as_ptr() as LPARAM);
        }
    }
    unsafe {
        SendMessageW(hwnd, CB_SETCURSEL, selected as WPARAM, 0);
    }
    set_font(hwnd, make_font(15, 400));
    hwnd
}

fn set_check(hwnd: HWND, checked: bool) {
    unsafe {
        SendMessageW(hwnd, BM_SETCHECK, if checked { BST_CHECKED } else { BST_UNCHECKED }, 0);
    }
}

fn get_check(hwnd: HWND) -> bool {
    unsafe { SendMessageW(hwnd, BM_GETCHECK, 0, 0) == BST_CHECKED as LRESULT }
}

fn combo_index(hwnd: HWND) -> usize {
    let result = unsafe { SendMessageW(hwnd, CB_GETCURSEL, 0, 0) };
    if result < 0 { 0 } else { result as usize }
}

fn show(hwnd: HWND) {
    unsafe {
        ShowWindow(hwnd, SW_SHOWNORMAL);
    }
}

fn hide(hwnd: HWND) {
    unsafe {
        ShowWindow(hwnd, SW_HIDE);
    }
}

fn register_classes() -> bool {
    if unsafe { CLASSES_REGISTERED } {
        return true;
    }
    let main_class = wide(MAIN_CLASS);
    let settings_class = wide(SETTINGS_BUTTON_CLASS);
    let dialog_class = wide(SETTINGS_CLASS);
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
        lpszClassName: main_class.as_ptr(),
    };
    // Keep the class name alive for the duration of registration.
    let settings_button_name = wide(SETTINGS_BUTTON_CLASS);
    let settings_button = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(settings_button_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance(),
        hIcon: null_mut(),
        hCursor: cursor,
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: settings_button_name.as_ptr(),
    };
    let dialog = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(settings_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance(),
        hIcon: null_mut(),
        hCursor: cursor,
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: dialog_class.as_ptr(),
    };
    unsafe {
        if RegisterClassW(&main) == 0 || RegisterClassW(&settings_button) == 0 || RegisterClassW(&dialog) == 0 {
            return false;
        }
        CLASSES_REGISTERED = true;
    }
    true
}

pub fn run(mut api: CefApi, mut store: ProfileStore, profile: GameProfile, allow_no_sandbox: bool) -> i32 {
    let data_dir = data_directory();
    let app = Box::new(App {
        api,
        store,
        profile,
        hwnd: null_mut(),
        browser_hwnd: null_mut(),
        min_button: null_mut(),
        fullscreen_button: null_mut(),
        close_button: null_mut(),
        settings_button: null_mut(),
        library_button: null_mut(),
        launch_url: null_mut(),
        launch_button: null_mut(),
        launch_hint: null_mut(),
        launch_title: null_mut(),
        paste_button: null_mut(),
        card_rects: Vec::new(),
        metrics: UiMetrics::default(),
        font: make_font(16, 400),
        title_font: make_font(18, 700),
        data_dir,
        allow_no_sandbox,
        cef_initialized: false,
        active_switches: String::new(),
        closing: false,
        returning_to_library: false,
        launch_mode: true,
        fullscreen: false,
        saved_rect: RECT::default(),
        last_fullscreen: false,
        last_title: String::new(),
        last_update: Instant::now(),
        quit_code: 0,
    });
    let mut app = app;
    if !register_classes() {
        return 1;
    }
    unsafe {
        APP_STATE = (&mut *app) as *mut App;
    }
    let class = wide(MAIN_CLASS);
    let title = wide("Vortex");
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            100,
            100,
            1280,
            720,
            null_mut(),
            null_mut(),
            instance(),
            null_mut(),
        )
    };
    if hwnd.is_null() {
        unsafe { APP_STATE = null_mut() };
        return 1;
    }
    app.hwnd = hwnd;
    app.create_controls();
    unsafe {
        ShowWindow(hwnd, SW_SHOWNORMAL);
        UpdateWindow(hwnd);
        SetTimer(hwnd, TIMER_ID, 250, None);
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
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    unsafe {
        KillTimer(hwnd, TIMER_ID);
    }
    if app.api.stats().browser_ready != 0 {
        app.api.close_browser(true);
        for _ in 0..20 {
            if app.api.stats().browser_ready == 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    app.api.shutdown();
    unsafe {
        APP_STATE = null_mut();
    }
    app.quit_code
}

fn data_directory() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
        });
    base.join("Vortex")
}

#[derive(Default)]
struct UiMetrics {
    fps: i32,
    frame_time_ms: f64,
    input_latency_ms: f64,
    cpu_percent: Option<f32>,
    gpu_percent: Option<f32>,
    ram_percent: Option<f32>,
    memory_mb: u64,
    process_count: usize,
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
    settings_button: HWND,
    library_button: HWND,
    launch_url: HWND,
    launch_button: HWND,
    launch_hint: HWND,
    launch_title: HWND,
    paste_button: HWND,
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
    fullscreen: bool,
    saved_rect: RECT,
    last_fullscreen: bool,
    last_title: String,
    last_update: Instant,
    quit_code: i32,
}

impl App {
    fn create_controls(&mut self) {
        let w = 1280;
        self.min_button = button(self.hwnd, "—", IDMinimum, w - 156, 8, 36, 28);
        self.fullscreen_button = button(self.hwnd, "□", IDFullscreen, w - 112, 8, 36, 28);
        self.close_button = button(self.hwnd, "×", IDClose, w - 68, 8, 36, 28);
        self.library_button = button(self.hwnd, "Library", IDLibrary, w - 300, 8, 132, 28);
        hide(self.library_button);
        let class = wide(SETTINGS_BUTTON_CLASS);
        self.settings_button = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                wide("Settings").as_ptr(),
                WS_CHILD | WS_VISIBLE,
                18,
                650,
                48,
                48,
                self.hwnd,
                null_mut(),
                instance(),
                null_mut(),
            )
        };
        self.launch_title = label(self.hwnd, "YOUR GAMES, NATIVE.", 330, 154, 700, 28);
        self.launch_hint = label(
            self.hwnd,
            "Paste an HTTP(S) link. Vortex saves a card and opens it without browser tabs.",
            330,
            192,
            850,
            24,
        );
        self.launch_url = edit(self.hwnd, "", IDEditUrl, 330, 244, 660, 40);
        self.paste_button = button(self.hwnd, "Paste link", IDPaste, 1000, 244, 110, 40);
        self.launch_button = button(self.hwnd, "Open game", IDLaunch, 1120, 244, 130, 40);
        set_font(self.launch_title, self.title_font);
        set_font(self.launch_hint, self.font);
        set_font(self.library_button, self.font);
        set_font(self.launch_url, self.font);
        set_font(self.paste_button, self.font);
        set_font(self.launch_button, self.font);
        self.layout();
    }

    fn layout(&mut self) {
        let mut rect: RECT = unsafe { zeroed() };
        unsafe {
            GetClientRect(self.hwnd, &mut rect);
        }
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        let content_x = SIDEBAR_WIDTH + 28;
        let content_width = (w - content_x - 28).max(360);
        let controls_width = content_width.min(920);
        let start_x = content_x + (content_width - controls_width) / 2;
        let input_width = (controls_width - 250).max(180);

        self.card_rects.clear();
        if self.launch_mode {
            let cards: Vec<(String, String)> = self
                .store
                .profiles()
                .values()
                .filter(|profile| !profile.url.is_empty())
                .map(|profile| (profile.name.clone(), profile.url.clone()))
                .collect();
            for (index, (name, url)) in cards.iter().enumerate().take(MAX_VISIBLE_CARDS) {
                let top = 112 + index as i32 * (CARD_HEIGHT + CARD_GAP);
                self.card_rects.push((
                    name.clone(),
                    url.clone(),
                    RECT {
                        left: 18,
                        top,
                        right: SIDEBAR_WIDTH - 18,
                        bottom: top + CARD_HEIGHT,
                    },
                ));
            }
        }

        unsafe {
            MoveWindow(self.min_button, w - 156, 8, 36, 28, TRUE);
            MoveWindow(self.fullscreen_button, w - 112, 8, 36, 28, TRUE);
            MoveWindow(self.close_button, w - 68, 8, 36, 28, TRUE);
            MoveWindow(self.library_button, w - 300, 8, 132, 28, TRUE);
            MoveWindow(self.settings_button, 18, h - 62, 48, 48, TRUE);
            if self.launch_mode {
                MoveWindow(self.launch_title, start_x, 154, controls_width, 28, TRUE);
                MoveWindow(self.launch_hint, start_x, 192, controls_width, 24, TRUE);
                MoveWindow(self.launch_url, start_x, 244, input_width, 40, TRUE);
                MoveWindow(self.paste_button, start_x + input_width + 10, 244, 110, 40, TRUE);
                MoveWindow(self.launch_button, start_x + input_width + 130, 244, 110, 40, TRUE);
            }
            if self.browser_hwnd.is_null() {
                self.browser_hwnd = self.api.browser_hwnd();
            }
            if !self.browser_hwnd.is_null() && self.api.stats().browser_ready != 0 {
                MoveWindow(
                    self.browser_hwnd,
                    0,
                    TITLE_HEIGHT,
                    w,
                    (h - TITLE_HEIGHT - STATS_BAR_HEIGHT).max(1),
                    TRUE,
                );
            }
        }
    }

    fn show_launch(&mut self) {
        self.launch_mode = true;
        hide(self.library_button);
        for hwnd in [
            self.launch_title,
            self.launch_hint,
            self.launch_url,
            self.paste_button,
            self.launch_button,
        ] {
            show(hwnd);
        }
        unsafe {
            SetFocus(self.launch_url);
        }
        self.layout();
    }

    fn hide_launch(&mut self) {
        self.launch_mode = false;
        self.returning_to_library = false;
        show(self.library_button);
        self.card_rects.clear();
        for hwnd in [
            self.launch_title,
            self.launch_hint,
            self.launch_url,
            self.paste_button,
            self.launch_button,
        ] {
            hide(hwnd);
        }
    }

    fn paste_url(&mut self) {
        if !self.launch_mode {
            return;
        }
        unsafe {
            SendMessageW(self.launch_url, WM_PASTE, 0, 0);
            SetFocus(self.launch_url);
        }
        let url = window_text(self.launch_url);
        if !url.trim().is_empty() {
            self.add_url(&url);
        }
    }

    fn add_url(&mut self, url: &str) {
        let normalized = match normalize_url(url) {
            Ok(url) => url,
            Err(error) => {
                message_box(self.hwnd, &error, "Vortex", MB_ICONWARNING);
                return;
            }
        };
        if let Err(error) = self.store.profile_for_url(&normalized) {
            message_box(self.hwnd, &error, "Vortex profiles", MB_ICONERROR);
            return;
        }
        set_window_text(
            self.launch_hint,
            "Card saved locally. Click Open game when you are ready.",
        );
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

    fn ensure_cef_initialized(&mut self) -> Result<(), String> {
        if self.cef_initialized {
            return Ok(());
        }
        if !self.api.sandbox_available() && !self.allow_no_sandbox {
            return Err("CEF sandbox support is unavailable. Refusing to start unsandboxed.".into());
        }
        let cache = self.data_dir.join("Cache");
        let root = self.data_dir.join("User Data");
        let log = self.data_dir.join("cef.log");
        std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let switches = self.profile.to_switches().join("\n");
        self.api.initialize(&cache, &root, &log, &switches, self.allow_no_sandbox)?;
        self.active_switches = switches;
        self.cef_initialized = true;
        if let Err(error) = process::set_priority(self.profile.process_priority) {
            message_box(self.hwnd, &error, "Vortex", MB_ICONWARNING);
        }
        // Windows documents that this preference is applied when the process starts.
        // It is applied here for the next launch; the current CEF GPU process is not
        // falsely reported as having changed adapters.
        if let Err(error) = process::apply_gpu_preference(self.profile.gpu_preference) {
            message_box(self.hwnd, &error, "Vortex GPU preference", MB_ICONWARNING);
        }
        Ok(())
    }

    fn launch(&mut self, url: &str) {
        let normalized = match normalize_url(url) {
            Ok(url) => url,
            Err(error) => {
                message_box(self.hwnd, &error, "Vortex", MB_ICONWARNING);
                return;
            }
        };
        let profile = match self.store.profile_for_url(&normalized) {
            Ok(profile) => profile,
            Err(error) => {
                message_box(self.hwnd, &error, "Vortex profiles", MB_ICONERROR);
                return;
            }
        };
        let switches = profile.to_switches().join("\n");
        if self.cef_initialized && switches != self.active_switches {
            message_box(
                self.hwnd,
                "This profile changes Chromium launch flags. Close Vortex and start it again to apply the profile. Your current game was not replaced.",
                "Restart required",
                MB_ICONINFORMATION,
            );
            return;
        }
        if let Err(error) = self.ensure_cef_initialized() {
            message_box(self.hwnd, &error, "Vortex CEF", MB_ICONERROR);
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
            message_box(self.hwnd, &error, "Vortex CEF", MB_ICONERROR);
            return;
        }
        self.profile = profile;
        self.hide_launch();
        self.last_title.clear();
        self.last_fullscreen = false;
        self.layout();
    }

    fn show_library(&mut self) {
        if self.launch_mode || self.returning_to_library || self.closing {
            return;
        }
        self.returning_to_library = true;
        if self.api.stats().browser_ready != 0 {
            // Force-close only this CEF browser; the CEF process and saved
            // profiles stay alive so another card can be opened immediately.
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
        self.show_launch();
    }

    fn request_close(&mut self) {
        if self.closing {
            return;
        }
        self.closing = true;
        if self.api.stats().browser_ready != 0 {
            self.api.close_browser(false);
        } else {
            unsafe {
                DestroyWindow(self.hwnd);
            }
        }
    }

    fn toggle_fullscreen(&mut self) {
        if self.fullscreen {
            let rect = self.saved_rect;
            unsafe {
                SetWindowPos(
                    self.hwnd,
                    null_mut(),
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                ShowWindow(self.hwnd, SW_RESTORE);
            }
            self.fullscreen = false;
        } else {
            unsafe {
                GetWindowRect(self.hwnd, &mut self.saved_rect);
                let mut work: RECT = zeroed();
                if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut RECT as *mut c_void, FALSE) == FALSE {
                    work = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
                }
                SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST_VALUE as HWND,
                    0,
                    0,
                    work.right - work.left,
                    work.bottom - work.top,
                    SWP_SHOWWINDOW,
                );
            }
            self.fullscreen = true;
        }
        self.last_fullscreen = self.fullscreen;
        self.layout();
    }

    fn on_timer(&mut self) {
        let stats = self.api.stats();
        if stats.browser_ready != 0 {
            if self.browser_hwnd.is_null() {
                self.browser_hwnd = self.api.browser_hwnd();
            }
            let title = self.api.title();
            if !title.is_empty() && title != self.last_title {
                self.last_title = title.clone();
                set_window_text(self.hwnd, &format!("{}  —  Vortex", title));
            }
            if stats.fullscreen != self.last_fullscreen as i32 {
                // Web content fullscreen is reflected in the native window as well.
                self.last_fullscreen = stats.fullscreen != 0;
                if self.last_fullscreen != self.fullscreen {
                    self.toggle_fullscreen();
                }
            }
        }
        if self.returning_to_library && !self.closing && stats.browser_ready == 0 {
            self.finish_library();
            return;
        }
        if self.closing && stats.browser_ready == 0 {
            unsafe {
                DestroyWindow(self.hwnd);
            }
            return;
        }
        if self.last_update.elapsed() >= Duration::from_millis(500) {
            self.last_update = Instant::now();
            self.metrics = UiMetrics {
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
                process_count: process::process_count(),
            };
            unsafe {
                InvalidateRect(self.hwnd, null(), FALSE);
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
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        fill_rect(dc, rect, RGB_WARM_BACKGROUND);
        fill_rect(
            dc,
            RECT { left: 0, top: 0, right: w, bottom: TITLE_HEIGHT },
            RGB_WARM_PANEL,
        );
        fill_rect(
            dc,
            RECT { left: 0, top: TITLE_HEIGHT, right: w, bottom: TITLE_HEIGHT + 1 },
            RGB_WARM_BORDER,
        );
        draw_text(dc, 20, 10, "Vortex", self.title_font, RGB_WARM_TEXT, 150);
        draw_text(
            dc,
            112,
            14,
            "NATIVE GAME LIBRARY",
            self.font,
            RGB_WARM_MUTED,
            260,
        );

        if self.launch_mode {
            fill_rect(
                dc,
                RECT {
                    left: 0,
                    top: TITLE_HEIGHT,
                    right: SIDEBAR_WIDTH,
                    bottom: (h - STATS_BAR_HEIGHT).max(TITLE_HEIGHT),
                },
                RGB_WARM_SIDEBAR,
            );
            draw_text(dc, 24, 68, "YOUR GAMES", self.title_font, RGB_WARM_TEXT, 240);
            draw_text(dc, 24, 94, "Saved locally", self.font, RGB_WARM_MUTED, 240);
            if self.card_rects.is_empty() {
                draw_text(
                    dc,
                    24,
                    142,
                    "No saved games yet",
                    self.font,
                    RGB_WARM_TEXT,
                    240,
                );
                draw_text(
                    dc,
                    24,
                    174,
                    "Paste a link to create",
                    self.font,
                    RGB_WARM_MUTED,
                    240,
                );
                draw_text(
                    dc,
                    24,
                    198,
                    "your first card.",
                    self.font,
                    RGB_WARM_MUTED,
                    240,
                );
            }
            for (name, url, card) in &self.card_rects {
                fill_rect(dc, *card, RGB_WARM_CARD);
                fill_rect(
                    dc,
                    RECT {
                        left: card.left,
                        top: card.top,
                        right: card.left + 5,
                        bottom: card.bottom,
                    },
                    RGB_WARM_ACCENT,
                );
                draw_text(dc, card.left + 18, card.top + 15, name, self.title_font, RGB_WARM_TEXT, card.right - card.left - 34);
                let host = url
                    .split_once("://")
                    .map(|(_, rest)| rest)
                    .unwrap_or(url)
                    .split(|c| matches!(c, '/' | '?' | '#'))
                    .next()
                    .unwrap_or(url);
                draw_text(dc, card.left + 18, card.top + 49, host, self.font, RGB_WARM_MUTED, card.right - card.left - 34);
                draw_text(dc, card.left + 18, card.top + 76, "Saved game  ·  Click to open", self.font, RGB_WARM_ACCENT, card.right - card.left - 34);
            }
            draw_text(
                dc,
                SIDEBAR_WIDTH + 28,
                104,
                "NATIVE CEF RUNTIME  /  LOCAL PROFILES  /  SANDBOXED",
                self.font,
                RGB_WARM_MUTED,
                w - SIDEBAR_WIDTH - 56,
            );
        }

        // The bottom strip stays outside the CEF child window, so it remains
        // visible while a game is running and never covers the page content.
        let bar_top = h - STATS_BAR_HEIGHT;
        fill_rect(
            dc,
            RECT { left: 0, top: bar_top, right: w, bottom: h },
            RGB_WARM_PANEL,
        );
        fill_rect(
            dc,
            RECT { left: 0, top: bar_top, right: w, bottom: bar_top + 1 },
            RGB_WARM_BORDER,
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
                    format!("{:.1} ms", self.metrics.frame_time_ms)
                } else {
                    "—".to_string()
                }
            });
        let ram = self
            .metrics
            .ram_percent
            .map(|value| format!("{value:.0}%  ·  {} MB", self.metrics.memory_mb))
            .unwrap_or_else(|| format!("—  ·  {} MB", self.metrics.memory_mb));
        let values = [fps, cpu, gpu, ram];
        let labels = ["FPS", "CPU", "GPU FRAME", "RAM"];
        let first_x = 90;
        let column_width = ((w - first_x - 18) / 4).max(1);
        for (index, (label, value)) in labels.iter().zip(values.iter()).enumerate() {
            let x = first_x + index as i32 * column_width;
            if index > 0 {
                fill_rect(
                    dc,
                    RECT { left: x - 12, top: bar_top + 14, right: x - 11, bottom: h - 14 },
                    RGB_WARM_BORDER,
                );
            }
            draw_text(dc, x, bar_top + 12, label, self.font, RGB_WARM_MUTED, column_width - 20);
            draw_text(dc, x, bar_top + 39, value, self.title_font, RGB_WARM_TEXT, column_width - 20);
        }
        unsafe {
            EndPaint(self.hwnd, &paint);
        }
    }

    fn hit_test(&self, lparam: LPARAM) -> i32 {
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
            return if point.y < rect.top + border { HTTOPLEFT } else if point.y > rect.bottom - border { HTBOTTOMLEFT } else { HTLEFT };
        }
        if point.x > rect.right - border {
            return if point.y < rect.top + border { HTTOPRIGHT } else if point.y > rect.bottom - border { HTBOTTOMRIGHT } else { HTRIGHT };
        }
        if point.y < rect.top + border {
            return HTTOP;
        }
        if point.y > rect.bottom - border {
            return HTBOTTOM;
        }
        if point.y < rect.top + TITLE_HEIGHT {
            HTCAPTION
        } else {
            HTCLIENT
        }
    }

    fn open_settings(&mut self) {
        if unsafe { !SETTINGS_STATE.is_null() } {
            return;
        }
        let mut dialog = Box::new(SettingsDialog::new(
            self.hwnd,
            self.profile.clone(),
            self.store.path().to_path_buf(),
        ));
        unsafe {
            SETTINGS_STATE = (&mut *dialog) as *mut SettingsDialog;
        }
        if !dialog.create() {
            unsafe {
                SETTINGS_STATE = null_mut();
            }
            return;
        }
        // The window procedure owns this allocation until WM_DESTROY.
        let _ = Box::into_raw(dialog);
    }

    fn profile_saved(&mut self, pointer: LPARAM) {
        if pointer == 0 {
            return;
        }
        let profile = unsafe { Box::from_raw(pointer as *mut GameProfile) };
        if let Err(error) = self.store.upsert((*profile).clone()) {
            message_box(self.hwnd, &error, "Vortex profiles", MB_ICONERROR);
            return;
        }
        if let Err(error) = process::set_priority(profile.process_priority) {
            message_box(self.hwnd, &error, "Vortex", MB_ICONWARNING);
        }
        if let Err(error) = process::apply_gpu_preference(profile.gpu_preference) {
            message_box(self.hwnd, &error, "Vortex GPU preference", MB_ICONWARNING);
        }
        let switches = profile.to_switches().join("\n");
        self.profile = (*profile).clone();
        self.layout();
        unsafe {
            InvalidateRect(self.hwnd, null(), FALSE);
        }
        if self.cef_initialized && switches != self.active_switches {
            message_box(
                self.hwnd,
                "Profile saved. Restart Vortex to apply its Chromium graphics flags.",
                "Restart required",
                MB_ICONINFORMATION,
            );
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.font as HGDIOBJ);
            DeleteObject(self.title_font as HGDIOBJ);
        }
    }
}

unsafe extern "system" fn app_wnd_proc(hwnd: HWND, message: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if APP_STATE.is_null() {
        return DefWindowProcW(hwnd, message, wparam, lparam);
    }
    let app = &mut *APP_STATE;
    match message {
        WM_CLOSE => {
            if app.returning_to_library || app.closing {
                // CEF sends this notification during its close handshake.
                app.api.try_close_browser();
            } else {
                app.request_close();
            }
            0
        }
        WM_DESTROY => {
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
            }
            0
        }
        WM_LBUTTONDOWN => {
            if app.launch_mode {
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
                    if app.fullscreen {
                        app.toggle_fullscreen();
                    } else {
                        app.request_close();
                    }
                    0
                }
                _ if control && wparam == b'O' as usize => {
                    app.open_settings();
                    0
                }
                _ if control && wparam == b'V' as usize => {
                    app.paste_url();
                    0
                }
                _ if control && wparam == b'L' as usize => {
                    if app.launch_mode {
                        unsafe {
                            SetFocus(app.launch_url);
                        }
                    }
                    0
                }
                _ if control && wparam == b'B' as usize => {
                    app.show_library();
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
        WM_NCHITTEST => app.hit_test(lparam) as LRESULT,
        WM_SYSCOMMAND => {
            match wparam & 0xfff0 {
                SC_CLOSE => app.request_close(),
                SC_MINIMIZE => {
                    ShowWindow(hwnd, SW_SHOWMINIMIZED);
                }
                SC_MAXIMIZE | SC_RESTORE => app.toggle_fullscreen(),
                _ => return DefWindowProcW(hwnd, message, wparam, lparam),
            }
            0
        }
        WM_COMMAND => {
            let id = (wparam & 0xffff) as i32;
            let notification = (wparam >> 16) as u32;
            if notification == BN_CLICKED {
                match id {
                    IDClose => app.request_close(),
                    IDMinimum => {
                        ShowWindow(hwnd, SW_SHOWMINIMIZED);
                    }
                    IDFullscreen => app.toggle_fullscreen(),
                    IDSettings => app.open_settings(),
                    IDLibrary => app.show_library(),
                    IDPaste => app.paste_url(),
                    IDLaunch => {
                        let url = window_text(app.launch_url);
                        app.launch(&url);
                    }
                    _ => return DefWindowProcW(hwnd, message, wparam, lparam),
                }
            } else {
                return DefWindowProcW(hwnd, message, wparam, lparam);
            }
            0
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
        WM_APP_PROFILE_SAVED => {
            app.profile_saved(lparam);
            0
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

unsafe extern "system" fn settings_button_wnd_proc(hwnd: HWND, message: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_PAINT => {
            let mut paint: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(hwnd, &mut paint);
            if !dc.is_null() {
                let brush = CreateSolidBrush(RGB_WARM_ACCENT);
                let old_brush = SelectObject(dc, brush as HGDIOBJ);
                Ellipse(dc, 2, 2, 46, 46);
                SelectObject(dc, old_brush);
                DeleteObject(brush);
                SetBkMode(dc, TRANSPARENT);
                SetTextColor(dc, RGB_WARM_ON_ACCENT);
                let text = wide("V");
                TextOutW(dc, 20, 13, text.as_ptr(), 1);
                EndPaint(hwnd, &paint);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let parent = GetParent(hwnd);
            PostMessageW(parent, WM_APP_SETTINGS, 0, 0);
            0
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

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

struct SettingsDialog {
    parent: HWND,
    profile: GameProfile,
    path: PathBuf,
    hwnd: HWND,
    name_edit: HWND,
    backend_combo: HWND,
    gpu_combo: HWND,
    frame_combo: HWND,
    vsync_check: HWND,
    low_latency_check: HWND,
    hardware_check: HWND,
    webgpu_check: HWND,
    priority_combo: HWND,
    cache_check: HWND,
    shader_check: HWND,
    cache_size_edit: HWND,
    monitor_check: HWND,
    background_check: HWND,
    unsupported_check: HWND,
}

impl SettingsDialog {
    fn new(parent: HWND, profile: GameProfile, path: PathBuf) -> Self {
        Self {
            parent,
            profile,
            path,
            hwnd: null_mut(),
            name_edit: null_mut(),
            backend_combo: null_mut(),
            gpu_combo: null_mut(),
            frame_combo: null_mut(),
            vsync_check: null_mut(),
            low_latency_check: null_mut(),
            hardware_check: null_mut(),
            webgpu_check: null_mut(),
            priority_combo: null_mut(),
            cache_check: null_mut(),
            shader_check: null_mut(),
            cache_size_edit: null_mut(),
            monitor_check: null_mut(),
            background_check: null_mut(),
            unsupported_check: null_mut(),
        }
    }

    fn create(&mut self) -> bool {
        let class = wide(SETTINGS_CLASS);
        let title = wide("Vortex settings");
        self.hwnd = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME,
                160,
                80,
                660,
                820,
                null_mut(),
                null_mut(),
                instance(),
                null_mut(),
            )
        };
        if self.hwnd.is_null() {
            return false;
        }
        unsafe {
            EnableWindow(self.parent, FALSE);
        }
        self.build_controls();
        self.populate();
        show(self.hwnd);
        unsafe {
            SetForegroundWindow(self.hwnd);
        }
        true
    }

    fn build_controls(&mut self) {
        let title = label(self.hwnd, "PROFILE & RUNTIME", 24, 18, 500, 26);
        set_font(title, make_font(18, 700));
        label(self.hwnd, "Profile name", 24, 62, 150, 24);
        self.name_edit = edit(self.hwnd, "", ID_PROFILE_NAME, 190, 56, 420, 30);
        label(self.hwnd, "Graphics backend", 24, 106, 150, 24);
        self.backend_combo = combo(
            self.hwnd,
            ID_BACKEND,
            190,
            100,
            420,
            &["Automatic", "Direct3D 11 / ANGLE", "Software (no WebGL)"],
            0,
        );
        label(self.hwnd, "Windows GPU preference", 24, 150, 160, 24);
        self.gpu_combo = combo(
            self.hwnd,
            ID_GPU,
            190,
            144,
            420,
            &["System default", "High performance", "Minimum power"],
            0,
        );
        label(self.hwnd, "Frame mode", 24, 194, 150, 24);
        self.frame_combo = combo(
            self.hwnd,
            ID_FRAME,
            190,
            188,
            420,
            &["System / VSync", "Low latency", "Uncapped (experimental)"],
            0,
        );
        label(self.hwnd, "Process priority", 24, 238, 150, 24);
        self.priority_combo = combo(
            self.hwnd,
            ID_PRIORITY,
            190,
            232,
            420,
            &["Normal", "Above normal", "High", "Below normal", "Idle"],
            0,
        );
        label(self.hwnd, "Cache size (MB)", 24, 282, 150, 24);
        self.cache_size_edit = edit(self.hwnd, "512", ID_CACHE_SIZE, 190, 276, 120, 30);
        unsafe {
            SendMessageW(self.cache_size_edit, EM_SETLIMITTEXT, 4, 0);
        }
        self.hardware_check = checkbox(self.hwnd, "Hardware acceleration / WebGL", ID_HARDWARE, 24, 326, true);
        self.webgpu_check = checkbox(self.hwnd, "WebGPU (experimental)", ID_WEBGPU, 24, 358, false);
        self.low_latency_check = checkbox(self.hwnd, "Low input latency", ID_LOW_LATENCY, 24, 390, false);
        self.vsync_check = checkbox(self.hwnd, "VSync", ID_VSYNC, 24, 422, true);
        self.cache_check = checkbox(self.hwnd, "Persistent browser cache", ID_CACHE, 24, 454, true);
        self.shader_check = checkbox(self.hwnd, "GPU shader disk cache", ID_SHADER, 24, 486, true);
        self.monitor_check = checkbox(self.hwnd, "Performance monitor (rAF + process RAM)", ID_MONITOR, 24, 518, true);
        self.background_check = checkbox(
            self.hwnd,
            "Disable background timer/renderer throttling",
            ID_BACKGROUND,
            24,
            550,
            true,
        );
        self.unsupported_check = checkbox(
            self.hwnd,
            "Ignore GPU blocklist (unstable; advanced)",
            ID_UNSUPPORTED,
            24,
            582,
            false,
        );
        button(self.hwnd, "Auto preset", IDAuto, 24, 646, 150, 34);
        button(self.hwnd, "Save profile", IDSave, 350, 646, 150, 34);
        button(self.hwnd, "Cancel", IDCancel, 476, 646, 134, 34);
        let note = label(
            self.hwnd,
            "Graphics flags require restart. GPU FRAME is rAF frame time, not adapter utilization.",
            24,
            700,
            600,
            22,
        );
        let hotkeys = label(
            self.hwnd,
            "Ctrl+O settings · Ctrl+V paste · Ctrl+B library · Ctrl+Enter open · F11 fullscreen · Esc close",
            24,
            728,
            600,
            22,
        );
        set_font(note, make_font(13, 400));
        set_font(hotkeys, make_font(13, 400));
    }

    fn populate(&mut self) {
        set_window_text(self.name_edit, &self.profile.name);
        let backend = match self.profile.graphics_backend {
            GraphicsBackend::Auto => 0,
            GraphicsBackend::D3D11 => 1,
            GraphicsBackend::Software => 2,
        };
        let gpu = match self.profile.gpu_preference {
            GpuPreference::System => 0,
            GpuPreference::HighPerformance => 1,
            GpuPreference::MinimumPower => 2,
        };
        let frame = match self.profile.frame_mode {
            FrameMode::System => 0,
            FrameMode::LowLatency => 1,
            FrameMode::Uncapped => 2,
        };
        let priority = match self.profile.process_priority {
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
        }
        set_check(self.vsync_check, self.profile.vsync);
        set_check(self.low_latency_check, self.profile.low_latency);
        set_check(self.hardware_check, self.profile.hardware_acceleration);
        set_check(self.webgpu_check, self.profile.webgpu);
        set_check(self.cache_check, self.profile.cache_enabled);
        set_check(self.shader_check, self.profile.shader_cache_enabled);
        set_check(self.monitor_check, self.profile.monitor);
        set_check(self.background_check, self.profile.disable_background_throttling);
        set_check(self.unsupported_check, self.profile.allow_unsupported_gpu);
        set_window_text(self.cache_size_edit, &self.profile.cache_size_mb.to_string());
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
        profile.cache_size_mb = window_text(self.cache_size_edit)
            .trim()
            .parse::<u32>()
            .map_err(|_| "Cache size must be a whole number of megabytes".to_string())?;
        profile.validate()?;
        Ok(profile)
    }

    fn save(&mut self) {
        let updated = match self.read_profile() {
            Ok(profile) => profile,
            Err(error) => {
                message_box(self.hwnd, &error, "Vortex settings", MB_ICONWARNING);
                return;
            }
        };
        let mut store = match ProfileStore::load(&self.path) {
            Ok(store) => store,
            Err(error) => {
                message_box(self.hwnd, &error.to_string(), "Vortex profiles", MB_ICONERROR);
                return;
            }
        };
        if let Err(error) = store.upsert(updated.clone()) {
            message_box(self.hwnd, &error, "Vortex profiles", MB_ICONERROR);
            return;
        }
        let pointer = Box::into_raw(Box::new(updated));
        if unsafe { PostMessageW(self.parent, WM_APP_PROFILE_SAVED, 0, pointer as LPARAM) } == FALSE {
            unsafe {
                drop(Box::from_raw(pointer));
            }
            message_box(self.hwnd, "Cannot notify the main window", "Vortex", MB_ICONERROR);
            return;
        }
        self.close();
    }

    fn auto_preset(&mut self) {
        let ram = process::total_ram_mb();
        let cpus = process::available_parallelism();
        let preset = if ram >= 16 * 1024 && cpus >= 4 {
            Preset::Performance
        } else if ram >= 8 * 1024 {
            Preset::Balanced
        } else {
            Preset::Compatibility
        };
        self.profile.apply_preset(preset);
        self.populate();
    }

    fn close(&mut self) {
        if self.hwnd.is_null() {
            return;
        }
        let hwnd = self.hwnd;
        self.hwnd = null_mut();
        unsafe {
            EnableWindow(self.parent, TRUE);
            SetForegroundWindow(self.parent);
            // WM_DESTROY releases SETTINGS_STATE and its Box allocation.
            DestroyWindow(hwnd);
        }
    }
}

unsafe extern "system" fn settings_wnd_proc(hwnd: HWND, message: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if SETTINGS_STATE.is_null() {
        return DefWindowProcW(hwnd, message, wparam, lparam);
    }
    let dialog = SETTINGS_STATE;
    match message {
        WM_CLOSE => {
            (*dialog).close();
            0
        }
        WM_DESTROY => {
            let pointer = SETTINGS_STATE;
            if !pointer.is_null() {
                let parent = (*pointer).parent;
                SETTINGS_STATE = null_mut();
                EnableWindow(parent, TRUE);
                drop(Box::from_raw(pointer));
            }
            0
        }
        WM_COMMAND => {
            let id = (wparam & 0xffff) as i32;
            let notification = (wparam >> 16) as u32;
            if notification == BN_CLICKED {
                match id {
                    IDSave => (*dialog).save(),
                    IDCancel => (*dialog).close(),
                    IDAuto => (*dialog).auto_preset(),
                    _ => return DefWindowProcW(hwnd, message, wparam, lparam),
                }
            } else {
                return DefWindowProcW(hwnd, message, wparam, lparam);
            }
            0
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}
