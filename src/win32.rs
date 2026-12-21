#![cfg(windows)]
#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::c_void;

pub type BOOL = i32;
pub type BYTE = u8;
pub type WORD = u16;
pub type DWORD = u32;
pub type UINT = u32;
pub type LONG = i32;
pub type ULONG = u32;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type SIZE_T = usize;
pub type HANDLE = *mut c_void;
pub type HWND = *mut c_void;
pub type HINSTANCE = *mut c_void;
pub type HMODULE = *mut c_void;
pub type HDC = *mut c_void;
pub type HBITMAP = *mut c_void;
pub type HFONT = *mut c_void;
pub type HBRUSH = *mut c_void;
pub type HCURSOR = *mut c_void;
pub type HICON = *mut c_void;
pub type HMENU = *mut c_void;
pub type HGDIOBJ = *mut c_void;
pub type HMONITOR = *mut c_void;
pub type HKEY = *mut c_void;
pub type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;
pub type TIMERPROC = Option<unsafe extern "system" fn(HWND, UINT, SIZE_T, DWORD)>;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct POINT {
    pub x: LONG,
    pub y: LONG,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RECT {
    pub left: LONG,
    pub top: LONG,
    pub right: LONG,
    pub bottom: LONG,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: UINT,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: DWORD,
    pub pt: POINT,
    pub lPrivate: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PAINTSTRUCT {
    pub hdc: HDC,
    pub fErase: BOOL,
    pub rcPaint: RECT,
    pub fRestore: BOOL,
    pub fIncUpdate: BOOL,
    pub rgbReserved: [BYTE; 32],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WNDCLASSW {
    pub style: UINT,
    pub lpfnWndProc: WNDPROC,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: *const u16,
    pub lpszClassName: *const u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FILETIME {
    pub dwLowDateTime: DWORD,
    pub dwHighDateTime: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PROCESSENTRY32W {
    pub dwSize: DWORD,
    pub cntUsage: DWORD,
    pub th32ProcessID: DWORD,
    pub th32DefaultHeapULONG: SIZE_T,
    pub th32ModuleID: DWORD,
    pub cntThreads: DWORD,
    pub th32ParentProcessID: DWORD,
    pub pcPriClassBase: LONG,
    pub dwFlags: DWORD,
    pub szExe: [u16; 260],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PROCESS_MEMORY_COUNTERS {
    pub cb: DWORD,
    pub PageFaultCount: DWORD,
    pub PeakWorkingSetSize: SIZE_T,
    pub WorkingSetSize: SIZE_T,
    pub QuotaPagedPoolUsage: SIZE_T,
    pub QuotaPagedPoolPeak: SIZE_T,
    pub QuotaNonPagedPoolUsage: SIZE_T,
    pub QuotaNonPagedPoolPeak: SIZE_T,
    pub PagefileUsage: SIZE_T,
    pub PeakPagefileUsage: SIZE_T,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MEMORYSTATUSEX {
    pub dwLength: DWORD,
    pub dwMemoryLoad: DWORD,
    pub ullTotalPhys: u64,
    pub ullAvailPhys: u64,
    pub ullTotalPageFile: u64,
    pub ullAvailPageFile: u64,
    pub ullTotalVirtual: u64,
    pub ullAvailVirtual: u64,
    pub ullAvailExtendedVirtual: u64,
}

pub const NULL: *mut c_void = std::ptr::null_mut();
pub const FALSE: BOOL = 0;
pub const TRUE: BOOL = 1;
pub const MAX_PATH: usize = 260;

pub const WS_OVERLAPPED: DWORD = 0x00000000;
pub const WS_POPUP: DWORD = 0x80000000;
pub const WS_EX_APPWINDOW: DWORD = 0x00040000;
pub const WS_CHILD: DWORD = 0x40000000;
pub const WS_VISIBLE: DWORD = 0x10000000;
pub const WS_DISABLED: DWORD = 0x08000000;
pub const WS_CLIPCHILDREN: DWORD = 0x02000000;
pub const WS_CLIPSIBLINGS: DWORD = 0x04000000;
pub const WS_THICKFRAME: DWORD = 0x00040000;
pub const WS_MINIMIZEBOX: DWORD = 0x00020000;
pub const WS_MAXIMIZEBOX: DWORD = 0x00010000;
pub const WS_SYSMENU: DWORD = 0x00080000;
pub const WS_CAPTION: DWORD = 0x00C00000;
pub const WS_BORDER: DWORD = 0x00800000;
pub const WS_VSCROLL: DWORD = 0x00200000;
pub const WS_HSCROLL: DWORD = 0x00100000;
pub const WS_TABSTOP: DWORD = 0x00010000;
pub const WS_GROUP: DWORD = 0x00020000;

pub const CW_USEDEFAULT: i32 = 0x80000000u32 as i32;
pub const SW_HIDE: i32 = 0;
pub const SW_SHOWNORMAL: i32 = 1;
pub const SW_SHOWMINIMIZED: i32 = 2;
pub const SW_SHOWMAXIMIZED: i32 = 3;
pub const SW_RESTORE: i32 = 9;

pub const GWL_STYLE: i32 = -16;
pub const MONITOR_DEFAULTTONEAREST: DWORD = 2;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MONITORINFO {
    pub cbSize: DWORD,
    pub rcMonitor: RECT,
    pub rcWork: RECT,
    pub dwFlags: DWORD,
}

pub const WM_NULL: UINT = 0x0000;
pub const WM_CREATE: UINT = 0x0001;
pub const WM_DESTROY: UINT = 0x0002;
pub const WM_MOVE: UINT = 0x0003;
pub const WM_SIZE: UINT = 0x0005;
pub const WM_CLOSE: UINT = 0x0010;
pub const WM_QUIT: UINT = 0x0012;
pub const WM_ERASEBKGND: UINT = 0x0014;
pub const WM_PAINT: UINT = 0x000F;
pub const WM_SETFOCUS: UINT = 0x0007;
pub const WM_KILLFOCUS: UINT = 0x0008;
pub const WM_ENABLE: UINT = 0x0016;
pub const WM_SETTEXT: UINT = 0x000C;
pub const WM_GETTEXT: UINT = 0x000D;
pub const WM_GETTEXTLENGTH: UINT = 0x000E;
pub const WM_NCCREATE: UINT = 0x0081;
pub const WM_NCDESTROY: UINT = 0x0083;
pub const WM_NCLBUTTONDOWN: UINT = 0x00A1;
pub const WM_NCHITTEST: UINT = 0x0084;
pub const WM_COMMAND: UINT = 0x0111;
pub const WM_SYSCOMMAND: UINT = 0x0112;
pub const WM_TIMER: UINT = 0x0113;
pub const WM_LBUTTONDOWN: UINT = 0x0201;
pub const WM_LBUTTONUP: UINT = 0x0202;
pub const WM_MOUSEMOVE: UINT = 0x0200;
pub const WM_KEYDOWN: UINT = 0x0100;
pub const WM_SYSKEYDOWN: UINT = 0x0104;
pub const WM_INPUTLANGCHANGEREQUEST: UINT = 0x0050;
pub const WM_HOTKEY: UINT = 0x0312;
pub const WM_PASTE: UINT = 0x0302;
pub const WM_CTLCOLORBTN: UINT = 0x0135;
pub const WM_CTLCOLOREDIT: UINT = 0x0133;
pub const WM_CTLCOLORLISTBOX: UINT = 0x0134;
pub const WM_CTLCOLORSTATIC: UINT = 0x0138;

pub const VK_BACK: usize = 0x08;
pub const VK_RETURN: usize = 0x0D;
pub const VK_ESCAPE: usize = 0x1B;
pub const VK_CONTROL: usize = 0x11;
pub const VK_F11: usize = 0x7A;

pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_NOREPEAT: u32 = 0x4000;

pub const WM_APP: UINT = 0x8000;
pub const WM_APP_SETTINGS: UINT = WM_APP + 1;
pub const WM_APP_LAUNCH: UINT = WM_APP + 2;
pub const WM_APP_PROFILE_SAVED: UINT = WM_APP + 3;
pub const WM_APP_TOGGLE_FULLSCREEN: UINT = WM_APP + 4;

pub const SPI_GETWORKAREA: UINT = 0x0030;

pub const BN_CLICKED: UINT = 0;
pub const BN_DOUBLECLICKED: UINT = 5;
pub const BN_PUSHED: UINT = 7;
pub const BN_UNPUSHED: UINT = 8;
pub const CBN_SELCHANGE: UINT = 1;
pub const CBN_EDITCHANGE: UINT = 5;
pub const EN_CHANGE: UINT = 0x0300;

pub const IDClose: i32 = 1;
pub const IDMinimum: i32 = 2;
pub const IDFullscreen: i32 = 3;
pub const IDSettings: i32 = 4;
pub const IDLaunch: i32 = 5;
pub const IDEditUrl: i32 = 6;
pub const IDSave: i32 = 7;
pub const IDCancel: i32 = 8;
pub const IDAuto: i32 = 9;
pub const IDPaste: i32 = 10;
pub const IDLibrary: i32 = 11;
pub const IDHideUi: i32 = 12;
pub const IDAdd: i32 = 13;
pub const IDBack: i32 = 14;
pub const IDForward: i32 = 15;

pub const BS_PUSHBUTTON: DWORD = 0x00000000;
pub const BS_FLAT: DWORD = 0x00008000;
pub const BS_AUTOCHECKBOX: DWORD = 0x00000003;
pub const BS_OWNERDRAW: DWORD = 0x0000000B;
pub const BS_DEFPUSHBUTTON: DWORD = 0x00000001;
pub const WS_DISABLED_button: DWORD = WS_DISABLED;
pub const BST_UNCHECKED: WPARAM = 0;
pub const BST_CHECKED: WPARAM = 1;
pub const BST_INDETERMINATE: WPARAM = 2;
pub const BM_SETCHECK: UINT = 0x00F1;
pub const BM_GETCHECK: UINT = 0x00F0;
pub const WM_SETFONT: UINT = 0x0030;
pub const WM_GETFONT: UINT = 0x0031;
pub const CB_ADDSTRING: UINT = 0x0143;
pub const CB_SETCURSEL: UINT = 0x014E;
pub const CB_SETDROPPEDWIDTH: UINT = 0x0160;
pub const CB_SETDROPPEDCONTROLHEIGHT: UINT = 0x0165;
pub const CB_GETCURSEL: UINT = 0x0147;
pub const CB_GETLBTEXT: UINT = 0x0148;
pub const CB_GETLBTEXTLEN: UINT = 0x0149;
pub const CBS_DROPDOWNLIST: DWORD = 0x0003;
pub const CBS_SORT: DWORD = 0x0100;
pub const ES_AUTOHSCROLL: DWORD = 0x0080;
pub const ES_LEFT: DWORD = 0x0000;
pub const ES_CENTER: DWORD = 0x0001;
pub const ES_READONLY: DWORD = 0x0800;
pub const ES_NUMBER: DWORD = 0x2000;
pub const ES_PASSWORD: DWORD = 0x0020;
pub const ES_MULTILINE: DWORD = 0x0004;
pub const EM_SETLIMITTEXT: UINT = 0x00C5;
pub const SS_LEFT: DWORD = 0x00000000;
pub const SS_CENTER: DWORD = 0x00000001;
pub const SS_RIGHT: DWORD = 0x00000002;
pub const SS_ENDELLIPS: DWORD = 0x00000008;

pub const MB_OK: UINT = 0x00000000;
pub const MB_ICONERROR: UINT = 0x00000010;
pub const MB_ICONWARNING: UINT = 0x00000030;
pub const MB_ICONINFORMATION: UINT = 0x00000040;
pub const MB_YESNO: UINT = 0x00000004;
pub const IDYES: i32 = 6;
pub const IDNO: i32 = 7;

pub const COLOR_WINDOW: i32 = 5;
pub const COLOR_WINDOWTEXT: i32 = 8;
pub const COLOR_HIGHLIGHT: i32 = 13;
pub const COLOR_HIGHLIGHTTEXT: i32 = 14;
pub const COLOR_BTNFACE: i32 = 15;
pub const COLOR_BTNTEXT: i32 = 18;
pub const TRANSPARENT: i32 = 1;
pub const OPAQUE: i32 = 2;
pub const SRCCOPY: DWORD = 0x00CC0020;
pub const BLACK: u32 = 0x000000;
pub const WHITE: u32 = 0xFFFFFF;
pub const HOLLOW_BRUSH: i32 = 5;
pub const RGB_DARK: u32 = 0x00141414;
pub const RGB_PANEL: u32 = 0x001D1D22;
pub const RGB_ACCENT: u32 = 0x00A78BFA;
pub const RGB_TEXT: u32 = 0x00F2F2F5;
pub const RGB_MUTED: u32 = 0x00A0A0AA;

// COLORREF is 0x00BBGGRR. Keep the launch shell warm and light, while the
// game itself remains entirely owned by CEF.
pub const fn rgb(red: u32, green: u32, blue: u32) -> u32 {
    red | (green << 8) | (blue << 16)
}
pub const RGB_WARM_BACKGROUND: u32 = rgb(0xF3, 0xE2, 0xCF);
pub const RGB_WARM_SIDEBAR: u32 = rgb(0xE9, 0xD2, 0xB8);
pub const RGB_WARM_PANEL: u32 = rgb(0xF9, 0xEB, 0xDC);
pub const RGB_WARM_CARD: u32 = rgb(0xF3, 0xDF, 0xC8);
pub const RGB_WARM_ACCENT: u32 = rgb(0xC2, 0x5A, 0x28);
pub const RGB_WARM_TEXT: u32 = rgb(0x32, 0x2A, 0x26);
pub const RGB_WARM_MUTED: u32 = rgb(0x7A, 0x6A, 0x60);
pub const RGB_WARM_BORDER: u32 = rgb(0xE7, 0xD8, 0xC8);
pub const RGB_WARM_ON_ACCENT: u32 = rgb(0xFF, 0xFF, 0xFF);
pub const RGB_GREEN_BLUE_BACKGROUND: u32 = rgb(0xE4, 0xF0, 0xEB);
pub const RGB_GREEN_BLUE_SIDEBAR: u32 = rgb(0xD5, 0xE8, 0xE1);
pub const RGB_GREEN_BLUE_PANEL: u32 = rgb(0xE8, 0xF3, 0xEF);
pub const RGB_GREEN_BLUE_CARD: u32 = rgb(0xDC, 0xEF, 0xE8);
pub const RGB_GREEN_BLUE_ACCENT: u32 = rgb(0x24, 0x6F, 0xB5);
pub const RGB_GREEN_BLUE_SECONDARY: u32 = rgb(0x2E, 0x9B, 0x78);
pub const RGB_GREEN_BLUE_TEXT: u32 = rgb(0x20, 0x35, 0x3A);
pub const RGB_GREEN_BLUE_MUTED: u32 = rgb(0x5E, 0x76, 0x78);
pub const RGB_GREEN_BLUE_BORDER: u32 = rgb(0xC9, 0xDF, 0xDA);

pub const HTCLIENT: i32 = 1;
pub const HTCAPTION: i32 = 2;
pub const HTLEFT: i32 = 10;
pub const HTRIGHT: i32 = 11;
pub const HTTOP: i32 = 12;
pub const HTTOPLEFT: i32 = 13;
pub const HTTOPRIGHT: i32 = 14;
pub const HTBOTTOM: i32 = 15;
pub const HTBOTTOMLEFT: i32 = 16;
pub const HTBOTTOMRIGHT: i32 = 17;
pub const HTBORDER: i32 = 18;

pub const SC_CLOSE: WPARAM = 0xF060;
pub const SC_MINIMIZE: WPARAM = 0xF020;
pub const SC_MAXIMIZE: WPARAM = 0xF030;
pub const SC_RESTORE: WPARAM = 0xF120;
pub const SC_MOVE: WPARAM = 0xF010;
pub const SC_SIZE: WPARAM = 0xF000;

pub const SWP_NOSIZE: UINT = 0x0001;
pub const SWP_NOMOVE: UINT = 0x0002;
pub const SWP_NOZORDER: UINT = 0x0004;
pub const SWP_NOACTIVATE: UINT = 0x0010;
pub const SWP_SHOWWINDOW: UINT = 0x0040;
pub const SWP_HIDEWINDOW: UINT = 0x0080;
pub const SWP_FRAMECHANGED: UINT = 0x0020;
pub const SWP_NOOWNERZORDER: UINT = 0x0200;
pub const HWND_TOPMOST_VALUE: usize = 0xffff0000;
pub const HWND_NOTOPMOST_VALUE: usize = 0xfffb0000;

pub const PROCESS_TERMINATE: DWORD = 0x0001;
pub const PROCESS_CREATE_THREAD: DWORD = 0x0002;
pub const PROCESS_VM_OPERATION: DWORD = 0x0008;
pub const PROCESS_VM_READ: DWORD = 0x0010;
pub const PROCESS_VM_WRITE: DWORD = 0x0020;
pub const PROCESS_DUP_HANDLE: DWORD = 0x0040;
pub const PROCESS_CREATE_PROCESS: DWORD = 0x0080;
pub const PROCESS_QUERY_INFORMATION: DWORD = 0x0400;
pub const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x1000;
pub const PROCESS_SET_INFORMATION: DWORD = 0x0200;
pub const TH32CS_SNAPPROCESS: DWORD = 0x00000002;

pub const NORMAL_PRIORITY_CLASS: DWORD = 0x00000020;
pub const IDLE_PRIORITY_CLASS: DWORD = 0x00000040;
pub const HIGH_PRIORITY_CLASS: DWORD = 0x00000080;
pub const REALTIME_PRIORITY_CLASS: DWORD = 0x00000100;
pub const BELOW_NORMAL_PRIORITY_CLASS: DWORD = 0x00004000;
pub const ABOVE_NORMAL_PRIORITY_CLASS: DWORD = 0x00008000;

pub const HKEY_CLASSES_ROOT: usize = 0x80000000;
pub const HKEY_CURRENT_USER: usize = 0x80000001;
pub const HKEY_LOCAL_MACHINE: usize = 0x80000002;
pub const KEY_QUERY_VALUE: DWORD = 0x0001;
pub const KEY_SET_VALUE: DWORD = 0x0002;
pub const KEY_CREATE_SUB_KEY: DWORD = 0x0004;
pub const KEY_ENUMERATE_SUB_KEYS: DWORD = 0x0008;
pub const KEY_NOTIFY: DWORD = 0x0010;
pub const KEY_CREATE_LINK: DWORD = 0x0020;
pub const KEY_WOW64_64KEY: DWORD = 0x0100;
pub const KEY_WOW64_32KEY: DWORD = 0x0200;
pub const KEY_ALL_ACCESS: DWORD = 0xF003F;
pub const REG_SZ: DWORD = 1;
pub const REG_DWORD: DWORD = 4;
pub const ERROR_SUCCESS: i32 = 0;
pub const ERROR_FILE_NOT_FOUND: i32 = 2;
pub const ERROR_ALREADY_EXISTS: DWORD = 183;

pub const IDC_ARROW_VALUE: usize = 32512;
pub const IDI_APPLICATION_VALUE: usize = 32512;

pub const CS_HREDRAW: UINT = 0x0002;
pub const CS_VREDRAW: UINT = 0x0001;
pub const CS_DBLCLKS: UINT = 0x0008;

pub const DM_GETDEFPROCPROC: UINT = 0x0400;

#[link(name = "uxtheme")]
extern "system" {
    pub fn SetWindowTheme(hwnd: HWND, app_name: *const u16, id_list: *const u16) -> i32;
}

extern "system" {
    pub fn GetLastError() -> DWORD;
    pub fn GetModuleHandleW(name: *const u16) -> HMODULE;
    pub fn GetModuleFileNameW(module: HMODULE, filename: *mut u16, size: DWORD) -> DWORD;
    pub fn CreateMutexW(attributes: *mut c_void, initial_owner: BOOL, name: *const u16) -> HANDLE;
    pub fn FindWindowW(class_name: *const u16, window_name: *const u16) -> HWND;
    pub fn LoadLibraryW(name: *const u16) -> HMODULE;
    pub fn FreeLibrary(module: HMODULE) -> BOOL;
    pub fn GetProcAddress(module: HMODULE, name: *const u8) -> *mut c_void;

    pub fn RegisterClassW(class: *const WNDCLASSW) -> WORD;
    pub fn CreateWindowExW(
        ex_style: DWORD,
        class_name: *const u16,
        window_name: *const u16,
        style: DWORD,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: HWND,
        menu: HMENU,
        instance: HINSTANCE,
        param: *mut c_void,
    ) -> HWND;
    pub fn DestroyWindow(hwnd: HWND) -> BOOL;
    pub fn ShowWindow(hwnd: HWND, command: i32) -> BOOL;
    pub fn IsWindowVisible(hwnd: HWND) -> BOOL;
    pub fn UpdateWindow(hwnd: HWND) -> BOOL;
    pub fn DefWindowProcW(hwnd: HWND, message: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT;
    pub fn PostQuitMessage(exit_code: i32);
    pub fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: UINT, max: UINT) -> BOOL;
    pub fn TranslateMessage(msg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    pub fn PostMessageW(hwnd: HWND, message: UINT, wparam: WPARAM, lparam: LPARAM) -> BOOL;
    pub fn SendMessageW(hwnd: HWND, message: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT;
    pub fn SetWindowTextW(hwnd: HWND, text: *const u16) -> BOOL;
    pub fn GetWindowTextW(hwnd: HWND, text: *mut u16, max_count: i32) -> i32;
    pub fn GetWindowTextLengthW(hwnd: HWND) -> i32;
    pub fn SetWindowPos(
        hwnd: HWND,
        after: HWND,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: UINT,
    ) -> BOOL;
    pub fn GetWindowLongPtrW(hwnd: HWND, index: i32) -> isize;
    pub fn SetWindowLongPtrW(hwnd: HWND, index: i32, value: isize) -> isize;
    pub fn MonitorFromWindow(hwnd: HWND, flags: DWORD) -> HMONITOR;
    pub fn GetMonitorInfoW(monitor: HMONITOR, info: *mut MONITORINFO) -> BOOL;
    pub fn RegisterHotKey(hwnd: HWND, id: i32, modifiers: u32, key: u32) -> BOOL;
    pub fn UnregisterHotKey(hwnd: HWND, id: i32) -> BOOL;
    pub fn IsDialogMessageW(hwnd: HWND, msg: *const MSG) -> BOOL;
    pub fn MoveWindow(hwnd: HWND, x: i32, y: i32, cx: i32, cy: i32, repaint: BOOL) -> BOOL;
    pub fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> BOOL;
    pub fn GetWindowRect(hwnd: HWND, rect: *mut RECT) -> BOOL;
    pub fn ScreenToClient(hwnd: HWND, point: *mut POINT) -> BOOL;
    pub fn ClientToScreen(hwnd: HWND, point: *mut POINT) -> BOOL;
    pub fn SetForegroundWindow(hwnd: HWND) -> BOOL;
    pub fn BringWindowToTop(hwnd: HWND) -> BOOL;
    pub fn EnableWindow(hwnd: HWND, enable: BOOL) -> BOOL;
    pub fn IsWindow(hwnd: HWND) -> BOOL;
    pub fn GetParent(hwnd: HWND) -> HWND;
    pub fn GetFocus() -> HWND;
    pub fn SetFocus(hwnd: HWND) -> HWND;
    pub fn SetTimer(hwnd: HWND, id: SIZE_T, elapsed: UINT, callback: TIMERPROC) -> SIZE_T;
    pub fn KillTimer(hwnd: HWND, id: SIZE_T) -> BOOL;
    pub fn MessageBoxW(hwnd: HWND, text: *const u16, caption: *const u16, kind: UINT) -> i32;
    pub fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: BOOL) -> BOOL;
    pub fn SystemParametersInfoW(
        action: UINT,
        param: UINT,
        data: *mut c_void,
        win_ini: BOOL,
    ) -> BOOL;

    pub fn BeginPaint(hwnd: HWND, paint: *mut PAINTSTRUCT) -> HDC;
    pub fn EndPaint(hwnd: HWND, paint: *const PAINTSTRUCT) -> BOOL;
    pub fn GetDC(hwnd: HWND) -> HDC;
    pub fn ReleaseDC(hwnd: HWND, dc: HDC) -> i32;
    pub fn CreateCompatibleDC(dc: HDC) -> HDC;
    pub fn CreateCompatibleBitmap(dc: HDC, width: i32, height: i32) -> HBITMAP;
    pub fn DeleteDC(dc: HDC) -> BOOL;
    pub fn BitBlt(
        dest: HDC,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        source: HDC,
        source_x: i32,
        source_y: i32,
        operation: DWORD,
    ) -> BOOL;
    pub fn FillRect(dc: HDC, rect: *const RECT, brush: HBRUSH) -> i32;
    pub fn TextOutW(dc: HDC, x: i32, y: i32, text: *const u16, count: i32) -> BOOL;
    pub fn SetBkMode(dc: HDC, mode: i32) -> i32;
    pub fn SetBkColor(dc: HDC, color: u32) -> u32;
    pub fn SetTextColor(dc: HDC, color: u32) -> u32;
    pub fn CreateSolidBrush(color: u32) -> HBRUSH;
    pub fn GetStockObject(object: i32) -> HGDIOBJ;
    pub fn DeleteObject(object: HGDIOBJ) -> BOOL;
    pub fn SelectObject(dc: HDC, object: HGDIOBJ) -> HGDIOBJ;
    pub fn Ellipse(dc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> BOOL;
    pub fn Rectangle(dc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> BOOL;
    pub fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: DWORD,
        underline: DWORD,
        strike_out: DWORD,
        char_set: DWORD,
        output_precision: DWORD,
        clip_precision: DWORD,
        quality: DWORD,
        pitch_and_family: DWORD,
        face: *const u16,
    ) -> HFONT;

    pub fn LoadCursorW(instance: HINSTANCE, cursor: *const u16) -> HCURSOR;
    pub fn LoadIconW(instance: HINSTANCE, icon: *const u16) -> HICON;

    pub fn GetCurrentProcess() -> HANDLE;
    pub fn GetCurrentProcessId() -> DWORD;
    pub fn SetPriorityClass(process: HANDLE, priority: DWORD) -> BOOL;
    pub fn OpenProcess(access: DWORD, inherit: BOOL, pid: DWORD) -> HANDLE;
    pub fn CloseHandle(handle: HANDLE) -> BOOL;
    pub fn GetProcessMemoryInfo(
        process: HANDLE,
        counters: *mut PROCESS_MEMORY_COUNTERS,
        size: DWORD,
    ) -> BOOL;
    pub fn CreateToolhelp32Snapshot(flags: DWORD, pid: DWORD) -> HANDLE;
    pub fn Process32FirstW(snapshot: HANDLE, entry: *mut PROCESSENTRY32W) -> BOOL;
    pub fn Process32NextW(snapshot: HANDLE, entry: *mut PROCESSENTRY32W) -> BOOL;
    pub fn GlobalMemoryStatusEx(status: *mut MEMORYSTATUSEX) -> BOOL;
    pub fn GetSystemTimes(
        idle_time: *mut FILETIME,
        kernel_time: *mut FILETIME,
        user_time: *mut FILETIME,
    ) -> BOOL;
    pub fn GetKeyState(key: i32) -> i16;

    pub fn RegCreateKeyExW(
        key: HKEY,
        sub_key: *const u16,
        reserved: DWORD,
        class: *const u16,
        options: DWORD,
        access: DWORD,
        security: *mut c_void,
        result: *mut HKEY,
        disposition: *mut DWORD,
    ) -> i32;
    pub fn RegSetValueExW(
        key: HKEY,
        value_name: *const u16,
        reserved: DWORD,
        kind: DWORD,
        data: *const BYTE,
        size: DWORD,
    ) -> i32;
    pub fn RegDeleteValueW(key: HKEY, value_name: *const u16) -> i32;
    pub fn RegCloseKey(key: HKEY) -> i32;
}

pub fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn wide_path(path: &std::path::Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

pub fn window_text(hwnd: HWND) -> String {
    let length = unsafe { GetWindowTextLengthW(hwnd) };
    if length <= 0 {
        return String::new();
    }
    let mut buffer = vec![0u16; length as usize + 1];
    let copied = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
    String::from_utf16_lossy(&buffer[..copied.max(0) as usize])
}

pub fn set_window_text(hwnd: HWND, value: &str) {
    let value = wide(value);
    unsafe {
        SetWindowTextW(hwnd, value.as_ptr());
    }
}

pub fn message_box(hwnd: HWND, text: &str, caption: &str, kind: UINT) {
    let text = wide(text);
    let caption = wide(caption);
    unsafe {
        MessageBoxW(hwnd, text.as_ptr(), caption.as_ptr(), kind);
    }
}
