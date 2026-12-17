# Run from a disposable Windows profile with no earlier testing installation.
param([Parameter(Mandatory)][string]$Installer, [string]$PreviousInstaller, [switch]$Extended, [switch]$MeasureStartup)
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
if ($PreviousInstaller) {
    Invoke-TestingInstaller $PreviousInstaller
    $prior = (Get-Item -LiteralPath $binary).VersionInfo.ProductVersion
    if ([version]$prior -ge [version]$version) {throw 'Expected previous testing version'}
    python -B -u scripts/task29-windows.py $binary journey
    if ($LASTEXITCODE) {throw 'Prior journey failed'}
    $database = (Get-FileHash -LiteralPath $repository).Hash
}
Invoke-TestingInstaller $Installer
try {
    if ($PreviousInstaller) {
        if ($database -ne (Get-FileHash -LiteralPath $repository).Hash) {throw 'Upgrade changed the repository'}
        Write-Output "Upgraded $prior to $version without changing saved data"
    }
    $actual = (Get-Item -LiteralPath $binary).VersionInfo.ProductVersion
    if ($actual -notlike "$version*") {throw "Version mismatch $actual"}
    Write-Output "Installed $actual SHA-256 $((Get-FileHash -LiteralPath $binary).Hash)"
    python -B -u scripts/task29-windows.py $binary journey
    if ($LASTEXITCODE) {throw 'Native journey failed'}
    $before = (Get-FileHash -LiteralPath $repository).Hash
    Invoke-TestingInstaller $Installer
    if ($before -ne (Get-FileHash -LiteralPath $repository).Hash) {throw 'Reinstall changed the repository'}
    Write-Output 'Same-version reinstall preserved repository'
    if ($MeasureStartup -and !$Extended) {throw "Startup needs populated extended fixtures"}
    if ($Extended) {
        foreach ($mode in @('lifecycle','portable','chooser','recover','grade','board','premove','system_picker')) {
            python -B -u scripts/task29-windows.py $binary $mode
            if ($LASTEXITCODE) { throw "Failed $mode" }
        }
    }
    if ($MeasureStartup) {
        python -B -u scripts/task29-windows.py $binary cold
        if ($LASTEXITCODE) {throw 'Cold launch test failed'}
    }
} finally {
    $before = if (Test-Path $repository) {(Get-FileHash -LiteralPath $repository).Hash}
    Invoke-TestingInstaller "$env:LOCALAPPDATA/$product/uninstall.exe"
    if (Test-Path $binary) {throw 'Uninstall left a binary'}
    if ($before -and $before -ne (Get-FileHash -LiteralPath $repository).Hash) {throw 'Uninstall changed the repository'}
    Write-Output 'Uninstalled and preserved test data'
}
