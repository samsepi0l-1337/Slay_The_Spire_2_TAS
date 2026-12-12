# End of a live round: close the game so the STS2TasRedeploy task (windows-play.ps1 -ManualLaunch) rebuilds and deploys
# the mod, then asks the desktop launcher (windows-launcher.ps1) to start the game again.
param([string]$Characters = "all")
$ErrorActionPreference = "Stop"
$Repo = Split-Path -Parent $PSScriptRoot
if (-not (Get-ScheduledTask -TaskName STS2TasRedeploy -ErrorAction SilentlyContinue)) {
    $play = Join-Path $PSScriptRoot "windows-play.ps1"
    $log = Join-Path $Repo "models\redeploy.log"
    $action = New-ScheduledTaskAction -Execute "powershell.exe" -WorkingDirectory $Repo `
        -Argument "-NoProfile -ExecutionPolicy Bypass -Command `"& '$play' -Characters $Characters -ManualLaunch *> '$log'`""
    $user = (Get-Process explorer -IncludeUserName | Select-Object -First 1).UserName
    Register-ScheduledTask -TaskName STS2TasRedeploy -Action $action `
        -Settings (New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero)) `
        -Principal (New-ScheduledTaskPrincipal -UserId $user -LogonType S4U) | Out-Null
    Write-Output "registered STS2TasRedeploy"
}
Start-ScheduledTask -TaskName STS2TasRedeploy
$deadline = (Get-Date).AddSeconds(30)
while ((Get-ScheduledTask -TaskName STS2TasRedeploy).State -ne "Running") {
    if ((Get-Date) -gt $deadline) { throw "STS2TasRedeploy did not start" }
    Start-Sleep -Seconds 1
}
Start-Sleep -Seconds 5
Get-Process SlayTheSpire2 -ErrorAction SilentlyContinue | Stop-Process -Force
Write-Output "game closed; redeploy will rebuild, deploy and request a launch"
