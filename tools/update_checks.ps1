$ErrorActionPreference = 'Stop'
$root = "$env:TEMP\update-check-$([guid]::NewGuid())"
$env:YAPPR_UPDATE_ROOT = $root
$env:YAPPR_TEST_VAULT = "YapprFixture-$([guid]::NewGuid())"
$env:YAPPR_DATA_DIR = "$root\data"
$env:YAPPR_CURRENT_VERSION = '0.2.0'
$env:YAPPR_UPDATE_RELEASES_URL = ([uri]"$root\rel.json").AbsoluteUri
$env:YAPPR_UPDATE_URL = "$root\up"
$plan = "$root\plan.json"
New-Item -ItemType Directory -Force "$root\up","$root\data" | Out-Null
Copy-Item "$PSScriptRoot\..\install.ps1","$PSScriptRoot\..\crates\app\src\update\worker.ps1" $root
function Check-Status($pattern) {
    $s = & "$root\worker.ps1" check $plan
    if ($s -notmatch $pattern) { throw "Expected $pattern, got $s" }
    Write-Host $s
}
function Set-Release($tag) {
    @{tag_name=$tag;html_url='https://example.invalid';body="- Faster cleanup"+[char]10+"- New voice"} | ConvertTo-Json | Set-Content "$root\rel.json"
}
function Save-Commit($dir,$msg) {
    git -C $dir add -A
    git -C $dir -c user.name=test -c user.email=test@example.com commit -qm $msg
    if ($LASTEXITCODE) { throw 'commit failed' }
}
Set-Release v9.0.0
Check-Status '^notify\|9.0.0.*without git.*example.invalid'
Set-Release v0.1.10-beta2
Check-Status '^current'
Set-Release v0.2.1-beta2
Check-Status '^notify'
Set-Release v0.2rc1
Check-Status '^current'
'off' | Set-Content "$root\.yappr-update"
Check-Status '^off'
$up = "$root\up"
$mine = "$root\mine"
git -C $up init -qb main
'original' | Set-Content "$up\a"
Save-Commit $up 'first'
git clone -q $up $mine
git -C $mine remote set-url origin "$root\nowhere"
$mine | Set-Content "$root\source.txt"
'previous' | Set-Content "$root\current.txt"
'main' | Set-Content "$root\.yappr-update"
Check-Status '^current'
$old = git -C $mine rev-parse HEAD
'second' | Set-Content "$up\a"
Save-Commit $up 'Read-aloud starts faster'
$new = git -C $up rev-parse HEAD
Check-Status "^ready\|main $($new.Substring(0,7))"
$p = Get-Content $plan -Raw | ConvertFrom-Json
if ($p.head -ne $old -or $p.commit -ne $new -or $p.notes -ne 'Read-aloud starts faster' -or (git -C $mine rev-parse HEAD) -ne $old) { throw 'plan changed checkout or wrong notes' }
$env:YAPPR_UPDATE_MUTEX = "Local\yappr-test-$([guid]::NewGuid())"
$mutex = [Threading.Mutex]::new($false,$env:YAPPR_UPDATE_MUTEX)
try {
    if ((& "$root\worker.ps1" switch $plan) -ne 'running' -or (git -C $mine rev-parse HEAD) -ne $old) { throw 'ignored existing app' }
    if ((& "$root\worker.ps1" running $plan) -ne 'running') { throw 'ignored concurrent start' }
    if ((& "$root\worker.ps1" result $plan) -notmatch 'already running') { throw 'missing notice' }
    if (& "$root\worker.ps1" result $plan) { throw 'duplicate notice' }
} finally { $mutex.Dispose() }
'edit' | Set-Content "$mine\a"
Check-Status 'notify.*local edits'
if ((& "$root\worker.ps1" switch $plan) -ne 'skip' -or (Get-Content "$mine\a") -ne 'edit') { throw 'late edit lost' }
git -C $mine restore a
git -C $mine switch -qc feature
Check-Status 'notify.*on the branch'
if ((& "$root\worker.ps1" switch $plan) -ne 'skip') { throw 'branch switch ignored' }
git -C $mine switch -q main
'releases' | Set-Content "$root\.yappr-update"
'{}' | Set-Content "$root\rel.json"
Check-Status '^current'
git -C $up tag v0.3.0
Set-Release v0.3.0
Check-Status '^ready\|0.3.0'
if ((Get-Content $plan -Raw | ConvertFrom-Json).notes -ne 'Faster cleanup; New voice') { throw 'release notes' }
'["v0.3.0"]' | Set-Content "$root\bad-versions.json"
Check-Status '^current'
'main' | Set-Content "$root\.yappr-update"
Check-Status '^ready'
'my change' | Set-Content "$mine\b"
Save-Commit $mine 'mine'
Check-Status 'notify.*changes of its own'
if ((& "$root\worker.ps1" switch $plan) -ne 'skip' -or !(Test-Path "$mine\b")) { throw 'late commit lost' }
git -C $mine checkout -q --detach $old
Check-Status '^ready'
$p = Get-Content $plan -Raw | ConvertFrom-Json
$p | Add-Member NoteProperty new candidate
$p | ConvertTo-Json | Set-Content $plan
if ((& "$root\worker.ps1" switch $plan) -ne 'candidate' -or (git -C $mine rev-parse HEAD) -ne $new) { throw 'detached switch failed' }
& "$root\worker.ps1" rollback $plan
if ((git -C $mine rev-parse HEAD) -ne $old) { throw 'detached rollback failed' }
Check-Status '^current'
