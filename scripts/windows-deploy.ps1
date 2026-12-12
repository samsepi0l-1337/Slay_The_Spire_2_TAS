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
