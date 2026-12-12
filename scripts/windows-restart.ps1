# End of a live round: close the game so the STS2TasRedeploy task (windows-play.ps1 -ManualLaunch) rebuilds and deploys
# the mod, then asks the desktop launcher (windows-launcher.ps1) to start the game again.
param([string]$Characters = "all", [string]$ModelDir = "models")
$ErrorActionPreference = "Stop"
$Repo = Split-Path -Parent $PSScriptRoot
# Registered on every call so the task always matches this round's characters and model directory.
$play = Join-Path $PSScriptRoot "windows-play.ps1"
$dir = if ([IO.Path]::IsPathRooted($ModelDir)) { $ModelDir } else { Join-Path $Repo $ModelDir }
$log = Join-Path $dir "redeploy.log"
$action = New-ScheduledTaskAction -Execute "powershell.exe" -WorkingDirectory $Repo `
    -Argument "-NoProfile -ExecutionPolicy Bypass -Command `"& '$play' -Characters '$Characters' -ModelDir '$ModelDir' -ManualLaunch *> '$log'`""
$user = (Get-Process explorer -IncludeUserName | Select-Object -First 1).UserName
Register-ScheduledTask -TaskName STS2TasRedeploy -Action $action -Force `
    -Settings (New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero)) `
    -Principal (New-ScheduledTaskPrincipal -UserId $user -LogonType S4U) | Out-Null
Start-ScheduledTask -TaskName STS2TasRedeploy
$deadline = (Get-Date).AddSeconds(30)
while ((Get-ScheduledTask -TaskName STS2TasRedeploy).State -ne "Running") {
    if ((Get-Date) -gt $deadline) { throw "STS2TasRedeploy did not start" }
    Start-Sleep -Seconds 1
}
Start-Sleep -Seconds 5
Get-Process SlayTheSpire2 -ErrorAction SilentlyContinue | Stop-Process -Force
Write-Output "game closed; redeploy will rebuild, deploy and request a launch"
