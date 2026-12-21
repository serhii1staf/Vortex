use vortex::model::ProfileStore;

#[cfg(windows)]
use vortex::cef::CefApi;
#[cfg(windows)]
use vortex::model::GameProfile;
#[cfg(windows)]
use vortex::{process, ui};

#[cfg(windows)]
fn main() {
    let code = windows_main();
    if code != 0 {
        std::process::exit(code);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Vortex is a native Windows application. Build it with the x86_64-pc-windows-msvc target.");
}

#[cfg(windows)]
fn windows_main() -> i32 {
    let api = match CefApi::load() {
        Ok(api) => api,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };

    // This scan is deliberately limited to the explicit safety override. All
    // other arguments are handled only after CEF has had a chance to run a
    // subprocess, because CEF subprocess command lines contain --type=....
    let allow_no_sandbox = std::env::args()
        .skip(1)
        .any(|arg| arg == "--allow-no-sandbox");
    let subprocess_result = api.execute_process(allow_no_sandbox);
    if subprocess_result >= 0 {
        return subprocess_result;
    }

    let mut url = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--allow-no-sandbox" => {}
            "--help" | "-h" => {
                println!("Vortex — native Windows CEF game runtime\n\nUsage: Vortex.exe [https://game.example] [--allow-no-sandbox]\n\nThe override is intended only for diagnostics. The normal runtime refuses to start without the Windows CEF sandbox.");
                return 0;
            }
            value if value.starts_with("--") => {
                eprintln!("Unknown option: {value}");
                return 2;
            }
            _ => {
                if url.is_some() {
                    eprintln!("Pass exactly one game URL.");
                    return 2;
                }
                url = Some(arg);
            }
        }
    }

    if !api.sandbox_available() && !allow_no_sandbox {
        eprintln!("CEF sandbox support is unavailable; refusing to start unsandboxed.");
        return 1;
    }

    let data_dir = {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| {
                std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."))
            });
        base.join("Vortex")
    };
    let store = match ProfileStore::load(data_dir.join("profiles.conf")) {
        Ok(store) => store,
        Err(error) => {
            eprintln!("Cannot load profiles: {error}");
            return 1;
        }
    };
    let mut store = store;
    let profile = match url {
        Some(url) => match store.profile_for_url(&url) {
            Ok(profile) => profile,
            Err(error) => {
                eprintln!("Invalid game URL: {error}");
                return 2;
            }
        },
        None => GameProfile::default(),
    };

    // Apply the selected priority before creating CEF processes. GPU preference is
    // a Windows per-user preference and is applied by the UI for the next launch.
    if let Err(error) = process::set_priority(profile.process_priority) {
        eprintln!("Cannot set process priority: {error}");
    }
    ui::run(api, store, profile, allow_no_sandbox)
}
