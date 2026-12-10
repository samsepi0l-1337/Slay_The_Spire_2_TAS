# Runs the agent against the live game pipe; started by windows-play.ps1 through schtasks.
param(
    [string]$Characters = "all",
    [string]$ModelDir = "models",
    [switch]$ObserveOnly
)
$Repo = Split-Path -Parent $PSScriptRoot
Set-Location $Repo
New-Item -ItemType Directory -Force -Path $ModelDir | Out-Null
$argv = @("play", "--transport", "pipe:sts2-tas", "--model-dir", $ModelDir, "--characters", $Characters, "--cooldown", "1.5", "--delay", "0.5")
if (-not $ObserveOnly) { $argv += "--execute" }
& "target\release\sts2-tas.exe" @argv > "$ModelDir\agent.log" 2> "$ModelDir\agent.err"
