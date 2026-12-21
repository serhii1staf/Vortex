fn main() {
    let build_id = std::process::Command::new("git")
        .args(["rev-parse", "--short=12", "HEAD"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .filter(|value| !value.is_empty())
        .or_else(|| std::env::var("GITHUB_SHA").ok().map(|sha| sha.chars().take(12).collect()))
        .unwrap_or_else(|| "local".to_string());
    println!("cargo:rustc-env=VORTEX_BUILD_ID={build_id}");
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");

    // The CEF adapter is loaded with LoadLibraryW at runtime. Keeping it out of
    // the Rust link step lets the bootstrap launcher load the Rust client DLL
    // and run every CEF subprocess through the same client entry point.
    println!("cargo:rerun-if-changed=native/vortex_cef.cpp");
    println!("cargo:rerun-if-changed=native/vortex_cef.h");
    println!("cargo:rerun-if-changed=native/CMakeLists.txt");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rustc-link-lib=dylib=user32");
        println!("cargo:rustc-link-lib=dylib=gdi32");
        println!("cargo:rustc-link-lib=dylib=kernel32");
        println!("cargo:rustc-link-lib=dylib=advapi32");
        println!("cargo:rustc-link-lib=dylib=shell32");
        println!("cargo:rustc-link-lib=dylib=psapi");
        println!("cargo:rustc-link-lib=dylib=ole32");
    }
}
