# Install the actual release ZIP from a disposable file-backed release feed.
param([string]$Work = "$PWD\target",[string]$Channel = 'off',[string]$Package = "$PSScriptRoot\..\dist")
$ErrorActionPreference = 'Stop'
$env:YAPPR_TEST_VAULT = "YapprFixture-$([guid]::NewGuid())"
$env:YAPPR_DATA_DIR="$Work\install-profile"
$env:YAPPR_RUN_FILE="$Work\run"
$env:YAPPR_START_MENU="$Work\menu"
$env:YAPPR_INSTALL_DIR="$Work\install"
$env:YAPPR_TEST_CHORD='alt+win'
$env:YAPPR_UPDATE_RELEASES_URL=([uri]"$Work\latest.json").AbsoluteUri
$env:ORT_DYLIB_PATH=$null
$env:ESPEAK_DIR=$null
$env:PORTAUDIO_DLL=$null
$zip=(Resolve-Path "$Package\yappr-windows-x64.zip").Path
$assets=foreach($path in $zip,"$zip.sha256") { @{name=(Split-Path $path -Leaf);browser_download_url=([uri]$path).AbsoluteUri} }
@{tag_name='v0.2.0';assets=$assets;body='local test'} | ConvertTo-Json -Depth 4 | Set-Content "$Work\latest.json" -Encoding ascii
New-Item -ItemType Directory -Force $env:YAPPR_START_MENU,$env:YAPPR_DATA_DIR | Out-Null
Set-Content "$env:YAPPR_START_MENU\Murmur.lnk" 'old'
Set-Content $env:YAPPR_RUN_FILE 'old'
$env:PATH="$env:SystemRoot\System32;$env:SystemRoot;$env:SystemRoot\System32\WindowsPowerShell\v1.0"
if(Get-Command python -ErrorAction SilentlyContinue){throw 'Python visible'}
& "$PSScriptRoot\..\install.ps1" -Channel $Channel -NoStart
$lnk=(New-Object -ComObject WScript.Shell).CreateShortcut("$env:YAPPR_START_MENU\Yappr.lnk")
if($lnk.TargetPath -ne "$env:YAPPR_INSTALL_DIR\yappr.exe" -or (Test-Path "$env:YAPPR_START_MENU\Murmur.lnk") -or (Get-Content $env:YAPPR_RUN_FILE) -ne ('"'+$lnk.TargetPath+'"')){throw 'invalid shortcut or Run'}
Write-Output "PASS shortcut and Run point at launcher, legacy shortcut gone, Python absent from PATH"
Get-FileHash $zip,"$env:YAPPR_INSTALL_DIR\versions\$(Get-Content "$env:YAPPR_INSTALL_DIR\current.txt")\yappr.exe" | ForEach-Object {$_.Hash}
