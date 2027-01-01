# vi8-pack.ps1 0.2.0 CORE.exe LAUNCHER.exe DARNER.exe : makes the files of one release in "dist\0.0.18": a setup, a portable zip, SHA256SUMS.txt.
# With -FullMod FOLDER the same twice more as "VI8-Full-Mod-...": VI8 with the mark that has it put the mods in at its first start
# (mods\FULL-MOD.md), and the archives of FOLDER, unchanged as their makers released them, so that these need no download.
# With -OldRadeon FOLDER the core for Radeon cards before the RX 6000 goes in too: FOLDER\vi8-runtime.exe (branch legacy-gpu) and FOLDER\shader-replace.
# Only the files named here go in: the programs, the replacement shaders (ours, no game data), the scripts and the licences.
# Refuses when a file holds a private path, an e-mail address or anything not on the list. Needs NSIS (makensis) for the setup.
param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version, [Parameter(Mandatory)][string]$Core,
      [Parameter(Mandatory)][string]$Launcher, [Parameter(Mandatory)][string]$Native, [string]$Shaders, [string]$FullMod,
      [string]$OldRadeon)
$ErrorActionPreference = 'Stop'
if (-not $Shaders) { $Shaders = "$PSScriptRoot\vodka-win64\shader-replace" }
$src = "$PSScriptRoot\VI8-next"; $dist = "$PSScriptRoot\dist\$Version"; $load = "$dist\VI8"
$nsis = Get-Command makensis -EA 0 | Select-Object -First 1 -Expand Source
if (-not $nsis) { $nsis = "$(Split-Path -Qualifier $PSScriptRoot)\Works\Tools\windows\nsis\makensis.exe" }
if (Test-Path $dist) { throw "$dist exists already" }
New-Item -ItemType Directory "$load\licenses", "$load\scripts" -Force | Out-Null
Copy-Item -LiteralPath $Core "$load\vi8-runtime.exe"; Copy-Item -LiteralPath $Launcher "$load\VI8.exe"
Copy-Item "$PSScriptRoot\LICENSE", "$PSScriptRoot\README.md", "$PSScriptRoot\VERSIONS.md", "$PSScriptRoot\CREDITS.md" $load
Copy-Item "$src\scripts\get-runtimes.ps1" "$load\scripts"
# The engine (engines\native).
Copy-Item -LiteralPath $Native "$load\VI8-Engine.exe"; Copy-Item "$PSScriptRoot\build\native\darner\LICENSE" "$load\licenses\Darner-LICENSE.txt"
Copy-Item "$PSScriptRoot\build\native\darner\NOTICE.md" "$load\licenses\Darner-NOTICE.txt"
Copy-Item "$PSScriptRoot\build\native\darner\THIRD-PARTY-NOTICES.md" "$load\licenses\Darner-THIRD-PARTY-NOTICES.txt"
if ($OldRadeon) {
    Copy-Item -LiteralPath "$OldRadeon\vi8-runtime.exe" "$load\vi8-runtime-rx.exe"; Copy-Item -LiteralPath "$OldRadeon\shader-replace" "$load\shader-replace-rx" -Recurse
    Copy-Item "$PSScriptRoot\engines\old-radeon\FidelityFX-LICENSE.txt" "$load\licenses"
}
# The keyboard and mouse (keyboard\ in the source, built by build\tmp\keyboard.ps1); its files with the keys are the player's and never in here.
New-Item -ItemType Directory "$load\keyboard" | Out-Null
Copy-Item "$PSScriptRoot\build-vi8\keyboard\release\native_input.dll" "$load\keyboard\vi8-keyboard.dll"
Copy-Item "$PSScriptRoot\keyboard\LICENSE" "$load\licenses\Keyboard-LICENSE.txt"
$own = @{ 'Archivo-OFL' = 'crates\vi8-overlay\assets\OFL.txt'; 'D3D12MA-LICENSE' = 'crates\vi8-gpu\d3d12ma\LICENSE.txt'
    'D3D12MA-NOTICES' = 'crates\vi8-gpu\d3d12ma\NOTICES.txt'; 'NIS-LICENSE' = 'crates\vi8-gpu\src\nis\LICENSE.txt'
    'VI-Ultrawide-CREDITS' = 'crates\vi8-ultrawide\CREDITS.txt'; 'opus-COPYING' = 'third-party\opus-1.5.2\COPYING'
    'libdeflate-COPYING' = 'third-party\libdeflate-1.27\COPYING' }
