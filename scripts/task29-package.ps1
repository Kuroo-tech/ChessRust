param([ValidateSet('build','install','upgrade','uninstall','play','portable','recover','grade','premove','board','cold','picker','chooser','inspect')]
      [string] $Step)
. "$PSScriptRoot/task27-gates.ps1" -Group init -Task 29

$series = (Get-Content -Raw src-tauri/tauri.conf.json | ConvertFrom-Json).version
$next = [Version]$series
$upgrade = "$($next.Major).$($next.Minor).$($next.Build + 1)"
# Stable across both versions, distinct from an existing developer repository.
$product = 'ChessRust Qualification'
$id = 'dev.chessrust.qualification'
$release = 'src-tauri/target/x86_64-pc-windows-msvc/release'
$binary = "$env:LOCALAPPDATA/$product/chessrust-native.exe"
$db = "$env:LOCALAPPDATA/$id/repository/chess_rust.redb"
function Get-RepositoryHash {
    (Get-FileHash -LiteralPath $db).Hash
}

if ($Step -eq 'inspect') {
    $allowed = @('S-1-5-18','S-1-5-32-544',[Security.Principal.WindowsIdentity]::GetCurrent().User.Value)
    foreach ($path in (Split-Path $db),$db) {
        $acl = Get-Acl -LiteralPath $path
        foreach ($rule in $acl.GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier])) {
            if ($rule.AccessControlType -eq 'Allow' -and $rule.IdentityReference.Value -notin $allowed) {
                throw 'Unexpected access to qualification repository'
            }
        }
    }
    Write-Output 'Repository directory and file ACL limited to current user, SYSTEM and Administrators'
    $version = (Get-Item $binary).VersionInfo.ProductVersion
    & $python -c "import sys,pathlib; a,b=[pathlib.Path(p).read_bytes() for p in sys.argv[1:]]; i=next(i for i,(x,y) in enumerate(zip(a,b)) if x!=y); assert a[i:i+3]==b'UNK' and a[:i]+b'NSS'+a[i+3:]==b; print('Only NSIS marker changed at offset',i)" "$run/qualification-$version.exe" $binary
    exit $LASTEXITCODE
}
if ($Step -eq 'build') {
    foreach ($version in $series,$upgrade) {
        $config = "$run/qualification-$version.json"
        @{ productName = $product; identifier = $id; version = $version } |
            ConvertTo-Json -Compress | Set-Content $config -Encoding utf8NoBOM
        Gate "package-$version" "$env:TEMP/chessrust-task29-cli/node_modules/.bin/tauri.cmd" @(
            'build','--ci','--bundles','nsis','--target','x86_64-pc-windows-msvc',
            '--config',(Resolve-Path $config).Path,'--','--locked')
        if ($failed) { exit 1 }
        Copy-Item "$release/chessrust-native.exe" "$run/qualification-$version.exe"
    }
    exit 0
}
if ($Step -in 'install','upgrade','uninstall') {
    if ($Step -eq 'install') {
        if ((Test-Path "$env:LOCALAPPDATA/$product") -or (Test-Path "$env:LOCALAPPDATA/$id")) {
            throw 'Qualification profile already present'
        }
    } else {
        $before = Get-RepositoryHash
        Write-Output "Before $before"
    }
    $version = if ($Step -eq 'install') { $series } else { $upgrade }
    $setup = if ($Step -eq 'uninstall') { "$env:LOCALAPPDATA/$product/uninstall.exe" }
             else { "$release/bundle/nsis/${product}_${version}_x64-setup.exe" }
    Write-Output "$Step SHA256 $((Get-FileHash -LiteralPath $setup).Hash)"
    $process = Start-Process -FilePath $setup -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "NSIS exit $($process.ExitCode)" }
    if ($Step -ne 'install') {
        if ($before -ne (Get-RepositoryHash)) { throw 'Repository changed during package operation' }
        Write-Output "Preserved $before"
    }
    if ($Step -eq 'uninstall') {
        if (Test-Path $binary) { throw 'Binary still installed' }
    } else {
        $file = Get-Item $binary
        Write-Output "Installed $($file.VersionInfo.ProductVersion) $((Get-FileHash $binary).Hash)"
        if ($file.VersionInfo.ProductVersion -notlike "$version*") { throw 'Version mismatch' }
        if ((Get-AuthenticodeSignature $binary).Status -ne 'NotSigned') { throw 'Unexpected signature' }
    }
    exit 0
}
Gate "$Step-$((Get-Item $binary).VersionInfo.ProductVersion)" $python @('-B','-u','scripts/task29-windows.py',$binary,$Step)
if ($failed) { exit 1 }
