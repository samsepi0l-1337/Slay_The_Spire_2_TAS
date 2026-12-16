# End of a live round: close the game so the STS2TasRedeploy task (windows-play.ps1 -ManualLaunch) rebuilds and deploys
# the mod, then asks the desktop launcher (windows-launcher.ps1) to start the game again. A run in progress is played to
# its end first (at most -WaitRunMinutes), because the next launch abandons the saved run.
param([string]$Characters = "all", [string]$ModelDir = "models", [int]$WaitRunMinutes = 30)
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
. (Join-Path $PSScriptRoot "windows-deploy.ps1")
$statusFile = Join-Path $dir "status.json"
# A missing file means no agent; an empty one is being rewritten (live.rs truncates, then writes), so it throws to be
# polled again like half-written JSON.
$readStatus = {
    if (-not (Test-Path $statusFile)) { return $null }
    $raw = Get-Content $statusFile -Raw
    if ([string]::IsNullOrWhiteSpace($raw)) { throw "status.json is being rewritten" }
    $raw | ConvertFrom-Json
}
# The redeploy task is already waiting for the game to close, so the game is closed within one 2 s poll of the run end,
# before the bridge embarks on the next run (live.rs counts the run on the game-over frame).
$ended = Wait-RunBoundary $readStatus ($WaitRunMinutes * 30) { Start-Sleep -Seconds 2 }
if (-not $ended) { Write-Output "run still in progress after $WaitRunMinutes min; closing anyway" }
Get-Process SlayTheSpire2 -ErrorAction SilentlyContinue | Stop-Process -Force
Write-Output "game closed; redeploy will rebuild, deploy and request a launch"
