# Vortex

Vortex is a native Windows x64 game runtime written in Rust with a small C++ CEF
adapter. It is **not** a website, a web application, Electron, or a Chrome shell.
The Rust process owns the borderless Win32 window and the CEF process tree is
embedded in that window using the Alloy runtime.

## What is implemented

- A warm native game library with persistent cards, Paste link/Open game controls,
  a borderless game window and a full-width FPS/CPU/GPU-frame/RAM status strip.
- Custom minimize, fullscreen, close, Library and floating settings controls.
- Keyboard shortcuts: Ctrl+O settings, Ctrl+V paste, Ctrl+B library,
  Ctrl+Enter open, F11 fullscreen and Esc close/leave fullscreen.
- HTTP(S)-only URL validation, per-URL persistent profiles and atomic profile saves.
- Real CEF initialization with the Windows sandbox enabled by default. Startup
  refuses to run unsandboxed unless the explicit diagnostic override
  `--allow-no-sandbox` is supplied.
- Alloy runtime (no Chrome tabs/address bar), popup blocking, separate CEF message
  loop, WebGL/Wasm support through Chromium and optional experimental WebGPU flag.
- Real Chromium switches for D3D11/ANGLE, software fallback, VSync, low latency,
  uncapped experimental mode, background throttling, disk/media cache and GPU
  shader cache.
- Per-user Windows GPU preference, conservative process priority (never realtime),
  process-tree RAM monitoring, Windows system CPU/RAM sampling and optional rAF
  FPS/frame-time/input-to-next-frame measurement. The GPU FRAME value is rAF
  frame time, not a claimed GPU adapter utilization percentage.
- Local-only settings storage; no analytics or remote telemetry.

## Build and test on Windows

Requirements: Windows 10/11 x64, a Visual Studio C++ workload, CMake 3.21+,
Rust stable and PowerShell 7+.

```powershell
rustup target add x86_64-pc-windows-msvc
./scripts/build-windows.ps1
```

The script downloads the exact CEF archive, verifies its upstream SHA1, builds
`vortex_cef.dll`, runs the Rust tests and builds the Rust `vortex.dll` client.
It stages CEF's `bootstrap.exe` as `vortex.exe` beside that client DLL (CEF's
M138+ Windows sandbox layout), copies the CEF runtime, smoke-tests `--help` with
a timeout, creates a ZIP and builds an Inno Setup installer. The CI file
`.github/workflows/windows-release.yml` performs the same build on `windows-2025`
and uploads the artifacts.

To build without the installer:

```powershell
./scripts/build-windows.ps1 -SkipInstaller
```

## Release

A maintainer can dispatch the workflow with `publish=true` only after reviewing
the Windows build and tests. The workflow creates/updates `v0.1.0` and attaches
the ready-to-install `Vortex-Setup-Windows-x64.exe`. The ZIP remains a CI
artifact for diagnostics, not a release download.

## Important performance and compatibility limits

CEF's normal **windowed** renderer does not expose an arbitrary 30–360 FPS
limiter, dynamic render-resolution scaling, or frame generation. Those features
cannot be implemented honestly by adding switches or sliders. This version therefore
does not display fake controls for them. `Uncapped` only removes Chromium's frame
rate limit; it does **not** guarantee 200–240 FPS or stable frame time. Actual FPS
depends on the game, CPU/GPU, drivers, display refresh rate and CEF/Chromium.

Windows GPU preference is a per-user preference, not a guarantee that every
Chromium process uses a particular adapter. Graphics flag changes require a restart;
the UI says so instead of claiming a live change. The optional WebGPU and uncapped
modes can be unstable on some games/drivers.

The application does not modify anti-cheat components and does not attach to or
influence other applications' processes. Process priority applies only to Vortex's
own process tree.

## Security and isolation

Only HTTP(S) URLs are accepted; `javascript:`, `data:`, `file:` and internal
browser URLs are rejected. Popups are blocked. CEF subprocesses use the same EXE
and the Windows sandbox is required by default. Profiles and CEF data are stored
under `%LOCALAPPDATA%\Vortex`. Keep the CEF license/credits files when redistributing.
