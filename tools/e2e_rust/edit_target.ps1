# A standard Windows text box (UI Automation can read it, unlike Tk's), for spelling tests.
#   powershell -File edit_target.ps1 <out.json> <text shown above the box>
# Writes what the box holds to <out.json>. "start length" in <out.json>.sel selects that part, as a mouse would.
param([string]$Out, [string]$Above = "")
Add-Type -AssemblyName System.Windows.Forms
$f = New-Object Windows.Forms.Form -Property @{ Text = "Yappr edit target"; Width = 720; Height = 320; TopMost = $true; StartPosition = "CenterScreen" }
$l = New-Object Windows.Forms.Label -Property @{ Text = $Above; Dock = "Top"; Height = 60 }
$t = New-Object Windows.Forms.TextBox -Property @{ Multiline = $true; Dock = "Fill"; HideSelection = $false }
$f.Controls.Add($t); $f.Controls.Add($l)
$f.Add_Shown({ $f.Activate(); $t.Focus() })
$w = New-Object Windows.Forms.Timer -Property @{ Interval = 50 }
$script:last = $null
$w.Add_Tick({
    if ($t.Text -ne $script:last) { $script:last = $t.Text; [IO.File]::WriteAllText($Out, (ConvertTo-Json @{ text = $t.Text })) }
    if (Test-Path "$Out.sel") {
        $a = ([IO.File]::ReadAllText("$Out.sel")).Split(" "); Remove-Item "$Out.sel"
        if ($a.Count -eq 2) { $t.Select([int]$a[0], [int]$a[1]) }
    }
})
$w.Start()
[Windows.Forms.Application]::Run($f)
