param([string]$Work = "$env:TEMP\yappr-$([guid]::NewGuid())",[switch]$FixturesOnly,[string]$InstalledPython)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path "$PSScriptRoot\..").Path
if ($InstalledPython) {
    & $InstalledPython -u "$PSScriptRoot\app3_update.py"
    if ($LASTEXITCODE) { throw 'Installed app update failed' }
    return
}
$app = "$Work\install"
$data = "$Work\profile"
$env:YAPPR_TEST_VAULT = "YapprFixture-$([guid]::NewGuid())"
$env:YAPPR_INSTALL_DIR = $app
$env:YAPPR_DATA_DIR = $data
$env:YAPPR_START_MENU = "$Work\menu"
$env:YAPPR_RUN_FILE = "$Work\run"
$env:YAPPR_TEST_CHORD = 'alt+win'
$env:YAPPR_UPDATE_RELEASES_URL = ([uri]"$Work\latest.json").AbsoluteUri
$env:YAPPR_UPDATE_FIRST_CHECK_S = '0'
$env:YAPPR_UPDATE_POLL_S = '0.25'
$env:YAPPR_UPDATE_HEALTHY_WAIT_S = '8'
$env:CARGO_PKG_VERSION = '0.2.0'
New-Item -ItemType Directory -Force $Work,$data,"$Work\bin" | Out-Null
Write-Host "Scratch $Work"
cargo build --locked --release --manifest-path "$repo\packaging\native\Cargo.toml" --target-dir "$repo\packaging\native\target"
if ($LASTEXITCODE) { throw 'fixture build failed' }
Copy-Item "$repo\packaging\native\target\release\update-host.exe" "$Work\bin\yappr.exe" -Force
Copy-Item "$repo\packaging\native\target\release\update-assets.exe" "$Work\bin" -Force
if ($LASTEXITCODE) { throw 'host failed' }
rustc --edition 2021 "$repo\packaging\launcher.rs" -o "$Work\bin\launcher.exe"
if ($LASTEXITCODE) { throw 'launcher failed' }
Add-Type -AssemblyName System.IO.Compression.FileSystem
function Publish-Fixture($version,$mode) {
    $dir = "$Work\$version"
    New-Item -ItemType Directory -Force $dir | Out-Null
    [IO.File]::WriteAllText("$Work\bin\mode",$mode)
    $zip = "$dir\yappr-windows-x64.zip"
    [IO.Compression.ZipFile]::CreateFromDirectory("$Work\bin",$zip)
    (Get-FileHash $zip).Hash | Set-Content "$zip.sha256" -Encoding ascii
    $assets = foreach ($path in $zip,"$zip.sha256") { @{name=(Split-Path $path -Leaf);browser_download_url=([uri]$path).AbsoluteUri} }
    @{tag_name=$version;assets=$assets;body='- Faster voice'} | ConvertTo-Json -Depth 4 | Set-Content "$Work\latest.json" -Encoding ascii
}
function Wait-For($test,$message) {
    $until = [datetime]::Now.AddSeconds(150)
    while (!( & $test )) {
        if ([datetime]::Now -gt $until) {
            Get-ChildItem $data -Recurse -File | ForEach-Object { if ($_.Name -in 'helper.log','notice','last-update.json','ran') { Get-Content $_.FullName } }
            throw "Timed out $message"
        }
        Start-Sleep -Milliseconds 250
    }
    Write-Host "PASS $message"
}
function Start-Test {
    [IO.File]::Delete("$data\notice")
    Start-Process "$app\yappr.exe" -WindowStyle Hidden
}
function Read-Result {
    $f = Get-ChildItem "$data\update" -Recurse -Filter last-update.json -ErrorAction SilentlyContinue | Select-Object -First 1
    if (!$f) { return }
    # The scheduler can consume the previous notice between enumeration and open.
    try {
        $share = [IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete
        $stream = [IO.File]::Open($f.FullName, 'Open', 'Read', $share)
        try {
            $reader = [IO.StreamReader]::new($stream)
            try { $reader.ReadToEnd() | ConvertFrom-Json } finally { $reader.Dispose() }
        } finally { $stream.Dispose() }
    } catch [IO.IOException] { return }
}
if ($FixturesOnly) { return }
$env:PATH = "$env:SystemRoot\System32;$env:SystemRoot;$env:SystemRoot\System32\WindowsPowerShell\v1.0"
if (Get-Command python -ErrorAction SilentlyContinue) { throw 'Python visible' }
Publish-Fixture 'v0.2.0' 'first'
$sha = "$Work\v0.2.0\yappr-windows-x64.zip.sha256"
$good = Get-Content $sha
'bad' | Set-Content $sha
try { & "$repo\install.ps1" -NoStart; throw 'accepted wrong checksum' }
catch { if ($_ -notmatch 'SHA-256 mismatch') { throw }; Write-Host 'PASS refused wrong checksum' }
$good | Set-Content $sha -Encoding ascii
& "$repo\install.ps1" -NoStart
if (!(Test-Path "$env:YAPPR_START_MENU\Yappr.lnk") -or !(Test-Path "$app\espeak-ng-data\phontab")) { throw 'Install incomplete' }
Write-Host 'PASS fresh install without Python on PATH, shortcut and speech data'
Publish-Fixture 'v0.3.0' 'second'
Set-Content "$data\busy" '1'
Start-Test
Wait-For { Get-ChildItem "$data\update" -Filter plan-*.json -Recurse -ErrorAction SilentlyContinue } 'first automatic check'
Start-Sleep 2
if ((Get-Content "$data\ran") -ne 'first' -or (Read-Result)) { throw 'updated while busy' }
Write-Host 'PASS deferred while busy'
[IO.File]::Delete("$data\busy")
Wait-For { (Read-Result).ok -and (Get-Content "$data\ran") -eq 'second' } 'idle restart and healthy nonce'
Set-Content "$data\manual" '1'
foreach ($mode in 'badcheck','crash','hang') {
    $tag = @{badcheck='v0.4.0';crash='v0.5.0';hang='v0.6.0'}[$mode]
    Publish-Fixture $tag $mode
    Start-Test
    Wait-For { (Get-Content "$data\notice" -ErrorAction SilentlyContinue) -match 'is ready' } "manual check $tag"
    [IO.File]::Delete("$data\restarted")
    Set-Content "$data\stop" '1'
    Wait-For { $result = Read-Result; $result.rolled_back -and $result.new -eq $tag -and (Get-Content "$data\ran") -eq 'second' } "rollback $mode"
    Wait-For { (Get-Content "$data\restarted" -ErrorAction SilentlyContinue) -eq 'second' } 'old executable restarted'
    [IO.File]::Delete("$data\stop")
}
Start-Test
Wait-For { (Get-Content "$data\notice" -ErrorAction SilentlyContinue) -match 'up to date' } 'skips bad release'
Get-ChildItem "$data\update" -Filter bad-versions.json -Recurse | ForEach-Object { Get-Content $_.FullName }
