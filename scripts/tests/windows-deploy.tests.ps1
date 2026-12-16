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
