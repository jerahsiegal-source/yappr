param([string]$Base='HEAD',[string]$Installed)
# Exercise the daily checkout against a disposable upstream made from this commit.
$ErrorActionPreference = 'Stop'
$work = Join-Path "$PSScriptRoot\..\target" "daily-$([guid]::NewGuid().ToString('N').Substring(0,6))"
$work = [IO.Path]::GetFullPath($work)
$env:YAPPR_TEST_CHORD = 'alt+win'
$env:YAPPR_RUN_FILE = "$work\run"
$env:YAPPR_START_MENU = "$work\menu"
$upstream = "$work\up"
$mine = "$work\checkout"
$app = "$work\install"
$state = "$work\state"
$env:YAPPR_TEST_VAULT = "YapprFixture-$([guid]::NewGuid())"
$env:YAPPR_DATA_DIR = "$work\data"
$env:YAPPR_UPDATE_ROOT = $app
$env:YAPPR_UPDATE_URL = $upstream
New-Item -ItemType Directory -Force $upstream,$app,$state,$env:YAPPR_DATA_DIR | Out-Null
Write-Host "Scratch $work"
Push-Location "$PSScriptRoot\.."
try {
    git archive $Base Cargo.toml Cargo.lock crates LICENSE yappr/web yappr/assets -o "$work\base.tar"
    if ($LASTEXITCODE) { throw 'Cannot archive checkout' }
    & "$env:SystemRoot\System32\tar.exe" -xf "$work\base.tar" -C $upstream
    if ($LASTEXITCODE) { throw 'Cannot extract checkout' }
    git archive HEAD crates/app/src/update packaging install.ps1 tools/update_host.rs -o "$work\overlay.tar"
    if ($LASTEXITCODE) { throw 'Cannot archive updater' }
    & "$env:SystemRoot\System32\tar.exe" -xf "$work\overlay.tar" -C $upstream
    if ($LASTEXITCODE) { throw 'Cannot extract updater' }
    Write-Host "Workspace $(git rev-parse $Base) with updater $(git rev-parse HEAD)"
    git -C $upstream init -q -b main
    git -C $upstream add -A
    git -C $upstream -c user.name=t -c user.email=t@localhost commit -qm first
    git clone -q $upstream $mine
    $old = git -C $mine rev-parse HEAD
    Set-Content "$upstream\fixture" 'new'
    git -C $upstream add fixture
    git -C $upstream -c user.name=t -c user.email=t@localhost commit -qm second
    $new = git -C $upstream rev-parse HEAD
    if (!$old -or !$new -or $old -eq $new) { throw 'Missing fixture commits' }

    Set-Content "$app\current.txt" previous
    Set-Content "$app\.yappr-update" main
    Set-Content "$app\source.txt" $mine
    if ($Installed) {
        $id = (Get-Content "$Installed\current.txt" -Raw).Trim()
        foreach ($name in 'espeak-ng-data','espeak-ng.dll','yappr.exe','current.txt') {
            Copy-Item "$Installed\$name" $app -Recurse -Force
        }
        New-Item -ItemType Directory "$app\versions" | Out-Null
        Copy-Item "$Installed\versions\$id" "$app\versions" -Recurse
        New-Item -ItemType File "$env:YAPPR_DATA_DIR\.onboarded" | Out-Null
        $env:YAPPR_UPDATE_FIRST_CHECK_S='1'
        $env:YAPPR_UPDATE_IDLE_S='0'
        $env:YAPPR_UPDATE_POLL_S='0.5'
        $env:YAPPR_INSTALL_DIR=$app
        $env:YAPPR_API_KEY='fixture-key'
        $env:YAPPR_FAKE_MIC="$work\silence.wav"
        [IO.File]::WriteAllBytes($env:YAPPR_FAKE_MIC,[Convert]::FromBase64String('UklGRiYAAABXQVZFZm10IBAAAAABAAEAgD4AAAB9AAACABAAZGF0YQIAAAAAAA=='))
        # Share only this worktree's build cache on space-constrained machines.
        if ($env:CARGO_TARGET_DIR -and (Test-Path $env:CARGO_TARGET_DIR)) {
            New-Item -ItemType Junction -Path "$app\cargo-target" -Target $env:CARGO_TARGET_DIR | Out-Null
        }
        try {
            Start-Process "$app\yappr.exe" -WindowStyle Hidden
            $end=[datetime]::Now.AddMinutes(30)
            do {
                Start-Sleep -Seconds 3
                $log = Get-Content "$env:YAPPR_DATA_DIR\yappr.log" -Raw -ErrorAction SilentlyContinue
                if ($log -match "Couldn't prepare|couldn't update|Couldn't start|update skipped") { throw $log }
                if ([datetime]::Now -gt $end) { throw "daily timeout $log" }
            } until ($log -match "Yappr updated to main $($new.Substring(0,7))")
            if ((git -C $mine rev-parse HEAD) -ne $new -or (Get-Content "$app\current.txt") -eq $id) {throw 'failed switch'}
            Write-Host $log
            Write-Host "PASS installed scheduler, staged main build and healthy restart $old -> $new"
        } finally {
            Get-Process -Name yappr -ErrorAction SilentlyContinue | Where-Object {$_.Path -like "$app\versions\*\yappr.exe"} | Stop-Process
        }
        return
    }
    $env:YAPPR_TEST_ASSETS = "$PWD\packaging\native\target\release\update-assets.exe"
    cargo build --locked --release --manifest-path packaging/native/Cargo.toml --bin update-assets
    if ($LASTEXITCODE) { throw 'Cannot build asset tool' }
    cargo test --locked --release --manifest-path packaging/native/Cargo.toml --bin update-host update::tests::daily_build -- --ignored --exact --nocapture
    if ($LASTEXITCODE) { throw 'Daily trial failed' }
    if ((git -C $mine rev-parse HEAD) -ne $old -or (Get-Content "$app\current.txt") -ne 'previous') { throw 'rollback failed' }
    Write-Host 'PASS checkout and version pointer restored'
} finally { Pop-Location }
