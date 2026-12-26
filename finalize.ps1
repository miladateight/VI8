# Turns the VODKA i5-9500 install into the final one: profile "Final", no test profiles, one desktop shortcut.
# "Final" is the active "Series S 80" profile renamed, so its live settings (the benchmarked ones) stay as they are.
# Backs the config up in "At8 Vi\config-backup" first. Never opens the game or data folders.
$ErrorActionPreference = 'Stop'
if (Get-Process | Where-Object { $_.Name -like 'vodka*' }) { throw 'VODKA is open. Close it first.' }
$install = Join-Path $env:LOCALAPPDATA 'VODKA-i5-9500'
$own = Join-Path $install 'launcher-config.json'
$backup = Join-Path $PSScriptRoot ('config-backup\' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Force $backup | Out-Null
Copy-Item -LiteralPath $own (Join-Path $backup 'own.json')

$config = Get-Content -LiteralPath $own -Raw -Encoding UTF8 | ConvertFrom-Json
if ($config.activeProfile -notin 'Series S 80', 'Final') { throw "Active profile is '$($config.activeProfile)', expected 'Series S 80'." }
$config.activeProfile = 'Final'
foreach ($name in 'Max Graphics', 'Series S 80', 'Final') { $config.profiles.PSObject.Properties.Remove($name) }
[IO.File]::WriteAllText($own, ($config | ConvertTo-Json -Depth 20), (New-Object Text.UTF8Encoding $false))
$check = Get-Content -LiteralPath $own -Raw -Encoding UTF8 | ConvertFrom-Json
"active: $($check.activeProfile); others: $($check.profiles.PSObject.Properties.Name -join ', ')"
"console=$($check.launch.console) vsync=$($check.launch.vsync) tearing=$($check.launch.allowTearing) resolution=$($check.launch.resolution)"

$desktop = [Environment]::GetFolderPath('Desktop')
$old = Join-Path $desktop 'VODKA i5-9500.lnk'
$new = Join-Path $desktop 'VODKA Final.lnk'
if ((Test-Path -LiteralPath $old) -and -not (Test-Path -LiteralPath $new)) { Rename-Item -LiteralPath $old -NewName 'VODKA Final.lnk' }
$link = (New-Object -ComObject WScript.Shell).CreateShortcut($new)
$link.Description = 'VODKA 0.9.2 - final build for i5-9500 + RTX 3070'
$link.Save()
"shortcut: $new -> $($link.TargetPath)"
