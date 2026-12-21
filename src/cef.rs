#![cfg(windows)]

use std::ffi::{c_char, c_void, CStr, CString};
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr;

use crate::win32::{FreeLibrary, GetProcAddress, LoadLibraryW, HMODULE};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub browser_ready: i32,
    pub browser_pending: i32,
    pub load_state: i32,
    pub fps: i32,
    pub frame_time_us: i32,
    pub input_latency_us: i32,
    pub last_error: i32,
    pub fullscreen: i32,
}

type ExecuteProcess = unsafe extern "C" fn(*mut c_void, i32, *mut c_void) -> i32;
type SandboxAvailable = unsafe extern "C" fn() -> i32;
type Initialize = unsafe extern "C" fn(
    *mut c_void,
    *const u16,
    *const u16,
    *const u16,
    *const c_char,
    i32,
    *mut c_void,
) -> i32;
type DoMessageLoopWork = unsafe extern "C" fn();
type CreateBrowser = unsafe extern "C" fn(*mut c_void, *const u16, i32, i32) -> i32;
type TryCloseBrowser = unsafe extern "C" fn() -> i32;
type GetBrowserHwnd = unsafe extern "C" fn() -> *mut c_void;
type Navigation = unsafe extern "C" fn() -> i32;
type GoBack = unsafe extern "C" fn();
type GoForward = unsafe extern "C" fn();
type CloseBrowser = unsafe extern "C" fn(i32);
type Shutdown = unsafe extern "C" fn();
type GetStats = unsafe extern "C" fn(*mut Stats);
type GetTitle = unsafe extern "C" fn(*mut c_char, i32) -> i32;
type GetLog = unsafe extern "C" fn(*mut c_char, i32) -> i32;
type LastError = unsafe extern "C" fn() -> *const c_char;

pub struct CefApi {
    module: HMODULE,
    sandbox_info: *mut c_void,
    execute_process: ExecuteProcess,
    sandbox_available: SandboxAvailable,
    initialize: Initialize,
    do_message_loop_work: DoMessageLoopWork,
    create_browser: CreateBrowser,
    try_close_browser: TryCloseBrowser,
    get_browser_hwnd: GetBrowserHwnd,
    navigation: Navigation,
    go_back: GoBack,
    go_forward: GoForward,
    close_browser: CloseBrowser,
    shutdown: Shutdown,
    get_stats: GetStats,
    get_title: GetTitle,
    get_log: GetLog,
    last_error: LastError,
}

impl CefApi {
    pub fn load() -> Result<Self, String> {
        let path = std::env::current_exe()
            .map_err(|e| format!("cannot locate Vortex executable: {e}"))?
            .parent()
            .ok_or_else(|| "executable has no parent directory".to_string())?
            .join("vortex_cef.dll");
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // Do not use a relative DLL search path: a game URL can never influence
        // which native adapter is loaded.
        let module = unsafe { LoadLibraryW(wide.as_ptr()) };
        if module.is_null() {
            return Err(format!(
                "cannot load {} (Windows error {})",
                path.display(),
                unsafe { crate::win32::GetLastError() }
            ));
        }

        macro_rules! symbol {
            ($name:literal, $ty:ty) => {{
                let name = concat!($name, "\0");
                let address = unsafe { GetProcAddress(module, name.as_ptr()) };
                if address.is_null() {
                    unsafe { FreeLibrary(module) };
                    return Err(format!("vortex_cef.dll does not export {}", $name));
                }
                unsafe { std::mem::transmute::<*mut c_void, $ty>(address) }
            }};
        }

        Ok(Self {
            module,
            sandbox_info: ptr::null_mut(),
            execute_process: symbol!("vortex_cef_execute_process", ExecuteProcess),
            sandbox_available: symbol!("vortex_cef_sandbox_available", SandboxAvailable),
            initialize: symbol!("vortex_cef_initialize", Initialize),
            do_message_loop_work: symbol!("vortex_cef_do_message_loop_work", DoMessageLoopWork),
            create_browser: symbol!("vortex_cef_create_browser", CreateBrowser),
            try_close_browser: symbol!("vortex_cef_try_close_browser", TryCloseBrowser),
            get_browser_hwnd: symbol!("vortex_cef_get_browser_hwnd", GetBrowserHwnd),
            navigation: symbol!("vortex_cef_navigation", Navigation),
            go_back: symbol!("vortex_cef_go_back", GoBack),
            go_forward: symbol!("vortex_cef_go_forward", GoForward),
            close_browser: symbol!("vortex_cef_close_browser", CloseBrowser),
            shutdown: symbol!("vortex_cef_shutdown", Shutdown),
            get_stats: symbol!("vortex_cef_get_stats", GetStats),
            get_title: symbol!("vortex_cef_get_title", GetTitle),
            get_log: symbol!("vortex_cef_get_log", GetLog),
            last_error: symbol!("vortex_cef_last_error", LastError),
        })
    }