foreach ($n in $own.Keys) { Copy-Item -LiteralPath "$src\$($own[$n])" "$load\licenses\$n.txt" }
Copy-Item -LiteralPath $Shaders "$load\shader-replace" -Recurse
# One file of a mod that VI8 has mended (mods\modmee: what and how).
New-Item -ItemType Directory "$load\fixes" | Out-Null
Copy-Item "$PSScriptRoot\build\newmods\modmee-out\modmee_core.dll" "$load\fixes\modmee_core-0.43.8.dll"
Copy-Item "$PSScriptRoot\mods\modmee\README.md" "$load\fixes\modmee.md"; Copy-Item "$PSScriptRoot\LICENSE" "$load\licenses\Modmee-LICENSE.txt"

function Out-Package([string]$Name, [string[]]$Defines) {
$files = Get-ChildItem $load -Recurse -File
$odd = $files | Where-Object { $_.FullName.Substring($load.Length + 1) -notmatch '^((vi8-runtime|vi8-runtime-rx|VI8-Engine)\.exe|keyboard\\vi8-keyboard\.dll|VI8\.exe|LICENSE|(README|VERSIONS|CREDITS)\.md|scripts\\get-runtimes\.ps1|licenses\\[\w-]+\.txt|fixes\\(modmee_core-[\d.]+\.dll|modmee\.md)|full-mod\.txt|FULL-MOD\.md|mods_downloads\\(VISE-Runner-Bundle|NativeFirstPerson|NativeQuit|ModmeeCharacterEditor)-[\w.-]+\.zip|shader-replace(-rx)?\\((nvidia-od|wave64|no-ray|no-ray64)\\)?(heap-\d+\\)?[0-9a-f]{16}\.(compute|pixel|vertex|mesh)\.(dxil|views|interface|cbvs|srvs|tsrvs|tuavs))$' }
if ($odd) { throw "not on the list: $($odd.FullName -join ', ')" }
$latin = [Text.Encoding]::GetEncoding(28591)
foreach ($f in $files) {
    $b = [IO.File]::ReadAllBytes($f.FullName)
    foreach ($t in $latin.GetString($b), [Text.Encoding]::Unicode.GetString($b)) {
        $hit = [regex]::Match($t, "GTA6[.]Xbox|[\\/]Users[\\/]+$([regex]::Escape($env:USERNAME))|[\w.]+@gmail\.com", 'IgnoreCase')
        if ($hit.Success) { throw "private text in $($f.Name): at $($hit.Index)" }
    }
}
$list = $files | ForEach-Object { 'Delete "$INSTDIR\' + $_.FullName.Substring($load.Length + 1) + '"' }
$list = @($list) + (Get-ChildItem "$load\shader-replace*" -Recurse -Directory | Sort-Object { $_.FullName.Length } -Descending | ForEach-Object { 'RMDir "$INSTDIR\' + $_.FullName.Substring($load.Length + 1) + '"' })
if (Test-Path "$load\shader-replace-rx") { $list = @($list) + 'RMDir "$INSTDIR\shader-replace-rx"' }
Set-Content "$dist\uninstall.nsh" $list -Encoding ascii
$setup = "$dist\$Name-$Version-Setup.exe"
& $nsis /V2 @Defines "/DVERSION=$Version" "/DPAYLOAD=$load" "/DICON=$src\launcher\src-tauri\icons\icon.ico" "/DOUTFILE=$setup" "/DUNINSTALL_FILES=$dist\uninstall.nsh" "$src\scripts\vi8-setup.nsi"
if ($LASTEXITCODE -or -not (Test-Path $setup)) { throw 'no setup made' }
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($load, "$dist\$Name-$Version-portable.zip", 'Optimal', $false)
}
Out-Package 'VI8' @()
if ($FullMod) {
    New-Item -ItemType Directory "$load\mods_downloads" | Out-Null
    Copy-Item "$FullMod\*.zip" "$load\mods_downloads"
    Copy-Item "$PSScriptRoot\mods\FULL-MOD.md" "$load\FULL-MOD.md"
    Set-Content "$load\full-mod.txt" "VI8 puts the mods of FULL-MOD.md in at its first start and removes this file then. Without it they wait on the Mods page." -Encoding ascii
    Out-Package 'VI8-Full-Mod' @('/DFULL')
}
# (Plain line ends, as `sha256sum -c` wants them.)
$sums = Get-ChildItem "$dist\VI8-*" | ForEach-Object { "$((Get-FileHash $_.FullName).Hash.ToLower())  $($_.Name)" }
[IO.File]::WriteAllText("$dist\SHA256SUMS.txt", ($sums -join "`n") + "`n")
Remove-Item "$dist\uninstall.nsh"; Remove-Item $load -Recurse
Get-ChildItem $dist | ForEach-Object { "{0,-30} {1,6:n1} MB" -f $_.Name, ($_.Length / 1MB) }
