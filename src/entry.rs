#![cfg(windows)]

use std::ffi::c_void;

use crate::cef::CefApi;
use crate::model::{GameProfile, ProfileStore};
use crate::win32::{CloseHandle, CreateMutexW, GetLastError, ERROR_ALREADY_EXISTS, FALSE};
use crate::{process, ui};

/// Entry point used by CEF's bootstrap.exe. The launcher owns sandbox_info;
/// it must be forwarded unchanged to CefExecuteProcess and CefInitialize.
#[no_mangle]
pub unsafe extern "C" fn RunWinMain(
    _instance: crate::win32::HINSTANCE,
    _command_line: *mut u16,
    _command_show: i32,
    sandbox_info: *mut c_void,
    _version_info: *mut c_void,
) -> i32 {
    run_client_ffi(sandbox_info)
}

/// Console counterpart used by bootstrapc.exe and command-line smoke tests.
#[no_mangle]
pub unsafe extern "C" fn RunConsoleMain(
    _argc: i32,
    _argv: *mut *mut std::ffi::c_char,
    sandbox_info: *mut c_void,
    _version_info: *mut c_void,
) -> i32 {
    run_client_ffi(sandbox_info)
}

fn run_client_ffi(sandbox_info: *mut c_void) -> i32 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_client(sandbox_info))) {
        Ok(code) => code,
        Err(_) => 101,
    }
}

fn run_client(sandbox_info: *mut c_void) -> i32 {
    let allow_no_sandbox = std::env::args()
        .skip(1)
        .any(|arg| arg == "--allow-no-sandbox");
    let mut api = match CefApi::load() {
        Ok(api) => api,
        Err(error) => {
            eprintln!("Не удалось загрузить CEF: {error}");
            return 1;
        }
    };
    api.set_sandbox_info(sandbox_info);

    // This scan is deliberately limited to the explicit safety override. All
    // other arguments are handled only after CEF has had a chance to run a
    // subprocess, because CEF subprocess command lines contain --type=....
    let subprocess_result = api.execute_process(allow_no_sandbox);
    if subprocess_result >= 0 {
        return subprocess_result;
    }

    // Only the browser process needs the UI and a non-null sandbox object.
    // CEF subprocesses are handed to CefExecuteProcess before this check.
    if sandbox_info.is_null() && !allow_no_sandbox {
        eprintln!("CEF bootstrap не передал данные песочницы; незашифрованный запуск запрещён.");
        return 1;
    }

    let mut url = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--allow-no-sandbox" => {}
            "--help" | "-h" => {
                println!("Vortex — нативный Windows CEF runtime\n\nИспользование: vortex.exe [https://game.example] [--allow-no-sandbox]\n\nF11 — полноэкранный режим, Ctrl+O — настройки, Ctrl+H — скрыть интерфейс.\nПараметр --allow-no-sandbox предназначен только для диагностики; обычный запуск требует песочницу Windows CEF.");
                return 0;
            }
            value if value.starts_with("--") => {
                eprintln!("Неизвестный параметр: {value}");
                return 2;
            }
            _ => {
                if url.is_some() {
                    eprintln!("Передайте ровно одну ссылку на игру.");
                    return 2;
                }
                url = Some(arg);
            }
        }
    }

    if !api.sandbox_available() && !allow_no_sandbox {
        eprintln!("Поддержка песочницы CEF недоступна; незашифрованный запуск запрещён.");
        return 1;
    }

    let data_dir = {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."))
            });
        base.join("Vortex")
    };
    let store = match ProfileStore::load(data_dir.join("profiles.conf")) {
        Ok(store) => store,
        Err(error) => {
            eprintln!("Не удалось загрузить профили: {error}");
            return 1;
        }
    };
    let mut store = store;
    let profile = match url {
        Some(url) => match store.profile_for_url(&url) {
            Ok(profile) => profile,
            Err(error) => {
                eprintln!("Некорректная ссылка на игру: {error}");
                return 2;
            }
        },
        None => GameProfile::default(),
    };

    // Apply the selected priority before creating CEF processes. GPU preference is
    // a Windows per-user preference and is applied by the UI for the next launch.
    if let Err(error) = process::set_priority(profile.process_priority) {
        eprintln!("Не удалось задать приоритет процесса: {error}");
    }

    // A second client process can lock the CEF cache and make initialization
    // fail. Reuse the existing window instead of creating another CEF runtime.
    let mutex_name = crate::win32::wide("Local\\Vortex.NativeRuntime.SingleInstance");
    let instance_mutex = unsafe {
        CreateMutexW(std::ptr::null_mut(), FALSE, mutex_name.as_ptr())
    };
    if !instance_mutex.is_null() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        ui::activate_existing_window();
        unsafe { CloseHandle(instance_mutex) };
        return 0;
    }

    let code = ui::run(api, store, profile, allow_no_sandbox);
    if !instance_mutex.is_null() {
        unsafe { CloseHandle(instance_mutex) };
    }
    code
}
