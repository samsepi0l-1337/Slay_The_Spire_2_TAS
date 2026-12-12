# End of a live round: close the game so the armed STS2TasRedeploy task (windows-play.ps1 -ManualLaunch) rebuilds and
# deploys the mod, then asks the desktop launcher (windows-launcher.ps1) to start the game again.
$ErrorActionPreference = "Stop"
Start-ScheduledTask -TaskName STS2TasRedeploy
$deadline = (Get-Date).AddSeconds(30)
while ((Get-ScheduledTask -TaskName STS2TasRedeploy).State -ne "Running") {
    if ((Get-Date) -gt $deadline) { throw "STS2TasRedeploy did not start" }
    Start-Sleep -Seconds 1
}
Start-Sleep -Seconds 5
Get-Process SlayTheSpire2 -ErrorAction SilentlyContinue | Stop-Process -Force
Write-Output "game closed; redeploy will rebuild, deploy and request a launch"
