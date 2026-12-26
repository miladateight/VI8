# Sets the Windows page file on C: to 24-32 GB, so the game can use more RAM. Needs administrator rights.
# To undo: tick "Automatically manage paging file size for all drives" in the same Windows dialog.
$log = Join-Path $PSScriptRoot 'build\tmp\pagefile.log'
try {
    $pc = Get-CimInstance Win32_ComputerSystem
    if ($pc.AutomaticManagedPagefile) { $pc | Set-CimInstance -Property @{ AutomaticManagedPagefile = $false } -ErrorAction Stop }
    $file = Get-CimInstance Win32_PageFileSetting | Where-Object { $_.Name -like 'C:*' }
    if (-not $file) { $file = New-CimInstance -ClassName Win32_PageFileSetting -Property @{ Name = 'C:\pagefile.sys' } -ErrorAction Stop }
    Get-CimInstance Win32_PageFileSetting | Where-Object { $_.Name -like 'C:*' } |
        Set-CimInstance -Property @{ InitialSize = [uint32]24576; MaximumSize = [uint32]32768 } -ErrorAction Stop
    $now = Get-CimInstance Win32_PageFileSetting | ForEach-Object { "$($_.Name) $($_.InitialSize)-$($_.MaximumSize) MB" }
    "done: $now" | Out-File $log -Encoding utf8
} catch { "failed: $_" | Out-File $log -Encoding utf8 }
