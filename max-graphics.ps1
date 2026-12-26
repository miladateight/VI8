# Adds or replaces the "Max Graphics" profile in both launchers' configs. Current settings stay.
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
    # Paid by the CPU, the bottleneck: a step lower.
    draw_scale = '50%'; crowd_density = '25%'; traffic_density = '40%'
    # Screen effects.
    motion_blur = 'on'; depth_of_field = 'on'; vignette = 'on'; heat_haze = 'on'
    # Paid by the GPU: the highest value each option has.
    texture_detail = 'full'; texture_sharpness = 'sharp'; anisotropic_filtering = 'on'; texture_quality = 'ultra'
    global_illumination_quality = 'ultra'; lighting_quality = 'ultra'; alpha_transmission = 'ultra'
    reflection_quality = 'ultra'; full_reflections = 'on'; mirror_quality = 'ultra'
    directional_shadow_quality = 'ultra'; local_shadow_quality = 'ultra'; shadow_soft_shadows = 'ultra'
    directional_screen_space_shadow_quality = '3'; shadow_alpha_shadow_quality = 'ultra'
    volumetrics_quality = 'ultra'; volumetrics_lighting_quality = 'ultra'
    water_quality = 'ultra'; water_lighting_quality = 'ultra'
    particle_quality = 'ultra'; subsurface_scatter_quality = 'ultra'
    decal_quality = 'ultra'; pom_quality = 'ultra'; tessellation = 'ultra'
    ssro_sample_count = '8'; timecycle_quality = 'ultra'
}
foreach ($file in $own, $official) {
    $config = Get-Content -LiteralPath $file -Raw -Encoding UTF8 | ConvertFrom-Json
    # As the official install, which was faster in the same test.
    if ($file -eq $own) { $config.launch.asyncCompute = $false }
    $launch = $config.launch | ConvertTo-Json -Depth 20 | ConvertFrom-Json
    $config.profiles | Add-Member -Force -NotePropertyName 'Max Graphics' -NotePropertyValue ([pscustomobject]@{
        launch = $launch; settings = [pscustomobject]$settings
    })
    [IO.File]::WriteAllText($file, ($config | ConvertTo-Json -Depth 20), (New-Object Text.UTF8Encoding $false))
    $check = Get-Content -LiteralPath $file -Raw -Encoding UTF8 | ConvertFrom-Json
    "$file : profile has $(@($check.profiles.'Max Graphics'.settings.PSObject.Properties).Count) settings, active = $($check.activeProfile)"
}
