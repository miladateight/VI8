# Adds or replaces the "Series S Full" profile in both launchers' configs. Current settings stay.
# Series S with full picture options; quality levels at most one step above what the title itself uses there.
# Backs both configs up in "At8 Vi\config-backup" first. Never opens the game or data folders.
$ErrorActionPreference = 'Stop'
if (Get-Process | Where-Object { $_.Name -like 'vodka*' }) { throw 'VODKA is open. Close it first.' }
$own = Join-Path $env:LOCALAPPDATA 'VODKA-i5-9500\launcher-config.json'
$official = Join-Path $env:APPDATA 'app.skuza.vodka\launcher-config.json'
$backup = Join-Path $PSScriptRoot ('config-backup\' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Force $backup | Out-Null
Copy-Item -LiteralPath $own (Join-Path $backup 'own.json')
Copy-Item -LiteralPath $official (Join-Path $backup 'official.json')

$settings = [ordered]@{
    hdr = 'off'; frame_rate = '30'; upscaler = 'dlss'; upscaler_mode = 'native'
    upscaler_sharpening = '0.2'; upscaler_sharpener = 'cas'
    frame_generation = '2x'; frame_generator = 'xess'; reflex = 'on'; frame_pacing = 'off'
    first_person = 'off'; first_person_key = 'f7'; panel_key = 'f11'; perf_alerts = 'auto'
    # As the console has them. All three cost CPU time, the bottleneck here.
    draw_scale = '100%'; crowd_density = '100%'; traffic_density = '100%'
    # Screen effects.
    motion_blur = 'on'; aim_vignette = 'on'; dark_edges = 'on'; depth_of_field = 'on'; vignette = 'on'; heat_haze = 'on'
    # Paid by the GPU: only options checked by VODKA.
    texture_detail = 'full'; texture_sharpness = 'sharp'; anisotropic_filtering = 'on'; full_reflections = 'on'
    # One step above the title's own Series S values (medium or low). Everything not named keeps the title's value.
    directional_shadow_quality = 'high'; local_shadow_quality = 'medium'; lighting_quality = 'high'
    reflection_quality = 'medium'; particle_quality = 'high'; subsurface_scatter_quality = 'high'
    pom_quality = 'high'; tessellation = 'medium'; shadow_alpha_shadow_quality = 'medium'
}
foreach ($file in $own, $official) {
    $config = Get-Content -LiteralPath $file -Raw -Encoding UTF8 | ConvertFrom-Json
    $launch = $config.launch | ConvertTo-Json -Depth 20 | ConvertFrom-Json
    $launch.console = 'series-s'
    $launch.asyncCompute = $false
    $config.profiles | Add-Member -Force -NotePropertyName 'Series S Full' -NotePropertyValue ([pscustomobject]@{
        launch = $launch; settings = [pscustomobject]$settings
    })
    [IO.File]::WriteAllText($file, ($config | ConvertTo-Json -Depth 20), (New-Object Text.UTF8Encoding $false))
    $check = Get-Content -LiteralPath $file -Raw -Encoding UTF8 | ConvertFrom-Json
    "$file : profile has $(@($check.profiles.'Series S Full'.settings.PSObject.Properties).Count) settings, active = $($check.activeProfile)"
}
