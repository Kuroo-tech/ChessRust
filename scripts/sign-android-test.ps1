# Windows-only owner operation. Initialize once with explicit signing authorization.
[CmdletBinding(DefaultParameterSetName='Sign')]
param(
    [Parameter(Mandatory)][string]$JavaHome,
    [Parameter(ParameterSetName='Init', Mandatory)][switch]$Initialize,
    [Parameter(ParameterSetName='Sign', Mandatory)][string]$BuildTools,
    [Parameter(ParameterSetName='Sign', Mandatory)][string]$Candidate,
    [Parameter(ParameterSetName='Sign', Mandatory)][string]$Destination
)
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or $env:GITHUB_ACTIONS) { throw 'Use the approved Windows user profile.' }
$homeDir = Join-Path $env:LOCALAPPDATA 'ChessRustTestingSigner'
$store = Join-Path $homeDir 'testing.p12'
$pass = Join-Path $homeDir 'password.dpapi'
$cert = Join-Path $homeDir 'certificate.der'
$keytool = Join-Path $JavaHome 'bin/keytool.exe'
$java = Join-Path $JavaHome 'bin/java.exe'
if (!(Test-Path -LiteralPath $keytool)) {throw 'Provide a trusted Java runtime with keytool.'}
if ($Initialize) {
    if (Test-Path -LiteralPath $homeDir) {throw 'Signer already exists. Never overwrite or rotate automatically.'}
    $dir = New-Item -ItemType Directory -Path $homeDir
    $acl = Get-Acl -LiteralPath $dir.FullName
    $acl.SetAccessRuleProtection($true,$false)
    $acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new(
        [Security.Principal.WindowsIdentity]::GetCurrent().User,'FullControl','ContainerInherit,ObjectInherit','None','Allow'))
    Set-Acl -LiteralPath $dir.FullName -AclObject $acl
    $password = ConvertTo-SecureString ([Convert]::ToBase64String([Security.Cryptography.RandomNumberGenerator]::GetBytes(40))) -AsPlainText -Force
    ConvertFrom-SecureString $password | Set-Content -LiteralPath $pass -NoNewline
} else {
    $password = Get-Content -LiteralPath $pass -Raw | ConvertTo-SecureString
    $config = Get-Content src-tauri/tauri.conf.json -Raw | ConvertFrom-Json
    $version = $config.version
    $meta = Get-Content -LiteralPath (Join-Path $Candidate 'candidate.json') -Raw | ConvertFrom-Json
    $head = git rev-parse HEAD
    if ($meta.source -ne $head -or $meta.version -ne $version -or $meta.platform -ne 'android-unsigned' -or
        $meta.name -cne "ChessRust-v$version-android-arm64-UNSIGNED.apk") {throw 'Wrong candidate'}
    $apk = Join-Path $Candidate $meta.name
    if ((Get-FileHash -LiteralPath $apk).Hash -ne $meta.sha256) {throw 'APK hash mismatch'}
    $dest = Join-Path $Destination "ChessRust-v$version-android-arm64.apk"
    if (Test-Path -LiteralPath $Destination) {throw 'Use a new output directory.'}
    python -B -c "import runpy,sys;print(runpy.run_path('scripts/native-candidate.py')['verify_arm64'](sys.argv[1]))" $apk
    if ($LASTEXITCODE) {throw 'Incompatible ARM64 library'}
    $inspector = Join-Path $BuildTools 'aapt.exe'
    $signer = Join-Path $BuildTools 'lib/apksigner.jar'
    $info = & $inspector dump badging $apk
    if ($LASTEXITCODE -or !$info[0].Contains("name='$($config.identifier)'") -or
        !$info[0].Contains("versionName='$version'") -or !$info[0].Contains("versionCode='$($config.bundle.android.versionCode)'") -or
        !($info -match "^native-code: 'arm64-v8a'\s*$")) {throw 'Wrong package, version or ABI.'}
    New-Item -ItemType Directory -Path $Destination | Out-Null
}
try {
    $env:CHESSRUST_STORE_PASS = [Net.NetworkCredential]::new('', $password).Password
    if ($Initialize) {
        & $keytool -genkeypair -alias chessrust-test -storetype PKCS12 -keystore $store -storepass:env CHESSRUST_STORE_PASS -validity 10950 -keyalg RSA -keysize 3072 -dname 'CN=ChessRust Android Testing'
        if ($LASTEXITCODE) {throw 'Key generation failed'}
        & $keytool -exportcert -alias chessrust-test -keystore $store -storepass:env CHESSRUST_STORE_PASS -file $cert
        if ($LASTEXITCODE) {throw 'Could not export public certificate'}
    } else {
        & $java -jar $signer sign --ks $store --ks-key-alias chessrust-test --ks-pass env:CHESSRUST_STORE_PASS --v4-signing-enabled false --out $dest $apk
        if ($LASTEXITCODE) {throw 'Signing failed'}
    }
} finally {
    Remove-Item Env:CHESSRUST_STORE_PASS -ErrorAction SilentlyContinue
    $password.Dispose()
}
$pin = (Get-FileHash -LiteralPath $cert).Hash.ToLowerInvariant()
Write-Output "Testing certificate SHA-256 $pin"
if (!$Initialize) {
    & (Join-Path $BuildTools 'zipalign.exe') -c -P 16 4 $dest
    if ($LASTEXITCODE) {throw 'Invalid signed APK alignment'}
    $verified = & $java -jar $signer verify --verbose --print-certs $dest
    if ($LASTEXITCODE -or !($verified -contains "Signer #1 certificate SHA-256 digest: $pin")) {throw 'Unverified APK'}
    $verified | Select-String 'Verified using|certificate SHA-256'
    $original = $meta.sha256
    $meta.name = Split-Path $dest -Leaf
    $meta.bytes = (Get-Item -LiteralPath $dest).Length
    $meta.sha256 = (Get-FileHash -LiteralPath $dest).Hash.ToLowerInvariant()
    $meta.platform = 'android'
    $meta.automated = 'ABI, version and testing signature verified. Physical runtime pending.'
    $meta | Add-Member -NotePropertyName unsigned_sha256 -NotePropertyValue $original
    $meta | Add-Member -NotePropertyName certificate_sha256 -NotePropertyValue $pin
    $meta | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Destination 'candidate.json') -Encoding utf8NoBOM
    Write-Output "Signed testing APK SHA-256 $($meta.sha256)"
}
