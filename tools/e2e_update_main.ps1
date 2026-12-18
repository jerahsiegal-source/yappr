param([string]$Base='HEAD')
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
    git archive $Base Cargo.toml Cargo.lock crates LICENSE yappr/web yappr/assets -o "$work\base.tar"
    if ($LASTEXITCODE) { throw 'Cannot archive checkout' }
    tar.exe -xf "$work\base.tar" -C $upstream
    if ($LASTEXITCODE) { throw 'Cannot extract checkout' }
    git archive HEAD crates/app/src/update packaging install.ps1 tools/update_host.rs -o "$work\overlay.tar"
    if ($LASTEXITCODE) { throw 'Cannot archive updater' }
    tar.exe -xf "$work\overlay.tar" -C $upstream
    if ($LASTEXITCODE) { throw 'Cannot extract updater' }
    Write-Host "Workspace $(git rev-parse $Base) with updater $(git rev-parse HEAD)"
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

    Set-Content "$app\current.txt" previous
    Set-Content "$app\.yappr-update" main
    Set-Content "$app\source.txt" $mine
    $env:YAPPR_TEST_ASSETS = "$PWD\packaging\native\target\release\update-assets.exe"
    cargo build --locked --release --manifest-path packaging/native/Cargo.toml --bin update-assets
    if ($LASTEXITCODE) { throw 'Cannot build asset tool' }
    cargo test --locked --release --manifest-path packaging/native/Cargo.toml --bin update-host update::tests::daily_build -- --ignored --exact --nocapture
    if ($LASTEXITCODE) { throw 'Daily trial failed' }
    if ((git -C $mine rev-parse HEAD) -ne $old -or (Get-Content "$app\current.txt") -ne 'previous') { throw 'rollback failed' }
    Write-Host 'PASS checkout and version pointer restored'
} finally { Pop-Location }
