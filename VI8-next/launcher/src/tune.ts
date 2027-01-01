// VI8: fits the settings to the PC the launcher runs on. The card and its memory give the first choice; three rounds of the
// benchmark then show whether the card or the processor holds the game back, and so how sharp the picture can be
// and which frame rate the PC can hold.
import type { BenchmarkRun, BenchmarkVariant } from './api/benchmark'
import { evaluateConfigFit } from './budget'
import { allowsNative } from './controls'
import type { GraphicsPreset } from './graphics-presets'
import { vendor } from './runtimePlan'
import type { Config, Hardware, PcFacts, Values } from './types'

/** The heaviest place, and the one where the processor counts most. */
export const FIT_TRACK = 'vice-city-downtown-1'
// The share of the output's pixels that each mode draws, sharpest first.
const MODES: [string, number][] = [['native', 1], ['quality', 4 / 9], ['balanced', 0.336], ['performance', 0.25]]
// A sharper picture may cost this much of the speed.
const FREE = 0.9

const NEEDED: Record<string, string> = {
  d3d12: 'DirectX 12', sm66: 'Shader Model 6.6', barriers: 'Enhanced Barriers', wave32: 'Wave32', binding: 'Resource Binding Tier 3',
}
const WANTED: Record<string, string> = { mesh: 'Mesh Shaders', rt: 'Ray Tracing' }

/** What the card lacks: without `needed` the game does not run, without `wanted` parts of the picture are missing. */
export function cardLacks(facts: PcFacts | undefined): { needed: string[]; wanted: string[] } {
  const names = (list: Record<string, string>) => (facts?.missing ?? []).flatMap(id => list[id] ?? [])
  // (The core for old Radeons does without all of it.)
  return { needed: facts?.oldRadeon ? [] : names(NEEDED), wanted: names(WANTED) }
}

/** The name of the profile that holds the fitted settings: the PC's own. */
export function fitProfile(cpu: string, card: string): string {
  return [cpu, card].filter(Boolean).join(' + ').slice(0, 40).trim() || 'VI8'
}

/**
 * A Radeon before the RX 6000 (RX 580 and the like). Players get 8 to 18 real frames there, mostly held back by the processor
 * and the emulation: so little is drawn, in 720p, and FSR puts a frame between two.
 */
export const OLD_RADEON: GraphicsPreset = {
  launch: { console: 'series-s', resolution: '1280x720' },
  settings: {
    upscaler: 'fsr', upscaler_mode: 'quality', texture_detail: '2 levels down', frame_generator: 'fsr', frame_generation: '2x',
    frame_rate: '30', frame_pacing: 'on', draw_scale: '50%', crowd_density: '50%', traffic_density: '50%', motion_blur: 'off', depth_of_field: 'off',
    directional_shadow_quality: 'low', local_shadow_quality: 'low', shadow_alpha_shadow_quality: 'low', reflection_quality: 'low',
    volumetrics_quality: 'low', tessellation: 'low', particle_quality: 'low',
  },
}

/** The settings the rounds start from: no generated frames, even pacing, and textures no larger than the card's memory holds. */
export function firstFit(hardware: Hardware | undefined, config: Config): GraphicsPreset {
  const nvidia = vendor(hardware) === 'nvidia'
  const upscaler = nvidia ? 'dlss' : 'fsr'
  const { console: profile, resolution, ultrawide } = config.launch
  const settings: Values = {
    upscaler,
    upscaler_mode: allowsNative(profile, resolution, upscaler, nvidia, hardware, ultrawide) ? 'native' : 'quality',
    texture_detail: 'full',
    frame_generation: 'default',
    // (As high as a round has to tell apart. Without any cap the system's own load counters get no turn, and the round breaks off.)
    frame_rate: '60',
    frame_pacing: 'on',
    draw_scale: '100%',
  }
  const over = () => evaluateConfigFit(hardware, config, settings, undefined).verdict === 'over'
  for (const detail of ['1 level down', '2 levels down']) if (over()) settings.texture_detail = detail
  if (over()) settings.upscaler_mode = 'quality'
  return { launch: {}, settings }
}

/**
 * The rounds after the first. That one also makes what a new PC has not made yet, so it does not count: the second asks
 * the card for the least and the third for the most.
 */
export function fitVariants(first: GraphicsPreset): BenchmarkVariant[] {
  return ['performance', first.settings.upscaler_mode].map(upscalerMode => ({
    resolution: 'current', profile: 'current', upscaler: 'current', textureDetail: 'current', upscalerMode,
  }))
}

/** What the title draws by its own measure is left alone, but on a card that cannot follow or has much to spare. */
const LIGHT: Values = {
  directional_shadow_quality: 'low', local_shadow_quality: 'low', shadow_alpha_shadow_quality: 'low', reflection_quality: 'low',
  volumetrics_quality: 'low', tessellation: 'low', particle_quality: 'low',
}
const RICH: Values = {
  directional_shadow_quality: 'high', local_shadow_quality: 'high', reflection_quality: 'high', lighting_quality: 'high',
  tessellation: 'high', particle_quality: 'high',
}
const RICH_VRAM = 10 * 2 ** 30

/** The sharpest mode that is about as fast as the fastest, and a cap the PC can reach; none unless both rounds were flown. */
export function finalFit(first: GraphicsPreset, runs: BenchmarkRun[], vram = 0): { edit: GraphicsPreset; fps: number } | undefined {
  const ms = (variant: number) => {
    const flown = runs.filter(run => run.variant === variant && !run.warmup)
    const fps = flown.find(run => run.status === 'complete')?.summary?.fps_mean ?? flown.find(run => run.partialFps)?.partialFps
    return fps ? 1000 / fps : 0
  }
  const [light, sharp] = [ms(1), ms(2)]
  if (!light || !sharp) return undefined
  const modes = MODES.slice(MODES.findIndex(([mode]) => mode === first.settings.upscaler_mode))
  const most = modes[0][1]
  // Between the two rounds the card's time follows the pixels.
  const time = (pixels: number) => light + Math.max(0, sharp - light) * (pixels - 0.25) / (most - 0.25)
  const enough = Math.max(light, 1000 / 60) / FREE
  const [mode, pixels] = modes.find(([, pixels]) => time(pixels) <= enough) ?? modes[modes.length - 1]
  const fps = 1000 / time(pixels)
  // Elsewhere the game runs up to half as fast again as in this place.
  const cap = ['30', '40', '60'].find(value => Number(value) >= fps * 1.5) ?? '60'
  // With the least work for the card what is left is the processor's: how far it draws, and on a very slow one the crowds too.
  const reach = 1000 / light
  const settings: Values = {
    ...first.settings, upscaler_mode: mode, frame_rate: cap,
    draw_scale: reach >= 50 ? '100%' : reach >= 40 ? '90%' : reach >= 30 ? '80%' : '70%',
  }
  if (reach < 18) settings.crowd_density = settings.traffic_density = '75%'
  // The round with the most pixels is as fast as the one with the least: the card waits. Or it is slow even with the least.
  if (sharp <= light * 1.05 && first.settings.upscaler_mode === 'native' && vram >= RICH_VRAM) Object.assign(settings, RICH)
  else if (mode === 'performance' && sharp > light * 1.3) Object.assign(settings, LIGHT)
  return { edit: { launch: {}, settings }, fps }
}
