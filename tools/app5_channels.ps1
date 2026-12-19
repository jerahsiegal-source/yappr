# Run the installed launcher activation step only, against disposable paths.
$ErrorActionPreference = 'Stop'
$base = Join-Path "$PWD\target" ("channels-" + [guid]::NewGuid())
$env:YAPPR_TEST_VAULT = "YapprFixture-$([guid]::NewGuid())"
$env:YAPPR_INSTALL_DIR = "$base\install"
$env:YAPPR_RUN_FILE = "$base\run"
$env:YAPPR_START_MENU = "$base\menu"
New-Item -ItemType Directory "$base\install","$base\menu" | Out-Null
Copy-Item "$PWD\install.ps1" $base
Copy-Item "$PWD\target\install\yappr.exe" "$base\install"
$id = (Get-Content "$PWD\target\install\current.txt").Trim()
New-Item -ItemType Directory -Force "$base\install\versions\$id" | Out-Null
Copy-Item "$base\install\yappr.exe" "$base\install\versions\$id\launcher.exe"
$file = "$base\install\.yappr-update"
function Assert-Channel($want, $options) {
    & "$base\install.ps1" -ActivateBridge $id @options
    if ((Get-Content $file) -ne $want) { throw "Expected $want" }
    Write-Output "channel $want options $($options.Keys) $($options.Values)"
}
Set-Content "$base\menu\Murmur.lnk" 'old'
Assert-Channel 'releases' @{NoShortcut=$true}
if (!(Test-Path "$base\menu\Murmur.lnk") -or (Test-Path "$base\menu\Yappr.lnk")) { throw 'NoShortcut' }
foreach ($choice in 'main','off','releases') {
    Assert-Channel $choice @{Channel=$choice}
    Assert-Channel $choice @{}
}
$link = (New-Object -ComObject WScript.Shell).CreateShortcut("$base\menu\Yappr.lnk")
if ($link.TargetPath -ne "$base\install\yappr.exe" -or $link.IconLocation -notlike "*yappr.exe,0" -or (Test-Path "$base\menu\Murmur.lnk")) { throw 'shortcut' }
Write-Output "shortcut target and icon verified, legacy gone, $($link.Description)"
Remove-Item -LiteralPath $file
git init -q -b main $base
if ($LASTEXITCODE) { throw 'fixture init' }
git -C $base config core.hooksPath hooks
Assert-Channel 'off' @{}
