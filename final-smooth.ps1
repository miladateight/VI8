# Adds or replaces the "Final Smooth" profile in the VODKA i5-9500 launcher's config. "Final" stays as it is.
# Final with less CPU work (draw distance, crowd, traffic, shadows, particles) and Ultra Quality DLSS to free VRAM.
# Backs the config up in "At8 Vi\config-backup" first. Never opens the game or data folders.
$ErrorActionPreference = 'Stop'
if (Get-Process | Where-Object { $_.Name -like 'vodka*' }) { throw 'VODKA is open. Close it first.' }
$own = Join-Path $env:LOCALAPPDATA 'VODKA-i5-9500\launcher-config.json'
$backup = Join-Path $PSScriptRoot ('config-backup\' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Force $backup | Out-Null
Copy-Item -LiteralPath $own (Join-Path $backup 'own.json')

$settings = [ordered]@{
    # Same as Final.
    hdr = 'off'; frame_rate = '30'; upscaler = 'dlss'
    upscaler_sharpening = '0.2'; upscaler_sharpener = 'cas'
    frame_generation = '2x'; frame_generator = 'dlss'; reflex = 'boost'; frame_pacing = 'off'
    first_person = 'off'; first_person_key = 'f7'; panel_key = 'f11'; perf_alerts = 'auto'
    motion_blur = 'on'; aim_vignette = 'on'; dark_edges = 'on'; depth_of_field = 'on'; vignette = 'on'; heat_haze = 'on'
    texture_detail = 'full'; texture_sharpness = 'sharp'; anisotropic_filtering = 'on'; full_reflections = 'on'
    lighting_quality = 'high'; reflection_quality = 'medium'; subsurface_scatter_quality = 'high'
    pom_quality = 'high'; tessellation = 'medium'
    # Less CPU work. VODKA has no 70% for crowd and traffic: 65%.
    draw_scale = '70%'; crowd_density = '65%'; traffic_density = '65%'
    directional_shadow_quality = 'medium'; local_shadow_quality = 'low'; shadow_alpha_shadow_quality = 'low'
    particle_quality = 'medium'
    # Less VRAM (Final: native).
    upscaler_mode = 'ultra quality'
}
$config = Get-Content -LiteralPath $own -Raw -Encoding UTF8 | ConvertFrom-Json
if ($config.activeProfile -eq 'Final Smooth') { throw 'Final Smooth is active. Pick another profile first.' }
$launch = $config.launch | ConvertTo-Json -Depth 20 | ConvertFrom-Json
$config.profiles | Add-Member -Force -NotePropertyName 'Final Smooth' -NotePropertyValue ([pscustomobject]@{
    launch = $launch; settings = [pscustomobject]$settings
})
[IO.File]::WriteAllText($own, ($config | ConvertTo-Json -Depth 20), (New-Object Text.UTF8Encoding $false))
$check = Get-Content -LiteralPath $own -Raw -Encoding UTF8 | ConvertFrom-Json
"active: $($check.activeProfile); others: $($check.profiles.PSObject.Properties.Name -join ', ')"
$check.profiles.'Final Smooth'.settings | Format-List upscaler_mode, frame_generator, reflex, draw_scale, crowd_density, traffic_density, *shadow*, particle_quality
