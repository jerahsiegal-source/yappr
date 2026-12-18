# Exercise the daily checkout against a disposable upstream made from this commit.
$ErrorActionPreference = 'Stop'
$work = Join-Path $env:TEMP "yappr-daily-$([guid]::NewGuid())"
$upstream = "$work\up"
$mine = "$work\checkout"
$app = "$work\install"
$state = "$work\state"
$env:YAPPR_DATA_DIR = "$work\data"
$env:YAPPR_UPDATE_ROOT = $app
$env:YAPPR_UPDATE_URL = $upstream
New-Item -ItemType Directory -Force $upstream,$app,$state,$env:YAPPR_DATA_DIR | Out-Null
Write-Host "Scratch $work"
Push-Location "$PSScriptRoot\.."
try {
    git archive HEAD Cargo.toml Cargo.lock crates packaging install.ps1 LICENSE -o "$work\base.tar"
    if ($LASTEXITCODE) { throw 'Cannot archive checkout' }
    tar.exe -xf "$work\base.tar" -C $upstream
    if ($LASTEXITCODE) { throw 'Cannot extract checkout' }
    git -C $upstream init -q -b main
    git -C $upstream add -A
    git -C $upstream -c user.name=t -c user.email=t@example.com commit -qm first
    git clone -q $upstream $mine
    $old = git -C $mine rev-parse HEAD
    Set-Content "$upstream\fixture" 'new'
    git -C $upstream add fixture
    git -C $upstream -c user.name=t -c user.email=t@example.com commit -qm second
    $new = git -C $upstream rev-parse HEAD
    if (!$old -or !$new -or $old -eq $new) { throw 'Missing fixture commits' }
    Copy-Item install.ps1,crates/app/src/update/worker.ps1 $state
    Set-Content "$app\current.txt" previous
    Set-Content "$app\.yappr-update" main
    Set-Content "$app\source.txt" $mine
    $plan = "$state\plan.json"
    & "$state\worker.ps1" check $plan
    & "$state\worker.ps1" stage $plan
    if ((git -C $mine rev-parse HEAD) -ne $old) { throw 'stage moved checkout' }
    $id = & "$state\worker.ps1" switch $plan
    if ((git -C $mine rev-parse HEAD) -ne $new -or !(Test-Path "$app\versions\$id\yappr.exe")) { throw 'switch failed' }
    Write-Host "PASS staged cargo build, main advanced $old -> $new"
    & "$state\worker.ps1" rollback $plan
    if ((git -C $mine rev-parse HEAD) -ne $old -or (Get-Content "$app\current.txt") -ne 'previous') { throw 'rollback failed' }
    Write-Host 'PASS checkout and version pointer restored'
} finally { Pop-Location }
