# Build + sign + deploy the Harmony mod, ask the desktop launcher to start Slay the Spire 2, then let the Rust agent play.
#   powershell -File scripts\windows-play.ps1 -Characters all
#   -ManualLaunch: do not kill the game; wait for it to be closed (by the player or windows-restart.ps1) so the mod DLL
#   unlocks, deploy, then wait for the relaunched game's pipe.
# The game is started by scripts\windows-launcher.ps1 in the desktop session (see there why remote launches fail); this
# script installs it in the Startup folder. Without it running, start the game by hand.
param(
    [string]$Characters = "all",
    [string]$ModelDir = "models",
    [switch]$ObserveOnly,
    [switch]$ManualLaunch
)
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$env:PATH = "$env:USERPROFILE\.cargo\bin;C:\Program Files\dotnet;" + $env:PATH
$Repo = Split-Path -Parent $PSScriptRoot
Set-Location $Repo

Write-Output "=== stop previous agent and game ==="
if ($ManualLaunch) {
    # The running agent keeps playing until the player closes the game.
    Write-Output "waiting for the game to be closed"
    while (Get-Process SlayTheSpire2 -ErrorAction SilentlyContinue) { Start-Sleep -Seconds 5 }
} else {
    Get-Process SlayTheSpire2 -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}
Get-Process sts2-tas -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Seconds 3

Write-Output "=== build agent and mod ==="
# PowerShell 5.1 turns native stderr ("Compiling ...") into a terminating error under Stop when output is redirected
# (the S4U redeploy task logs with *>), so the builds run under Continue and are judged by exit code.
$ErrorActionPreference = "Continue"
cargo build --release 2>&1 | ForEach-Object { "$_" }
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
# The build copies the DLL into the game; if the player relaunched before that (live: MSB3027 "locked by
# SlayTheSpire2.exe"), wait for the game to be closed again instead of giving up with the old mod running.
while ($true) {
    dotnet build "bridge\Sts2TasMod\Sts2TasMod.csproj" -c Release 2>&1 | ForEach-Object { "$_" }
    if ($LASTEXITCODE -eq 0) { break }
    if (-not (Get-Process SlayTheSpire2 -ErrorAction SilentlyContinue)) { throw "mod build failed" }
    Write-Output "the game started before the new mod was deployed; close it again to deploy"
    while (Get-Process SlayTheSpire2 -ErrorAction SilentlyContinue) { Start-Sleep -Seconds 5 }
}
$ErrorActionPreference = "Stop"

$gameMods = "C:\Program Files (x86)\Steam\steamapps\common\Slay the Spire 2\mods\Sts2TasMod"
New-Item -ItemType Directory -Force -Path $gameMods | Out-Null
$cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object { $_.Subject -eq "CN=Sts2TasMod" } | Select-Object -First 1
if (-not $cert) {
    $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=Sts2TasMod" -CertStoreLocation Cert:\CurrentUser\My
}
$cer = Join-Path $env:TEMP "Sts2TasMod.cer"
Export-Certificate -Cert $cert -FilePath $cer | Out-Null
certutil -user -addstore TrustedPublisher $cer | Out-Null
Copy-Item "bridge\Sts2TasMod\bin\Release\net9.0\Sts2TasMod.dll" $gameMods -Force
Copy-Item "bridge\Sts2TasMod\Sts2TasMod.json" $gameMods -Force
$signed = Set-AuthenticodeSignature -FilePath (Join-Path $gameMods "Sts2TasMod.dll") -Certificate $cert
Write-Output ("signed " + $signed.Status)

$startup = Join-Path $env:USERPROFILE "AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Startup"
$launcher = Join-Path $PSScriptRoot "windows-launcher.ps1"
Set-Content (Join-Path $startup "sts2-launcher.cmd") `
    "start `"`" /min powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$launcher`" -ModelDir `"$ModelDir`""
New-Item -ItemType Directory -Force -Path $ModelDir | Out-Null
New-Item -ItemType File -Force -Path (Join-Path $ModelDir "launch.request") | Out-Null
Write-Output "=== launch requested ==="
# It cannot be started from here (that is the point of it); say so instead of silently waiting for the pipe.
if (-not (Get-CimInstance Win32_Process -Filter "Name = 'powershell.exe'" | Where-Object { $_.CommandLine -like "*windows-launcher.ps1*" })) {
    Write-Output "launcher not running: run sts2-launcher.cmd from $startup once, or start Slay the Spire 2 by hand"
}
$deadline = (Get-Date).AddMinutes(60)
while (-not ([IO.Directory]::GetFiles("\\.\pipe\") | Where-Object { $_ -like "*sts2-tas" })) {
    if ((Get-Date) -gt $deadline) { throw "named pipe sts2-tas did not appear" }
    Start-Sleep -Seconds 2
}
Write-Output "pipe listening"

$torchLib = Get-ChildItem "target\release\build" -Recurse -Filter torch_cpu.dll | Where-Object { $_.DirectoryName -like "*\libtorch\lib" } | Select-Object -First 1
if (-not $torchLib) { throw "libtorch DLLs not found under target\release\build" }
Copy-Item "$($torchLib.DirectoryName)\*.dll" "target\release" -Force

Write-Output "=== start agent in the console session (survives ssh logout) ==="
$agent = Join-Path $PSScriptRoot "windows-agent.ps1"
$observe = if ($ObserveOnly) { " -ObserveOnly" } else { "" }
# S4U: no desktop needed (interactive tasks can fail with 0xC0000142); the pipe is reachable from any session.
$user = (Get-Process explorer -IncludeUserName | Select-Object -First 1).UserName
$action = New-ScheduledTaskAction -Execute "powershell.exe" -WorkingDirectory $Repo `
    -Argument "-NoProfile -ExecutionPolicy Bypass -File `"$agent`" -Characters $Characters -ModelDir $ModelDir$observe"
$settings = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero)
Register-ScheduledTask -TaskName STS2TasAgent -Action $action -Settings $settings -Force `
    -Principal (New-ScheduledTaskPrincipal -UserId $user -LogonType S4U) | Out-Null
Start-ScheduledTask -TaskName STS2TasAgent
Write-Output "agent started: status=$ModelDir\status.json runs=$ModelDir\runs.jsonl log=$ModelDir\agent.err"
