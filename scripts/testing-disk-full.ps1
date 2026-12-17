# Exercise a real full NTFS volume on a disposable, elevated GitHub runner only.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:CHESSRUST_RUNNER -ne 'github-hosted') {
    throw 'Requires a GitHub-hosted Windows runner'
}
$label = 'redb-' + [guid]::NewGuid().ToString('N').Substring(0, 12)
$volume = Join-Path $env:RUNNER_TEMP "$label.vhd"
$commands = Join-Path $env:RUNNER_TEMP "$label.txt"
if (Test-Path -LiteralPath $volume) { throw 'Refuse existing image' }
@"
create vdisk file="$volume" maximum=64 type=fixed
select vdisk file="$volume"
attach vdisk
create partition primary
format fs=ntfs label="$label" quick
assign
"@ | Set-Content -LiteralPath $commands -Encoding ascii
try {
    diskpart.exe /s $commands
    if ($LASTEXITCODE) { throw 'Could not create isolated NTFS volume' }
    $disk = Get-DiskImage -ImagePath $volume | Get-Disk
    $fs = @($disk | Get-Partition | Get-Volume | Where-Object FileSystemLabel -eq $label)
    if ($fs.Count -ne 1 -or !$fs[0].DriveLetter -or $fs[0].Size -gt 64MB -or $fs[0].Size -lt 4MB) {
        throw 'Refusing unverified filesystem'
    }
    $root = "$($fs[0].DriveLetter):\"
    $probe = [IO.DriveInfo]::new($root)
    if ($probe.VolumeLabel -ne $label -or $probe.TotalSize -gt 64MB) {throw 'Wrong volume'}
    $env:TASK15_LIMITED_FILESYSTEM = $root
    cargo test -p chess-store --features native --locked --lib native::tests::disk_full_preserves_generation_and_retry -- --ignored --exact --nocapture
    if ($LASTEXITCODE -or !(Test-Path -LiteralPath (Join-Path $root 'store.redb'))) {throw 'ENOSPC test failed'}
} finally {
    Remove-Item Env:TASK15_LIMITED_FILESYSTEM -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath $volume) {
        Dismount-DiskImage -ImagePath $volume
    }
}
