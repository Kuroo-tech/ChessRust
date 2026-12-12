param([ValidateSet('host', 'web', 'browser', 'shell')][string] $Group)

$ErrorActionPreference = 'Stop'
$env:PATH = "$env:USERPROFILE/.cargo/bin;C:/Program Files/Git/cmd;C:/Program Files/nodejs;$env:PATH"
$env:PYTHONUTF8 = '1'
$python = 'C:/Projects/chessrust-venv/Scripts/python.exe'
$run = 'target/task20'
$dist = 'target/task20-dist'
$logs = "$run/commands"
New-Item -ItemType Directory -Force $logs | Out-Null
$utf8 = [Text.UTF8Encoding]::new($false)

function Record-Gate($Name, $Executable, [string[]] $Arguments) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $output = & $Executable @Arguments 2>&1 | ForEach-Object { $_.ToString() }
    $code = $LASTEXITCODE
    $ErrorActionPreference = $previous
    $timer.Stop()
    [IO.File]::WriteAllLines([IO.Path]::GetFullPath("$logs/$Name.log"), [string[]] @($output), $utf8)
    $command = (@($Executable) + ($Arguments | ForEach-Object {
        if ($_ -match '\s') { '"' + $_ + '"' } else { $_ }
    })) -join ' '
    $receipt = @{ command = $command; exit_code = $code; duration_ms = $timer.ElapsedMilliseconds }
    [IO.File]::WriteAllText([IO.Path]::GetFullPath("$logs/$Name.json"), ($receipt | ConvertTo-Json -Compress), $utf8)
    Write-Output "$Name exit $code"
    if ($code -ne 0) {
        $script:failed = $true
        $output | Select-Object -Last 20 | Write-Output
    }
    return
}

$failed = $false
switch ($Group) {
    'host' {
        Record-Gate diff git @('diff', '--check')
        Record-Gate fmt cargo @('fmt', '--all', '--', '--check')
        Record-Gate check cargo @('check', '--workspace', '--all-targets', '--locked')
        Record-Gate clippy cargo @('clippy', '--workspace', '--all-targets', '--locked', '--', '-D', 'warnings')
        Record-Gate test cargo @('test', '--workspace', '--locked')
        Record-Gate native cargo @('test', '-p', 'chess-store', '--features', 'native', '--locked')
        Record-Gate receipt-fixture cargo @('run', '-p', 'chess-store', '--features', 'native', '--example', 'task15_repository', '--locked', '--', "$run/backup-fixture.json")
        Record-Gate spec $python @('-B', 'tools/check_spec.py')
        if (Test-Path -LiteralPath "$run/backup-fixture.json") {
            Record-Gate schema-parity $python @('-B', 'scripts/task15-schema-parity.py', 'target/debug/examples/task15_repository.exe', "$run/backup-fixture.json")
        }
    }
    'web' {
        Record-Gate wasm cargo @('check', '-p', 'chess-core', '-p', 'chess-bot', '-p', 'chess-store', '-p', 'chess-connect', '-p', 'chess-ui', '--target', 'wasm32-unknown-unknown', '--locked')
        Record-Gate web cargo @('clippy', '-p', 'chess-ui', '--features', 'web', '--all-targets', '--target', 'wasm32-unknown-unknown', '--locked', '--', '-D', 'warnings')
        Record-Gate worker cargo @('clippy', '-p', 'chess-bot', '--bin', 'compat-worker', '--no-default-features', '--features', 'web-worker', '--target', 'wasm32-unknown-unknown', '--locked', '--', '-D', 'warnings')
        Record-Gate web-graph cargo @('tree', '-p', 'chess-ui', '--features', 'web', '--target', 'wasm32-unknown-unknown', '--locked', '-e', 'features')
        Record-Gate worker-graph cargo @('tree', '-p', 'chess-bot', '--features', 'web-worker', '--target', 'wasm32-unknown-unknown', '--locked', '-e', 'features')
        Record-Gate trunk trunk @('build', '--release', '--locked', '--dist', $dist)
    }
    'browser' {
        $measure = "$run/bundle-$PID"
        New-Item -ItemType Directory -Force $measure | Out-Null
        Get-ChildItem -LiteralPath $dist -File | Where-Object Name -ne '.trunk-lock' | Copy-Item -Destination $measure
        Record-Gate bundle node @('scripts/task1-bundles.mjs', $measure)
        if (Test-Path -LiteralPath "$logs/bundle.log") {
            $bundle = Get-Content -Raw "$logs/bundle.log" | ConvertFrom-Json
            $ui = $bundle.full.files | Where-Object name -Like 'chess-ui-*.wasm'
            if (-not $ui -or $ui.brotli -ge 850KB) { $failed = $true }
        }
        Record-Gate purity $python @('-B', 'scripts/task1-purity.py', '--dist', $dist)
        Record-Gate e2e $python @('-B', '-u', 'scripts/task20-browser.py', $dist, "$run/browser")
        Record-Gate task19-regression $python @('-B', '-u', 'scripts/task19-browser.py', $dist, "$run/task19-regression")
    }
    'shell' {
        Record-Gate shell-fmt cargo @('fmt', '--manifest-path', 'src-tauri/Cargo.toml', '--', '--check')
        $original = $env:TAURI_CONFIG
        $env:TAURI_CONFIG = @{ build = @{ frontendDist = (Resolve-Path -LiteralPath $dist).Path } } | ConvertTo-Json -Depth 3 -Compress
        try {
            Record-Gate shell cargo @('check', '--manifest-path', 'src-tauri/Cargo.toml', '--all-targets', '--locked', '--target', 'x86_64-pc-windows-msvc')
        } finally {
            $env:TAURI_CONFIG = $original
        }
        Record-Gate shell-graph cargo @('tree', '--manifest-path', 'src-tauri/Cargo.toml', '--locked', '--target', 'x86_64-pc-windows-msvc')
    }
}
if ($failed) { exit 1 }
