param([string] $Group)
$requested = $Group
. "$PSScriptRoot/task27-gates.ps1" -Group 'init' -Task 29
switch ($requested) {
    'preflight' {
        Gate prerequisites $python @('-B','scripts/task29-audit.py')
        Gate smoke cargo @('test','-p','chess-core','-p','chess-bot','-p','chess-store','--features','chess-store/native','--locked')
    }
    'security' {
        Gate spec $python @('-B','tools/check_spec.py')
        Gate diff git @('diff','--check')
        Gate fmt cargo @('fmt','--all','--','--check')
        Gate advisory $python @('-B','scripts/task22-graph.py','--advisories')
        Gate nativegraph $python @('-B','scripts/task29-graph.py')
    }
    'native' {
        $env:TAURI_CONFIG = @{ build = @{ frontendDist = "../$dist" } } | ConvertTo-Json -Depth 3 -Compress
        $flags = @('--manifest-path','src-tauri/Cargo.toml','--locked','--target','x86_64-pc-windows-msvc','--release')
        Gate shellfmt cargo @('fmt','--manifest-path','src-tauri/Cargo.toml','--','--check')
        Gate shelltest cargo (@('test','--lib') + $flags)
        Gate shelllint cargo (@('clippy','--all-targets') + $flags + @('--','-D','warnings'))
        $env:TAURI_CONFIG | Set-Content "$run/windows.json" -Encoding utf8NoBOM
        Gate installer "$env:TEMP/chessrust-task29-cli/node_modules/.bin/tauri.cmd" @('build','--ci','--bundles','nsis','--target','x86_64-pc-windows-msvc','--config',(Resolve-Path "$run/windows.json").Path,'--','--locked')
    }
    default { . "$PSScriptRoot/task27-gates.ps1" -Group $requested -Task 29 }
}
if ($failed) { exit 1 }
