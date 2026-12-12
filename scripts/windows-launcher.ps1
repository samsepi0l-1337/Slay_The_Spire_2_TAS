# Runs in the player's desktop session (installed in the Startup folder by windows-play.ps1) and launches Slay the Spire 2
# when the S4U redeploy asks for it with <ModelDir>\launch.request.
# Remote launches do not work: interactive scheduled tasks die with 0xC0000142, and steam.exe started from ssh/S4U runs
# the game in session 0 (swap_chain_resize ERR_CANT_CREATE), closes the desktop Steam, and dies with the ssh session.
param([string]$ModelDir = "models")
$Repo = Split-Path -Parent $PSScriptRoot
$request = Join-Path $Repo "$ModelDir\launch.request"
$log = Join-Path $Repo "$ModelDir\launcher.log"
while ($true) {
    if (Test-Path $request) {
        Remove-Item $request -Force
        if (-not (Get-Process SlayTheSpire2 -ErrorAction SilentlyContinue)) {
            Start-Process "steam://rungameid/2868840"
            Add-Content $log "$(Get-Date -Format s) launched"
        }
    }
    Start-Sleep -Seconds 3
}
