# Run from a disposable Windows profile with no earlier testing installation.
param([Parameter(Mandatory)][string]$Installer)
$ErrorActionPreference = 'Stop'
$product = 'ChessRust Testing'
$binary = "$env:LOCALAPPDATA/$product/chessrust-native.exe"
$data = "$env:LOCALAPPDATA/dev.chessrust.testing"
$repository = "$data/repository/chess_rust.redb"
if ((Test-Path "$env:LOCALAPPDATA/$product") -or (Test-Path $data)) {
    throw 'Use a clean profile. Existing installations and data are never replaced by the test.'
}
function Invoke-TestingInstaller([string]$path) {
    $installerProcess = Start-Process -FilePath (Resolve-Path -LiteralPath $path).Path -ArgumentList '/S' -WindowStyle Hidden -PassThru -Wait
    if ($installerProcess.ExitCode -ne 0) {throw "NSIS returned $($installerProcess.ExitCode)"}
}
$version = (Get-Content -Raw src-tauri/tauri.conf.json | ConvertFrom-Json).version
Write-Output "Installer SHA-256 $((Get-FileHash -LiteralPath $Installer).Hash)"
if ((Get-AuthenticodeSignature $Installer).Status -ne 'NotSigned') {throw 'Unexpected signing status'}
Invoke-TestingInstaller $Installer
try {
    $actual = (Get-Item -LiteralPath $binary).VersionInfo.ProductVersion
    if ($actual -notlike "$version*") {throw "Version mismatch $actual"}
    Write-Output "Installed $actual SHA-256 $((Get-FileHash -LiteralPath $binary).Hash)"
    python -B -u scripts/task29-windows.py $binary journey
    if ($LASTEXITCODE) {throw 'Native journey failed'}
    $before = (Get-FileHash -LiteralPath $repository).Hash
    Invoke-TestingInstaller $Installer
    if ($before -ne (Get-FileHash -LiteralPath $repository).Hash) {throw 'Reinstall changed the repository'}
    Write-Output 'Same-version reinstall preserved repository'
} finally {
    $before = if (Test-Path $repository) {(Get-FileHash -LiteralPath $repository).Hash}
    Invoke-TestingInstaller "$env:LOCALAPPDATA/$product/uninstall.exe"
    if (Test-Path $binary) {throw 'Uninstall left a binary'}
    if ($before -and $before -ne (Get-FileHash -LiteralPath $repository).Hash) {throw 'Uninstall changed the repository'}
    Write-Output 'Uninstalled and preserved test data'
}
