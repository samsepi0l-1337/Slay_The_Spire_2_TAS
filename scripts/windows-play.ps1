# Build + sign + deploy the Harmony mod, launch Slay the Spire 2, then let the Rust agent play and learn.
#   powershell -File scripts\windows-play.ps1 -Characters all
param(
    [string]$Characters = "all",
    [string]$ModelDir = "models",
    [switch]$ObserveOnly
)
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$env:PATH = "$env:USERPROFILE\.cargo\bin;C:\Program Files\dotnet;" + $env:PATH
$Repo = Split-Path -Parent $PSScriptRoot
Set-Location $Repo

Write-Output "=== stop previous agent and game ==="
Get-Process sts2-tas, SlayTheSpire2 -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Seconds 3

Write-Output "=== build agent and mod ==="
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
dotnet build "bridge\Sts2TasMod\Sts2TasMod.csproj" -c Release
if ($LASTEXITCODE -ne 0) { throw "mod build failed" }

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

Write-Output "=== launch game in the console session ==="
schtasks /Create /TN STS2TasLaunch /TR "cmd.exe /c start steam://rungameid/2868840" /SC ONCE /ST 23:59 /F /IT | Out-Null
schtasks /Run /TN STS2TasLaunch | Out-Null
$deadline = (Get-Date).AddMinutes(3)
while (-not ([IO.Directory]::GetFiles("\\.\pipe\") | Where-Object { $_ -like "*sts2-tas" })) {
    if ((Get-Date) -gt $deadline) { throw "named pipe sts2-tas did not appear" }
    Start-Sleep -Seconds 2
}
Write-Output "pipe listening"

New-Item -ItemType Directory -Force -Path $ModelDir | Out-Null
$args = @("play", "--transport", "pipe:sts2-tas", "--model-dir", $ModelDir, "--characters", $Characters, "--cooldown", "1.5", "--delay", "0.5")
if (-not $ObserveOnly) { $args += "--execute" }
$agent = Start-Process -FilePath "target\release\sts2-tas.exe" -ArgumentList $args -WorkingDirectory $Repo `
    -RedirectStandardOutput "$ModelDir\agent.log" -RedirectStandardError "$ModelDir\agent.err" -PassThru -WindowStyle Hidden
Write-Output ("agent pid=" + $agent.Id + " status=$ModelDir\status.json runs=$ModelDir\runs.jsonl")
