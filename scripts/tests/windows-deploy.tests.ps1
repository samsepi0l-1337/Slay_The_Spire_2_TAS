# Dependency-free checks for Invoke-DeployWhenClosed: exits 1 on the first failure.
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "..\windows-deploy.ps1")
function Assert([bool]$Condition, [string]$What) { if (-not $Condition) { Write-Error "FAIL: $What" } else { "ok: $What" } }

# Build fails twice while the game runs, then succeeds after it is closed.
$script:builds = 0; $script:waits = 0
$out = Invoke-DeployWhenClosed { $script:builds++; $global:LASTEXITCODE = if ($script:builds -lt 3) { 1 } else { 0 } } { $true } { $script:waits++ }
Assert ($script:builds -eq 3 -and $script:waits -eq 2) "retries after each close while the game was running"
Assert (@($out).Count -eq 2) "says why it waits each time"

# Build fails with the game closed: a real failure.
$failed = $false
try { Invoke-DeployWhenClosed { $global:LASTEXITCODE = 1 } { $false } { } } catch { $failed = $_.Exception.Message -eq "mod build failed" }
Assert $failed "fails when the build fails with the game closed"

# First build succeeds: no waiting.
$script:waits = 0
Invoke-DeployWhenClosed { $global:LASTEXITCODE = 0 } { $true } { $script:waits++ } | Out-Null
Assert ($script:waits -eq 0) "no wait when the deploy succeeds"

# 5a4d7d7: every relaunch before success needs exactly one more wait.
foreach ($relaunches in 0..16) {
    $script:builds = 0
    $script:waits = 0
    Invoke-DeployWhenClosed {
        $script:builds++
        $global:LASTEXITCODE = [int]($script:builds -le $relaunches)
    } { $true } { $script:waits++ } | Out-Null
    Assert ($script:waits -eq $relaunches -and $script:builds -eq $relaunches + 1) "deploy after $relaunches relaunches"
}

# 40f0d0c: stop at argument construction, before the desktop task can be registered.
function New-ScheduledTaskAction($Execute, $WorkingDirectory, $Argument) {
    throw "captured: $Argument"
}
foreach ($characters in "all", "SILENT", "DEFECT,SILENT", "IRONCLAD,DEFECT,REGENT") {
    foreach ($dir in "my models", "C:\runs with spaces") {
        $command = ""
        try {
            & (Join-Path $PSScriptRoot "..\windows-restart.ps1") -Characters $characters -ModelDir $dir
        } catch {
            $command = $_.Exception.Message
            if (-not $command.StartsWith("captured: ")) { throw }
        }
        Assert ($command.Contains("-Characters '$characters' -ModelDir '$dir' -ManualLaunch")) "preserve $characters and $dir"
    }
}

# Round 42: restart waits for the run in progress to end instead of abandoning it.
function Statuses([object[]]$List) { $script:seq = $List; $script:at = 0; { $script:seq[[Math]::Min($script:at++, $script:seq.Count - 1)] } }
$combat = [pscustomobject]@{ runs = 3; ui = $null; phase = "combat" }
$script:sleeps = 0
Assert (Wait-RunBoundary { $null } 5 { $script:sleeps++ }) "no agent status: nothing to wait for"
Assert (Wait-RunBoundary (Statuses @($combat, $combat, [pscustomobject]@{ runs = 4; ui = $null; phase = "combat" })) 5 { $script:sleeps++ }) "run counter moved"
foreach ($end in @(@{ ui = "menu"; phase = "event" }, @{ ui = "game_over"; phase = "combat" }, @{ ui = $null; phase = "terminal" })) {
    $at = [pscustomobject]@{ runs = 3; ui = $end.ui; phase = $end.phase }
    Assert (Wait-RunBoundary (Statuses @($combat, $at)) 5 { }) "boundary at ui=$($end.ui) phase=$($end.phase)"
}
# PR #26 review: a loading frame between rooms (phase=menu, ui=loading) is not the end of the run.
$loadingFrame = [pscustomobject]@{ runs = 3; ui = "loading"; phase = "menu" }
Assert (-not (Wait-RunBoundary (Statuses @($combat, $loadingFrame)) 3 { })) "loading between rooms keeps waiting"
$script:sleeps = 0
Assert (-not (Wait-RunBoundary (Statuses @($combat)) 4 { $script:sleeps++ })) "gives up after the poll limit"
Assert ($script:sleeps -eq 4) "sleeps between polls only"
# PR #26 review: a half-written status.json throws; keep polling instead of failing the restart.
$script:reads = 0
$torn = { $script:reads++; if ($script:reads -le 2) { throw "Invalid JSON primitive" }; if ($script:reads -eq 3) { $combat } else { [pscustomobject]@{ runs = 4; ui = $null; phase = "combat" } } }
Assert (Wait-RunBoundary $torn 5 { }) "unreadable status polls again, then sees the run end"
Assert (-not (Wait-RunBoundary { throw "Invalid JSON primitive" } 3 { })) "status never readable: gives up after the poll limit"
$script:sleeps = 0
Assert (Wait-RunBoundary (Statuses @([pscustomobject]@{ runs = 0; ui = "menu"; phase = "menu" })) 4 { $script:sleeps++ }) "already between runs"
Assert ($script:sleeps -eq 0) "no wait between runs"

# Round 42: windows-restart reads a real status.json (its scriptblock once resolved $status to the function's own
# parameter and threw before the redeploy task was registered).
$dir = Join-Path ([IO.Path]::GetTempPath()) "tas-restart-$PID"
New-Item -ItemType Directory -Force $dir | Out-Null
foreach ($case in @(@{ json = '{"runs":1,"ui":"menu","phase":"menu"}'; note = $null },
                    @{ json = '{"runs":1,"ui":null,"phase":"combat"}'; note = "run still in progress after 0 min; closing anyway" },
                    @{ json = ''; note = "run still in progress after 0 min; closing anyway" })) {
    Set-Content (Join-Path $dir "status.json") $case.json
    $said = @(); $command = ""
    try {
        # Piped so the lines written before the captured throw are kept.
        & (Join-Path $PSScriptRoot "..\windows-restart.ps1") -ModelDir $dir -WaitRunMinutes 0 | ForEach-Object { $said += $_ }
    } catch {
        $command = $_.Exception.Message
        if (-not $command.StartsWith("captured: ")) { throw }
    }
    Assert ($command.StartsWith("captured: ")) "restart reaches the redeploy task with status $($case.json)"
    Assert ((@($said) -contains $case.note) -or ($null -eq $case.note -and $said.Count -eq 0)) "restart says '$($case.note)'"
}
Remove-Item -Recurse -Force $dir
