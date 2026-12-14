param([string] $Group, [ValidateSet('27','29')] [string] $Task = '27')
$ErrorActionPreference = 'Stop'
$env:PATH = "$env:USERPROFILE/.cargo/bin;C:/Program Files/Git/cmd;C:/Program Files/nodejs;$env:PATH"
$env:PYTHONUTF8 = '1'
$python = 'C:/Projects/chessrust-venv/Scripts/python.exe'
$run = "target/task$Task"
$dist = "target/task$Task-dist"
$env:CHESSRUST_GATE_RUN = $run
$logs = "$run/commands"
New-Item -ItemType Directory -Force $logs | Out-Null

function Gate($Name, $Executable, [string[]] $Arguments) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $ErrorActionPreference = 'Continue'
    $output = & $Executable @Arguments 2>&1 | ForEach-Object { $_.ToString() }
    $code = $LASTEXITCODE
    $timer.Stop()
    [IO.File]::WriteAllLines([IO.Path]::GetFullPath("$logs/$Name.log"), [string[]] @($output))
    $command = (@($Executable) + ($Arguments | ForEach-Object {
        if ($_ -match '\s') { '"' + $_ + '"' } else { $_ }
    })) -join ' '
    @{ command = $command; exit_code = $code; duration_ms = $timer.ElapsedMilliseconds } |
        ConvertTo-Json -Compress | Set-Content -Encoding utf8 "$logs/$Name.json"
    Write-Output "$Name exit $code"
    if ($code -ne 0) {
        $script:failed = $true
        $output | Select-Object -Last 20 | Write-Output
    }
}

$failed = $false
switch ($Group) {
    'preflight' {
        Gate audit $python @('-B','scripts/task27-audit.py')
        Gate smoke cargo @('test','-p','chess-core','-p','chess-bot','-p','chess-store','--features','chess-store/native','--locked')
    }
    'host' {
        Gate diff git @('diff', '--check')
        Gate fmt cargo @('fmt', '--all', '--', '--check')
        Gate check cargo @('check', '--workspace', '--all-targets', '--locked')
        Gate clippy cargo @('clippy', '--workspace', '--all-targets', '--locked', '--', '-D', 'warnings')
        Gate tests cargo @('test', '--workspace', '--locked')
        Gate spec $python @('-B', 'tools/check_spec.py')
        Gate graph $python @('-B','scripts/task22-graph.py')
    }
    'web' {
        Gate wasm cargo @('check', '-p', 'chess-core', '-p', 'chess-bot', '-p', 'chess-store', '-p', 'chess-connect', '-p', 'chess-ui', '--target', 'wasm32-unknown-unknown', '--locked')
        Gate web cargo @('clippy', '-p', 'chess-ui', '--features', 'web', '--all-targets', '--target', 'wasm32-unknown-unknown', '--locked', '--', '-D', 'warnings')
        Gate worker cargo @('clippy', '-p', 'chess-bot', '--bin', 'compat-worker', '--no-default-features', '--features', 'web-worker', '--target', 'wasm32-unknown-unknown', '--locked', '--', '-D', 'warnings')
        Gate trunk trunk @('build', '--release', '--locked', '--dist', $dist)
        $env:TAURI_CONFIG = @{ build = @{ frontendDist = "../$dist" } } | ConvertTo-Json -Depth 3 -Compress
        Gate windows-shell cargo @('check', '--manifest-path', 'src-tauri/Cargo.toml', '--all-targets', '--locked', '--target', 'x86_64-pc-windows-msvc')
    }
    'browser' {
        $measure = "$run/bundle-$PID"
        New-Item -ItemType Directory -Force $measure | Out-Null
        Get-ChildItem -LiteralPath $dist -File | Where-Object Name -ne '.trunk-lock' | Copy-Item -Destination $measure
        Gate bundle node @('scripts/task1-bundles.mjs', $measure)
        Gate purity $python @('-B', 'scripts/task1-purity.py', '--dist', $dist)
        Gate study $python @('-B', '-u', 'scripts/task21-browser.py', $dist, "$run/study")
        Gate arena $python @('-B', '-u', 'scripts/milestone-browser.py', 'arena', $dist, "$run/arena")
        Gate board $python @('-B', '-u', 'scripts/milestone-browser.py', 'board', $dist, "$run/board")
    }
    'pwa' {
        Gate package $python @('-B','scripts/package-pwa.py',$dist,"$run/site")
        Gate size node @('scripts/task1-bundles.mjs',"$run/site")
        Gate runtime $python @('-B','-u','scripts/task27-browser.py',"$run/site")
    }
    'installed' {
        Gate installed $python @('-B','-u','scripts/task27-browser.py',"$run/site",'installed')
    }
    'runtime' {
        Gate runtime $python @('-B','-u','scripts/task27-browser.py',"$run/site")
    }
    'arena' {
        Gate arena $python @('-B', '-u', 'scripts/milestone-browser.py', 'arena', $dist, "$run/arena")
    }
}
if ($failed) { exit 1 }
