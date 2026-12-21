[CmdletBinding()]
param(
    [string]$Destination = ''
)

$ErrorActionPreference = 'Stop'
# Keep this distribution pin in one executable script so CI never depends on
# shell-specific environment files or dot-sourcing scope behavior.
$CEF_VERSION = '158.0.7+g8900448+chromium-158.0.8127.108'
$CEF_ARCHIVE = "cef_binary_$($CEF_VERSION)_windows64_minimal.tar.bz2"
$CEF_SHA1 = '2b5634cb982bdac9463a161e009240fcb2601726'
if ([string]::IsNullOrWhiteSpace($Destination)) {
    $Destination = Join-Path $PSScriptRoot '..\build\cef'
}
if ([string]::IsNullOrWhiteSpace($CEF_VERSION) -or [string]::IsNullOrWhiteSpace($CEF_ARCHIVE)) {
    throw 'CEF configuration was not loaded correctly'
}
Write-Host "Preparing CEF in $Destination"
$Destination = [System.IO.Path]::GetFullPath($Destination)
$ReleaseDll = Join-Path $Destination 'Release\libcef.dll'
if (Test-Path $ReleaseDll) {
    Write-Host "CEF is already prepared at $Destination"
    exit 0
}

New-Item -ItemType Directory -Path $Destination -Force | Out-Null
$Archive = Join-Path $Destination $CEF_ARCHIVE
$EncodedVersion = $CEF_VERSION.Replace('+', '%2B')
$DownloadUrl = "https://cef-builds.spotifycdn.com/cef_binary_${EncodedVersion}_windows64_minimal.tar.bz2"
Write-Host "Downloading CEF $CEF_VERSION (verified by upstream SHA1)..."
Invoke-WebRequest -Uri $DownloadUrl -OutFile $Archive -UseBasicParsing
$ActualHash = (Get-FileHash -Path $Archive -Algorithm SHA1).Hash.ToLower()
if ($ActualHash -ne $CEF_SHA1) {
    Remove-Item $Archive -Force -ErrorAction SilentlyContinue
    throw "CEF SHA1 mismatch. Expected $CEF_SHA1, got $ActualHash"
}

Write-Host "Extracting CEF..."
& tar -xf $Archive -C $Destination
if ($LASTEXITCODE -ne 0) { throw "tar could not extract the CEF archive" }

# Official CEF archives contain a versioned top-level directory. Normalize it
# to Destination so CMake and the packaging script always use the same root.
$FoundDll = Get-ChildItem -Path $Destination -Recurse -Filter 'libcef.dll' -File |
    Where-Object { $_.Directory.Name -eq 'Release' } | Select-Object -First 1
if (-not $FoundDll) {
    Get-ChildItem -Path $Destination -Force | Select-Object Name, FullName
    throw 'CEF Release/libcef.dll is missing after extraction'
}
$CefRoot = Split-Path $FoundDll.Directory.FullName -Parent
if ($CefRoot -ne $Destination) {
    Get-ChildItem -Path $CefRoot -Force | Move-Item -Destination $Destination -Force
    Remove-Item -Path $CefRoot -Recurse -Force
}
$ReleaseDll = Join-Path $Destination 'Release\libcef.dll'
if (-not (Test-Path $ReleaseDll)) { throw 'CEF Release/libcef.dll is missing after normalization' }
Remove-Item $Archive -Force
Write-Host "CEF is ready at $Destination"
