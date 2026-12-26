# Turns VSync on and "Allow tearing" off in the VODKA i5-9500 launcher: current settings and every profile.
# Backs the config up in "At8 Vi\config-backup" first. Never opens the game or data folders.
$ErrorActionPreference = 'Stop'
if (Get-Process | Where-Object { $_.Name -like 'vodka*' }) { throw 'VODKA is open. Close it first.' }
$own = Join-Path $env:LOCALAPPDATA 'VODKA-i5-9500\launcher-config.json'
$backup = Join-Path $PSScriptRoot ('config-backup\' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Force $backup | Out-Null
Copy-Item -LiteralPath $own (Join-Path $backup 'own.json')

$config = Get-Content -LiteralPath $own -Raw -Encoding UTF8 | ConvertFrom-Json
$launches = @($config.launch) + @($config.profiles.PSObject.Properties | ForEach-Object { $_.Value.launch })
foreach ($launch in $launches | Where-Object { $_ }) {
    $launch.vsync = $true
    $launch.allowTearing = $false
}
[IO.File]::WriteAllText($own, ($config | ConvertTo-Json -Depth 20), (New-Object Text.UTF8Encoding $false))
$check = Get-Content -LiteralPath $own -Raw -Encoding UTF8 | ConvertFrom-Json
"active=$($check.activeProfile) vsync=$($check.launch.vsync) allowTearing=$($check.launch.allowTearing) console=$($check.launch.console)"
