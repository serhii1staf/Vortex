[CmdletBinding()]
param(
    [string]$Destination = ''
)

$ErrorActionPreference = 'Stop'
$ConfigPath = Join-Path $PSScriptRoot 'cef.env'
Write-Host "Loading CEF configuration from $ConfigPath"
. $ConfigPath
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
if (-not (Test-Path $ReleaseDll)) { throw "CEF Release/libcef.dll is missing after extraction" }
Remove-Item $Archive -Force
Write-Host "CEF is ready at $Destination"
