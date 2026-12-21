[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Source,
    [Parameter(Mandatory=$true)][string]$Output
)
$ErrorActionPreference = 'Stop'
$Root = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$Source = [System.IO.Path]::GetFullPath($Source)
$Output = [System.IO.Path]::GetFullPath($Output)
if (-not (Test-Path (Join-Path $Source 'vortex.exe'))) { throw 'vortex.exe is missing from $Source' }
New-Item -ItemType Directory -Path $Output -Force | Out-Null

$IsccCommand = Get-Command IsCC.exe -ErrorAction SilentlyContinue
$Iscc = if ($IsccCommand) { $IsccCommand.Source } else { $null }
if (-not $Iscc) {
    Write-Host 'Installing Inno Setup compiler with winget...'
    & winget install --id InnoSetup.InnoSetup -e --accept-package-agreements --accept-source-agreements --disable-interactivity --force
    if ($LASTEXITCODE -ne 0) { throw 'Could not install Inno Setup with winget' }
    $IsccCommand = Get-Command IsCC.exe -ErrorAction SilentlyContinue
    if ($IsccCommand) { $Iscc = $IsccCommand.Source }
}
if (-not $Iscc) {
    $Iscc = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'
}
if (-not (Test-Path $Iscc)) { throw 'ISCC.exe was not found after installing Inno Setup' }

Write-Host "Compiling $Output\Vortex-Setup-Windows-x64.exe"
& $Iscc (Join-Path $Root 'installer\vortex.iss')
if ($LASTEXITCODE -ne 0) { throw 'ISCC failed' }
$Installer = Join-Path $Output 'Vortex-Setup-Windows-x64.exe'
if (-not (Test-Path $Installer)) { throw 'Installer output was not produced' }
Get-Item $Installer | Select-Object FullName, Length
