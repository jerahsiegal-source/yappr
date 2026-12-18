# Disposable installation only. Seed a different launcher and exercise a real ZIP upgrade.
$ErrorActionPreference = 'Stop'
$work = "$PWD\target"
$root = "$work\install"
$env:YAPPR_TEST_VAULT = "YapprFixture-$([guid]::NewGuid())"
$env:YAPPR_DATA_DIR = "$work\install-profile"
$old = (Get-Content "$root\current.txt").Trim()
$versions = "$root\versions"
$stale = [guid]::NewGuid().ToString('N')
$busy = [guid]::NewGuid().ToString('N')
New-Item -ItemType Directory -Force "$versions\$stale","$versions\$busy","$versions\unrelated" | Out-Null
Copy-Item "$root\yappr.exe" "$versions\$busy\yappr.exe"
$lock = [IO.File]::Open("$versions\$busy\yappr.exe",'Open','Read','None')
try {
    [IO.File]::AppendAllText("$root\yappr.exe","older build fixture")
    $before = (Get-FileHash "$root\yappr.exe").Hash
    & "$PSScriptRoot\app3_install.ps1"
    $new = (Get-Content "$root\current.txt").Trim()
    $after = (Get-FileHash "$root\yappr.exe").Hash
    "launcher $before -> $after"
    if ($before -eq $after -or $after -ne (Get-FileHash "$versions\$new\launcher.exe").Hash) { throw 'F15 launcher stale' }
    if ($new -eq $old -or !(Test-Path "$versions\$old\yappr.exe") -or (Test-Path "$versions\$stale") -or !(Test-Path "$versions\$busy\yappr.exe") -or !(Test-Path "$versions\unrelated")) { throw 'F15 retention' }
    'PASS retained previous, busy and unrelated folders, removed stale version'
} finally { $lock.Dispose() }
