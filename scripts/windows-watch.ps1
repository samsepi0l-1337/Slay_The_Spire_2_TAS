# Snapshot of a running session: agent status, recent runs, recent mod log lines.
param([string]$ModelDir = "models")
$Repo = Split-Path -Parent $PSScriptRoot
Set-Location $Repo
Get-Process sts2-tas, SlayTheSpire2 -ErrorAction SilentlyContinue | Format-Table Id, ProcessName, WS -AutoSize
if (Test-Path "$ModelDir\status.json") { Get-Content "$ModelDir\status.json" }
if (Test-Path "$ModelDir\runs.jsonl") { Get-Content "$ModelDir\runs.jsonl" -Tail 10 }
Get-ChildItem $ModelDir -Recurse -Filter meta.json -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Directory.Name): $(Get-Content $_.FullName -Raw)" }
if (Test-Path "$ModelDir\agent.err") { Get-Content "$ModelDir\agent.err" -Tail 5 }
$log = "$env:APPDATA\SlayTheSpire2\logs\godot.log"
if (Test-Path $log) {
    Select-String -Path $log -Pattern "Sts2TasMod|Embarking|fought|died|ERROR" | Select-Object -Last 15 | ForEach-Object { $_.Line }
}
