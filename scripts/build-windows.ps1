[CmdletBinding()]
param(
    [switch]$SkipTests,
    [switch]$SkipInstaller
)

$ErrorActionPreference = 'Stop'
$Root = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$Build = Join-Path $Root 'build'
$Dist = Join-Path $Root 'dist\Vortex'
$NativeBuild = Join-Path $Build 'native'
$Cef = Join-Path $Build 'cef'

& (Join-Path $PSScriptRoot 'prepare-cef.ps1') -Destination $Cef
if ($LASTEXITCODE -ne 0) { throw 'CEF preparation failed' }

Write-Host 'Configuring the native CEF adapter...'
& cmake -S (Join-Path $Root 'native') -B $NativeBuild `
    "-DCEF_ROOT=$Cef" -DUSE_SANDBOX=ON -DCMAKE_BUILD_TYPE=Release
if ($LASTEXITCODE -ne 0) { throw 'CMake configuration failed' }
& cmake --build $NativeBuild --config Release --target vortex_cef
if ($LASTEXITCODE -ne 0) { throw 'Native CEF adapter compilation failed' }

if (-not $SkipTests) {
    Write-Host 'Running Rust tests...'
    & cargo test --manifest-path (Join-Path $Root 'Cargo.toml') --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed' }
}

Write-Host 'Building the Vortex client DLL...'
& cargo build --release --lib --manifest-path (Join-Path $Root 'Cargo.toml') --target x86_64-pc-windows-msvc
if ($LASTEXITCODE -ne 0) { throw 'Rust release build failed' }

if (Test-Path $Dist) { Remove-Item $Dist -Recurse -Force }
New-Item -ItemType Directory -Path $Dist -Force | Out-Null
$RustOut = Join-Path $Root 'target\x86_64-pc-windows-msvc\release'
$ClientDll = Join-Path $RustOut 'vortex.dll'
$Bootstrap = Join-Path $Cef 'Release\bootstrap.exe'
if (-not (Test-Path $ClientDll)) { throw "Rust client DLL was not produced: $ClientDll" }
if (-not (Test-Path $Bootstrap)) { throw "CEF bootstrap.exe is missing from the pinned archive: $Bootstrap" }
# CEF M138+ loads vortex.dll from the bootstrap executable with the same base
# name. The Rust client exports RunWinMain/RunConsoleMain.
Copy-Item $ClientDll (Join-Path $Dist 'vortex.dll') -Force
Copy-Item $Bootstrap (Join-Path $Dist 'vortex.exe') -Force
Copy-Item (Join-Path $Root 'native\vortex.exe.manifest') (Join-Path $Dist 'vortex.exe.manifest') -Force
$AdapterCandidates = @(
    (Join-Path $NativeBuild 'bin\Release\vortex_cef.dll'),
    (Join-Path $NativeBuild 'Release\vortex_cef.dll'),
    (Join-Path $NativeBuild 'bin\vortex_cef.dll')
)
$Adapter = $AdapterCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $Adapter) { throw 'vortex_cef.dll was not produced by CMake' }
Copy-Item $Adapter $Dist -Force

# Only runtime files belong in the distributed folder. Import libraries and
# build-only files are deliberately excluded.
Get-ChildItem (Join-Path $Cef 'Release') -File | Where-Object {
    $_.Extension -in @('.dll', '.bin', '.dat', '.json')
} | Copy-Item -Destination $Dist -Force
Copy-Item (Join-Path $Cef 'Resources\*') $Dist -Recurse -Force
Copy-Item (Join-Path $Cef 'LICENSE.txt') (Join-Path $Dist 'CEF-LICENSE.txt') -Force -ErrorAction SilentlyContinue
Copy-Item (Join-Path $Root 'THIRD_PARTY_NOTICES.md') (Join-Path $Dist 'THIRD_PARTY_NOTICES.md') -Force -ErrorAction SilentlyContinue

Write-Host 'Smoke testing the CEF client with a timeout...'
$Exe = Join-Path $Dist 'vortex.exe'
$SmokeExe = $Exe
$SmokeArguments = @('--help')
$ConsoleBootstrap = Join-Path $Cef 'Release\bootstrapc.exe'
$StagedConsoleBootstrap = $null
$StagedConsoleClient = $null
if (Test-Path $ConsoleBootstrap) {
    # CEF rejects the default bootstrap/bootstrapc module name and only accepts
    # a --module override for those default executable names. Instead, use a
    # custom console executable basename with the matching client DLL basename;
    # no bootstrap-only module argument reaches Vortex's argument parser.
    $StagedConsoleBootstrap = Join-Path $Dist 'vortex-console.exe'
    $StagedConsoleClient = Join-Path $Dist 'vortex-console.dll'
    Copy-Item $ConsoleBootstrap $StagedConsoleBootstrap -Force
    Copy-Item $ClientDll $StagedConsoleClient -Force
    $SmokeExe = $StagedConsoleBootstrap
    $SmokeArguments = @('--help')
}
$SmokeOut = Join-Path $Build 'vortex-smoke.stdout.txt'
$SmokeErr = Join-Path $Build 'vortex-smoke.stderr.txt'
$Process = Start-Process -FilePath $SmokeExe -ArgumentList $SmokeArguments -WorkingDirectory $Dist -PassThru -RedirectStandardOutput $SmokeOut -RedirectStandardError $SmokeErr
$Watch = [System.Diagnostics.Stopwatch]::StartNew()
while (-not $Process.HasExited) {
    if ($Watch.Elapsed.TotalSeconds -gt 30) {
        $Process.Kill()
        $Process.WaitForExit()
        Write-Host 'Smoke test timed out. stdout/stderr:'
        Get-Content $SmokeOut, $SmokeErr -ErrorAction SilentlyContinue
        throw 'CEF client smoke test timed out'
    }
    Start-Sleep -Milliseconds 100
}
if ($Process.ExitCode -ne 0) {
    Write-Host "CEF client smoke test failed with exit code $($Process.ExitCode). stdout/stderr:"
    Get-Content $SmokeOut, $SmokeErr -ErrorAction SilentlyContinue
    throw "CEF client smoke test failed with exit code $($Process.ExitCode)"
}
$Process.Dispose()

if ($SmokeExe -ne $Exe) {
    Write-Host 'Smoke testing the native library window...'
    $UiOut = Join-Path $Build 'vortex-ui-smoke.stdout.txt'
    $UiErr = Join-Path $Build 'vortex-ui-smoke.stderr.txt'
    $UiProcess = Start-Process -FilePath $SmokeExe -WorkingDirectory $Dist -PassThru -RedirectStandardOutput $UiOut -RedirectStandardError $UiErr
    Start-Sleep -Seconds 5
    if ($UiProcess.HasExited) {
        Write-Host "Library window exited with code $($UiProcess.ExitCode). stdout/stderr:"
        Get-Content $UiOut, $UiErr -ErrorAction SilentlyContinue
        throw "Library window smoke test failed with exit code $($UiProcess.ExitCode)"
    }
    Write-Host 'Library window stayed running; stopping the smoke-test process tree.'
    & taskkill /PID $UiProcess.Id /T /F | Out-Null
    $UiProcess.WaitForExit(5000) | Out-Null
    if (-not $UiProcess.HasExited) {
        $UiProcess.Kill()
        $UiProcess.WaitForExit()
    }
    $UiProcess.Dispose()
}

Write-Host 'Smoke testing a real CEF page load...'
$ProfileDir = Join-Path $env:LOCALAPPDATA 'Vortex'
$PageUiLog = Join-Path $ProfileDir 'vortex-ui.log'
Remove-Item $PageUiLog -Force -ErrorAction SilentlyContinue
$PageOut = Join-Path $Build 'vortex-page-smoke.stdout.txt'
$PageErr = Join-Path $Build 'vortex-page-smoke.stderr.txt'
$PageProcess = Start-Process -FilePath $SmokeExe -ArgumentList 'https://example.com' -WorkingDirectory $Dist -PassThru -RedirectStandardOutput $PageOut -RedirectStandardError $PageErr
try {
    $PageWatch = [System.Diagnostics.Stopwatch]::StartNew()
    $PageLoaded = $false
    while ($PageWatch.Elapsed.TotalSeconds -lt 20) {
        if ($PageProcess.HasExited) {
            Write-Host "Page smoke process exited with code $($PageProcess.ExitCode)."
            Get-Content $PageOut, $PageErr -ErrorAction SilentlyContinue
            throw 'CEF page smoke process exited unexpectedly'
        }
        if (Test-Path $PageUiLog) {
            $PageLog = Get-Content $PageUiLog -Raw -ErrorAction SilentlyContinue
            if ($PageLog -match 'ERROR|Ошибка загрузки|Не удалось открыть|Не удалось инициализировать|Не удалось сохранить') {
                Write-Host $PageLog
                throw 'CEF page smoke reported an error'
            }
            if ($PageLog -match 'Страница загружена') {
                $PageLoaded = $true
                break
            }
        }
        Start-Sleep -Milliseconds 250
    }
    if (-not $PageLoaded) {
        Write-Host 'Page smoke did not reach the loaded state. Logs:'
        Get-Content $PageUiLog, $PageOut, $PageErr -ErrorAction SilentlyContinue
        throw 'CEF page smoke timed out'
    }
    Write-Host 'CEF page reached the loaded state.'
    Write-Host 'Checking that the loaded page remains stable...'
    Start-Sleep -Seconds 8
    if ($PageProcess.HasExited) {
        Write-Host "Loaded page process exited with code $($PageProcess.ExitCode)."
        Get-Content $PageUiLog, $PageOut, $PageErr -ErrorAction SilentlyContinue
        throw 'CEF page did not remain stable after loading'
    }
    if (Test-Path $PageUiLog) {
        $PageLog = Get-Content $PageUiLog -Raw -ErrorAction SilentlyContinue
        if ($PageLog -match 'ERROR|Ошибка загрузки|Не удалось открыть|Не удалось инициализировать|Не удалось сохранить') {
            Write-Host $PageLog
            throw 'CEF page reported an error during stability check'
        }
    }
    Write-Host 'CEF page remained stable after loading.'
} finally {
    if (-not $PageProcess.HasExited) {
        & taskkill /PID $PageProcess.Id /T /F | Out-Null
        $PageProcess.WaitForExit(5000) | Out-Null
        if (-not $PageProcess.HasExited) {
            $PageProcess.Kill()
            $PageProcess.WaitForExit()
        }
    }
    $PageProcess.Dispose()
}

if ($StagedConsoleBootstrap) { Remove-Item $StagedConsoleBootstrap -Force }
if ($StagedConsoleClient) { Remove-Item $StagedConsoleClient -Force }

Compress-Archive -Path (Join-Path $Dist '*') -DestinationPath (Join-Path $Root 'dist\Vortex-windows-x64.zip') -Force

if (-not $SkipInstaller) {
    Write-Host 'Building the Inno Setup installer...'
    & (Join-Path $PSScriptRoot 'build-installer.ps1') -Source $Dist -Output (Join-Path $Root 'dist')
    if ($LASTEXITCODE -ne 0) { throw 'Installer build failed' }
}
Write-Host "Build complete: $Root\dist"
