# Dependency-free checks for the desktop launcher (CI and the Windows host): exits 1 on the first failure.
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "..\windows-launcher.ps1")
function Assert([bool]$Condition, [string]$What) { if (-not $Condition) { Write-Error "FAIL: $What" } else { "ok: $What" } }

$dir = Join-Path ([IO.Path]::GetTempPath()) ("launcher-" + [guid]::NewGuid())
New-Item -ItemType Directory $dir | Out-Null
$request = Join-Path $dir "launch.request"
$log = Join-Path $dir "launcher.log"
$script:launches = 0
$launch = { $script:launches++ }
try {
    Assert (-not (Invoke-LaunchRequest $request $log $launch { $false })) "no request, no launch"
    New-Item -ItemType File $request | Out-Null
    Assert (Invoke-LaunchRequest $request $log $launch { $false }) "request launches the game"
    Assert (-not (Test-Path $request)) "request is consumed"
    Assert ($script:launches -eq 1 -and (Get-Content $log).Count -eq 1) "one launch logged"
    New-Item -ItemType File $request | Out-Null
    Assert (-not (Invoke-LaunchRequest $request $log $launch { $true })) "running game is not launched twice"
    Assert (-not (Test-Path $request) -and $script:launches -eq 1) "request consumed without a second launch"
} finally {
    Remove-Item $dir -Recurse -Force
}
