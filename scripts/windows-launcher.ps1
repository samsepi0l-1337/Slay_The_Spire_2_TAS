# Runs in the player's desktop session (installed in the Startup folder by windows-play.ps1) and launches Slay the Spire 2
# when the S4U redeploy asks for it with <ModelDir>\launch.request.
# Remote launches do not work: interactive scheduled tasks die with 0xC0000142, and steam.exe started from ssh/S4U runs
# the game in session 0 (swap_chain_resize ERR_CANT_CREATE), closes the desktop Steam, and dies with the ssh session.
# Dot-source to get Invoke-LaunchRequest without the loop (scripts\tests\windows-launcher.tests.ps1).
param([string]$ModelDir = "models")

# One pass: consumes the request; launches unless the game already runs. Returns whether it launched.
function Invoke-LaunchRequest([string]$Request, [string]$Log, [scriptblock]$Launch, [scriptblock]$GameRunning) {
    if (-not (Test-Path $Request)) { return $false }
    Remove-Item $Request -Force
    if (& $GameRunning) { return $false }
    & $Launch
    Add-Content $Log "$(Get-Date -Format s) launched"
    return $true
}

if ($MyInvocation.InvocationName -ne ".") {
    $dir = if ([IO.Path]::IsPathRooted($ModelDir)) { $ModelDir } else { Join-Path (Split-Path -Parent $PSScriptRoot) $ModelDir }
    $request = Join-Path $dir "launch.request"
    $log = Join-Path $dir "launcher.log"
    while ($true) {
        $null = Invoke-LaunchRequest $request $log { Start-Process "steam://rungameid/2868840" } `
            { [bool](Get-Process SlayTheSpire2 -ErrorAction SilentlyContinue) }
        Start-Sleep -Seconds 3
    }
}