    /// The bootstrap launcher owns the sandbox object. Keep the pointer it
    /// supplied and pass it unchanged to both CEF process entry points.
    pub fn set_sandbox_info(&mut self, sandbox_info: *mut c_void) {
        self.sandbox_info = sandbox_info;
    }

    /// Must be the first CEF operation. CEF uses the same EXE for renderer,
    /// GPU and utility subprocesses.
    pub fn execute_process(&self, allow_no_sandbox: bool) -> i32 {
        let instance = unsafe { crate::win32::GetModuleHandleW(ptr::null()) };
        unsafe {
            (self.execute_process)(instance, allow_no_sandbox as i32, self.sandbox_info)
        }
    }

    pub fn sandbox_available(&self) -> bool {
        unsafe { (self.sandbox_available)() != 0 }
    }

    pub fn initialize(
        &self,
        cache_path: &PathBuf,
        root_cache_path: &PathBuf,
        log_file: &PathBuf,
        switches: &str,
        allow_no_sandbox: bool,
    ) -> Result<(), String> {
        let cache = wide(cache_path);
        let root = wide(root_cache_path);
        let log = wide(log_file);
        let switches = CString::new(switches).map_err(|_| "switch contains a NUL byte")?;
        let instance = unsafe { crate::win32::GetModuleHandleW(ptr::null()) };
        let result = unsafe {
            (self.initialize)(
                instance,
                cache.as_ptr(),
                root.as_ptr(),
                log.as_ptr(),
                switches.as_ptr(),
                allow_no_sandbox as i32,
                self.sandbox_info,
            )
        };
        if result == 0 {
            Err(self.error())
        } else {
            Ok(())
        }
    }

    /// CEF uses the same UI thread as the native window when
    /// multi_threaded_message_loop is false. Pump it regularly from the Win32
    /// message loop; this function is a no-op before initialization.
    pub fn do_message_loop_work(&self) {
        unsafe { (self.do_message_loop_work)() };
    }

    pub fn create_browser(
        &self,
        hwnd: *mut c_void,
        url: &str,
        webgl_enabled: bool,
        monitor_enabled: bool,
    ) -> Result<(), String> {
        let url = wide_string(url);
        let result = unsafe {
            (self.create_browser)(
                hwnd,
                url.as_ptr(),
                webgl_enabled as i32,
                monitor_enabled as i32,
            )
        };
        if result == 0 {
            Err(self.error())
        } else {
            Ok(())
        }
    }

    pub fn try_close_browser(&self) -> bool {
        unsafe { (self.try_close_browser)() != 0 }
    }

    pub fn browser_hwnd(&self) -> *mut c_void {
        unsafe { (self.get_browser_hwnd)() }
    }

    /// Bit 0 means Back is available, bit 1 means Forward is available.
    pub fn navigation(&self) -> i32 {
        unsafe { (self.navigation)() }
    }

    pub fn go_back(&self) {
        unsafe { (self.go_back)() };
    }

    pub fn go_forward(&self) {
        unsafe { (self.go_forward)() };
    }

    pub fn close_browser(&self, force: bool) {
        unsafe { (self.close_browser)(force as i32) }
    }

    pub fn shutdown(&self) {
        unsafe { (self.shutdown)() }
    }

    pub fn stats(&self) -> Stats {
        let mut stats = Stats::default();
        unsafe { (self.get_stats)(&mut stats) };
        stats
    }

    pub fn title(&self) -> String {
        let mut buffer = [0 as c_char; 512];
        let length = unsafe { (self.get_title)(buffer.as_mut_ptr(), buffer.len() as i32) };
        if length <= 0 {
            return String::new();
        }
        let length = (length as usize).min(buffer.len() - 1);
        let bytes: Vec<u8> = buffer[..length].iter().map(|c| *c as u8).collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    pub fn log(&self) -> String {
        let mut buffer = vec![0 as c_char; 65536];
        let length = unsafe { (self.get_log)(buffer.as_mut_ptr(), buffer.len() as i32) };
        if length <= 0 {
            return String::new();
        }
        let length = (length as usize).min(buffer.len() - 1);
        let bytes: Vec<u8> = buffer[..length].iter().map(|c| *c as u8).collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    pub fn error(&self) -> String {
        let pointer = unsafe { (self.last_error)() };
        if pointer.is_null() {
            return "unknown CEF error".into();
        }
        unsafe { CStr::from_ptr(pointer) }
            .to_string_lossy()
            .into_owned()
    }
}

impl Drop for CefApi {
    fn drop(&mut self) {
        // CEF must be shut down before this module is unloaded.
        unsafe { FreeLibrary(self.module) };
    }
}

fn wide(path: &PathBuf) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

fn wide_string(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}
