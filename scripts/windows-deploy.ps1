# Dot-sourced by windows-play.ps1 (and scripts\tests\windows-deploy.tests.ps1).

# Runs $Build until it succeeds. The mod build copies the DLL into the game, so it fails while the game runs; if the
# player relaunched before the deploy (live: MSB3027 "locked by SlayTheSpire2.exe"), wait for the game to be closed
# again instead of leaving the old mod running. Fails only when the build fails with the game closed.
function Invoke-DeployWhenClosed([scriptblock]$Build, [scriptblock]$GameRunning, [scriptblock]$WaitClosed) {
    while ($true) {
        & $Build
        if ($LASTEXITCODE -eq 0) { return }
        if (-not (& $GameRunning)) { throw "mod build failed" }
        Write-Output "the game started before the new mod was deployed; close it again to deploy"
        & $WaitClosed
    }
}

# Waits until the current run ends so closing the game does not abandon it (round 42: every 10-minute restart abandoned
# the run in progress, so no run could last longer than one round). $ReadStatus returns models\status.json as an object
# or $null (no agent: nothing to lose); it may throw on a half-written file (live.rs rewrites it in place), which counts
# as one more poll. The run has ended when its counter moved, or the agent is on the main menu or game over.
# Returns whether a run boundary was reached within $Polls polls.
function Wait-RunBoundary([scriptblock]$ReadStatus, [int]$Polls, [scriptblock]$Sleep) {
    $start = $null
    for ($i = 0; $i -le $Polls; $i++) {
        $read = $true
        try { $now = & $ReadStatus } catch { $read = $false }
        if ($read) {
            if ($null -eq $now) { return $true }
            if ($null -eq $start) { $start = $now }
            # Not phase "menu" (loading between rooms: phase=menu, ui=loading) nor "terminal" (also every won fight,
            # SnapshotFactory: combat.IsOverOrEnding); a death or a clear moves the run counter.
            if ($now.runs -ne $start.runs -or $now.ui -in "menu", "game_over") { return $true }
        }
        if ($i -lt $Polls) { & $Sleep }
    }
    return $false
}
