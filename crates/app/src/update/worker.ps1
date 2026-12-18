# Embedded in yappr.exe. PowerShell supplies Windows JSON, networking, zip and git interop.
param($Action,$Plan)
. "$PSScriptRoot\install.ps1"
[Console]::OutputEncoding = $utf8
$root = $env:YAPPR_UPDATE_ROOT
$state = Split-Path $Plan
function Read-Text($file) {
    if ([IO.File]::Exists($file)) { [IO.File]::ReadAllText($file).Trim() }
}
function Invoke-Git {
    $output = git -C $clone @args
    if ($LASTEXITCODE) { throw "git $($args[0]) failed" }
    ($output -join [Environment]::NewLine).Trim()
}
function Get-Problem($p) {
    if ((Read-Text "$root\current.txt") -ne $p.old) { return 'install changed since check' }
    if ((Read-Text "$root\.yappr-update") -ne $p.channel) { return 'channel changed since check' }
    if ($p.head) {
        if ((Invoke-Git rev-parse HEAD) -ne $p.head) { return 'folder changed since check' }
        if ((Invoke-Git branch --show-current) -ne $p.branch) { return 'branch changed since check' }
        if (Invoke-Git status --porcelain --untracked-files=no) { return 'local edits' }
        if ($p.branch -and $p.branch -ne 'main') { return "on the branch $($p.branch)" }
        git -C $clone merge-base --is-ancestor $p.head $p.commit
        if ($LASTEXITCODE) { return 'changes of its own' }
    }
}
function Compare-Version($left,$right) {
    $a = $left.TrimStart('v','V').Split('.')
    $b = $right.TrimStart('v','V').Split('.')
    for ($i=0; $i -lt [Math]::Min($a.Count,$b.Count); $i++) {
        $diff = [long]($a[$i] -replace '\D.*','') - [long]($b[$i] -replace '\D.*','')
        if ($diff) { return $diff }
    }
    $a.Count - $b.Count
}
function Get-Notes($body) {
    $lines = $body -split '\r?\n' | ForEach-Object { $_.Trim().TrimStart('-','*',[char]0x2022,' ') } | Where-Object { $_ -and !$_.StartsWith('#') }
    $text = $lines -join '; '
    if ($text.Length -gt 160) { return $text.Substring(0,159).TrimEnd(';',' ',',') + [char]0x2026 }
    $text
}
function Find-Update {
    $choice = Read-Text "$root\.yappr-update"
    if ($choice -eq 'off') { return 'off' }
    $old = Read-Text "$root\current.txt"
    $link = 'https://github.com/jerahsiegal-source/yappr/releases'
    $url = if ($env:YAPPR_UPDATE_URL) { $env:YAPPR_UPDATE_URL } else { 'https://github.com/jerahsiegal-source/yappr.git' }
    $daily = $choice -eq 'main'
    if (!$daily) {
        $rel = Get-Release
        $target = $rel.tag_name
        $current = Read-Text "$root\versions\$old\tag"
        if (!$current) { $current = $env:YAPPR_CURRENT_VERSION }
        if (!$target -or (Compare-Version $target $current) -le 0) { return 'current' }
        $label = $target.Substring(1)
        $notes = Get-Notes $rel.body
        if ($rel.html_url) { $link = $rel.html_url }
    }
    if ($clone -and (Test-Path "$clone\.git") -and (Get-Command git -ErrorAction SilentlyContinue)) {
        $head = Invoke-Git rev-parse HEAD
        $branch = Invoke-Git branch --show-current
        $ref = if ($daily) { 'refs/heads/main' } else { "refs/tags/$target" }
        $null = Invoke-Git fetch --quiet --no-tags $url "+$($ref):refs/yappr-update/candidate"
        $commit = Invoke-Git rev-parse 'refs/yappr-update/candidate^{commit}'
        git -C $clone merge-base --is-ancestor $commit $head
        if (!$LASTEXITCODE -and ($daily -or $commit -ne $head)) { return 'current' }
        if ($daily) {
            $target = $commit
            $label = "main $($commit.Substring(0,7))"
            $notes = Get-Notes (Invoke-Git log --no-merges --format=%s -n 3 "$head..$commit")
        }
    } elseif ($daily) { return "notify|main|main requires a git clone|$link" }
    if ((Read-Text "$state\bad-versions.json" | ConvertFrom-Json) -contains $target) { return 'current' }
    $p = [ordered]@{root=$root;old=$old;channel=$choice;clone=$clone;head=$head;branch=$branch;commit=$commit;target=$target;label=$label;notes=$notes;release=$rel;wait_pid=[int]$env:YAPPR_PARENT_PID}
    $why = Get-Problem $p
    if (!$old -or $choice -notin 'main','releases') { $why = "this copy isn't set up for updates (without git or installer)" }
    if ($daily -and !(Get-Command cargo -ErrorAction SilentlyContinue)) { $why = 'Cargo is unavailable' }
    if ($why) { return "notify|$label|$why|$link" }
    Write-Atomic $Plan ($p | ConvertTo-Json -Depth 12)
    "ready|$label"
}
if ($Action -eq 'check') {
    $clone = Read-Text "$root\source.txt"
    Find-Update
    return
}
if ($Action -eq 'result') {
    $file = "$state\last-update.json"
    $r = Read-Text $file | ConvertFrom-Json
    if ($r) {
        if ($r.ok) { "Updated to Yappr $($r.label)|$($r.notes)" }
        else { "Yappr update failed|$($r.reason)" }
        [IO.File]::Delete($file)
    }
    return
}
$p = Read-Text $Plan | ConvertFrom-Json
$root = $p.root
$clone = $p.clone
if ($Action -eq 'stage') {
    $problem = Get-Problem $p
    if ($problem) { throw $problem }
    if ($p.channel -eq 'main') {
        $src = "$root\staging\$([guid]::NewGuid())"
        $null = Invoke-Git clone --quiet --no-checkout --local $clone $src
        git -C $src checkout --quiet --detach $p.commit
        if ($LASTEXITCODE) { throw 'Cannot stage main' }
        $env:CARGO_TARGET_DIR = "$root\cargo-target"
    }
    $id = New-Version $root $p.release $src
    $p | Add-Member NoteProperty new $id
    Write-Atomic $Plan ($p | ConvertTo-Json -Depth 12)
    return
}
function Test-Running {
    if (!$env:YAPPR_UPDATE_MUTEX) { return $false }
    $handle = $null
    if ([Threading.Mutex]::TryOpenExisting($env:YAPPR_UPDATE_MUTEX,[ref]$handle)) {
        $handle.Dispose()
        return $true
    }
    return $false
}
function Save-Result($ok,$reason,$skipped,$back) {
    $r = @{ok=$ok;reason=$reason;skipped=$skipped;rolled_back=$back;old=$p.old;new=$p.target;label=$p.label;notes=$p.notes;at=[datetime]::UtcNow.ToString('o')}
    Write-Atomic "$state\last-update.json" ($r | ConvertTo-Json)
}
if ($Action -eq 'switch') {
    $parent = if ($p.wait_pid) { Get-Process -Id $p.wait_pid -ErrorAction SilentlyContinue }
    if ($parent -and !$parent.WaitForExit(180000)) { throw 'Yappr did not exit' }
    try {
        if (Test-Running) { Save-Result $false 'Yappr already running' $true $false; return 'running' }
        $problem = Get-Problem $p
        if ($problem) { throw $problem }
        if ($p.channel -eq 'main') {
            if ($p.branch) { $null = Invoke-Git merge --quiet --ff-only $p.commit }
            else { $null = Invoke-Git checkout --quiet --detach $p.commit }
        }
        Write-Atomic "$root\current.txt" $p.new
        return $p.new
    } catch {
        Save-Result $false $_.Exception.Message $true $false
        return 'skip'
    }
}
if ($Action -eq 'running') { if (Test-Running) { 'running' }; return }
if ($Action -eq 'success') { Save-Result $true '' $false $false; return }
if ($Action -ne 'rollback') { throw 'Unknown action' }
$back = $false
if ((Read-Text "$root\current.txt") -eq $p.new) {
    Write-Atomic "$root\current.txt" $p.old
    $back = $true
    if ($p.channel -eq 'main' -and (Invoke-Git rev-parse HEAD) -eq $p.commit -and
        (Invoke-Git branch --show-current) -eq $p.branch -and !(Invoke-Git status --porcelain --untracked-files=no)) {
        if ($p.branch) { $null = Invoke-Git reset --keep --quiet $p.head }
        else { $null = Invoke-Git checkout --quiet --detach $p.head }
    }
}
$bad = @(Read-Text "$state\bad-versions.json" | ConvertFrom-Json | ForEach-Object { if ($_) { $_ } })
Write-Atomic "$state\bad-versions.json" (ConvertTo-Json -InputObject @($bad + $p.target | Select-Object -Unique))
Save-Result $false $env:YAPPR_UPDATE_ERROR $false $back
