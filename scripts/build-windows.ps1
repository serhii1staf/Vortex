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

& pwsh -NoLogo -NoProfile -File (Join-Path $PSScriptRoot 'prepare-cef.ps1') -Destination $Cef
if ($LASTEXITCODE -ne 0) { throw 'CEF preparation failed' }

Write-Host 'Configuring the native CEF adapter...'
& cmake -S (Join-Path $Root 'native') -B $NativeBuild `
    -DCEF_ROOT=$Cef -DUSE_SANDBOX=ON -DCMAKE_BUILD_TYPE=Release `
    -G 'Visual Studio 17 2022' -A x64
if ($LASTEXITCODE -ne 0) { throw 'CMake configuration failed' }
& cmake --build $NativeBuild --config Release --target vortex_cef
if ($LASTEXITCODE -ne 0) { throw 'Native CEF adapter compilation failed' }

if (-not $SkipTests) {
    Write-Host 'Running Rust tests...'
    & cargo test --manifest-path (Join-Path $Root 'Cargo.toml') --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed' }
}

Write-Host 'Building Vortex.exe...'
& cargo build --release --manifest-path (Join-Path $Root 'Cargo.toml') --target x86_64-pc-windows-msvc
if ($LASTEXITCODE -ne 0) { throw 'Rust release build failed' }

if (Test-Path $Dist) { Remove-Item $Dist -Recurse -Force }
New-Item -ItemType Directory -Path $Dist -Force | Out-Null
$RustOut = Join-Path $Root 'target\x86_64-pc-windows-msvc\release'
Copy-Item (Join-Path $RustOut 'vortex.exe') $Dist -Force
$AdapterCandidates = @(
    (Join-Path $NativeBuild 'bin\Release\vortex_cef.dll'),
    (Join-Path $NativeBuild 'Release\vortex_cef.dll'),
    (Join-Path $NativeBuild 'bin\vortex_cef.dll')
)
$Adapter = $AdapterCandidates | Where-Object { Test-Path $_ } | Select-Object -First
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

Write-Host 'Smoke testing Vortex.exe --help...'
& (Join-Path $Dist 'vortex.exe') --help
if ($LASTEXITCODE -ne 0) { throw 'Vortex.exe --help smoke test failed' }

Compress-Archive -Path (Join-Path $Dist '*') -DestinationPath (Join-Path $Root 'dist\Vortex-windows-x64.zip') -Force

if (-not $SkipInstaller) {
    Write-Host 'Building the Inno Setup installer...'
    & (Join-Path $PSScriptRoot 'build-installer.ps1') -Source $Dist -Output (Join-Path $Root 'dist')
    if ($LASTEXITCODE -ne 0) { throw 'Installer build failed' }
}
Write-Host "Build complete: $Root\dist"
