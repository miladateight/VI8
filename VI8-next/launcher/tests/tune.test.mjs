import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import test from 'node:test'

// Resolve the extensionless imports that Vite normally handles.
registerHooks({
  resolve(specifier, context, next) {
    return next(specifier.startsWith('.') && !/\.(ts|json)$/.test(specifier) ? specifier + '.ts' : specifier, context)
  },
})
const { cardLacks, finalFit, firstFit, fitProfile, fitVariants, OLD_RADEON } = await import('../src/tune.ts')
const { shortCpu } = await import('../src/runtimePlan.ts')

const GB = 2 ** 30
const config = { launch: { console: 'series-s', resolution: 'default', ultrawide: false, dlssInt8: 'off', dlssPreset: 'default', rrPreset: 'default' }, paths: {} }
const card = (gpu, vendorId, arch, gb) => ({ gpu, vendorId, arch, vramBytes: gb * GB, displayWidth: 1920, displayHeight: 1080, logicalCores: 6, os: 'Windows 11' })
const rounds = (light, sharp) => [[0, 5], [1, light], [2, sharp]].map(([variant, fps_mean]) => ({ variant, warmup: false, status: 'complete', summary: { fps_mean } }))

test('processors are named as people name them', () => {
  for (const [full, short] of [
    ['Intel(R) Core(TM) i5-9500 CPU @ 3.00GHz', 'i5-9500'],
    ['12th Gen Intel(R) Core(TM) i7-12700K', 'i7-12700K'],
    ['Intel(R) Core(TM) Ultra 7 265K', 'Ultra 7 265K'],
    ['AMD Ryzen 5 5600X 6-Core Processor', 'Ryzen 5 5600X'],
    ['AMD Ryzen 7 7840HS w/ Radeon 780M Graphics', 'Ryzen 7 7840HS'],
    ['AMD Ryzen 5 5600G with Radeon Graphics', 'Ryzen 5 5600G'],
    ['AMD FX(tm)-8350 Eight-Core Processor', 'FX-8350'],
    [null, ''],
  ]) assert.equal(shortCpu(full), short)
})

test('the first fit follows the maker of the card and its memory', () => {
  const rtx = firstFit(card('NVIDIA GeForce RTX 3070', 0x10de, 'ampere', 8), config).settings
  assert.deepEqual([rtx.upscaler, rtx.upscaler_mode, rtx.texture_detail], ['dlss', 'native', 'full'])
  const small = firstFit(card('NVIDIA GeForce RTX 4050 Laptop GPU', 0x10de, 'ada', 6), config).settings
  assert.equal(small.upscaler, 'dlss')
  assert.notEqual(small.texture_detail, 'full')
  const amd = firstFit(card('AMD Radeon RX 6700 XT', 0x1002, 'rdna2', 12), config).settings
  assert.deepEqual([amd.upscaler, amd.upscaler_mode, amd.texture_detail], ['fsr', 'quality', 'full'])
  // Crowds and traffic stay as the player has them.
  for (const settings of [rtx, small, amd]) assert.ok(!Object.keys(settings).some(key => /density/.test(key)))
})

test('the rounds tell a slow processor from a slow card', () => {
  const native = firstFit(card('NVIDIA GeForce RTX 3070', 0x10de, 'ampere', 8), config)
  assert.deepEqual(fitVariants(native).map(v => v.upscalerMode), ['performance', 'native'])
  const fit = (light, sharp, first = native) => finalFit(first, rounds(light, sharp)).edit.settings
  // The processor: less work for the card does not help.
  assert.deepEqual([fit(23, 22.5).upscaler_mode, fit(23, 22.5).frame_rate], ['native', '40'])
  assert.equal(fit(22, 23).upscaler_mode, 'native', 'noise')
  // How far it draws follows the processor alone; crowds go only on a very slow one.
  assert.deepEqual([[22, 20], [35, 20], [45, 45], [80, 20]].map(([light, sharp]) => fit(light, sharp).draw_scale), ['70%', '80%', '90%', '100%'])
  assert.equal(fit(22, 20).crowd_density, undefined)
  assert.equal(fit(15, 15).crowd_density, '75%')
  // The card, more and more of it.
  assert.equal(fit(40, 30).upscaler_mode, 'quality')
  assert.equal(fit(50, 20).upscaler_mode, 'performance')
  // How much is drawn follows the card: less on one that cannot follow, more on one that waits and has the memory.
  const drawn = (light, sharp, gb) => finalFit(native, rounds(light, sharp), gb * GB).edit.settings.directional_shadow_quality
  assert.deepEqual([drawn(50, 20, 8), drawn(23, 23, 12), drawn(23, 23, 8), drawn(40, 30, 12)], ['low', 'high', undefined, undefined])
  // Enough is enough.
  assert.deepEqual([fit(110, 62).upscaler_mode, fit(110, 62).frame_rate], ['native', '60'])
  assert.equal(fit(15, 15).frame_rate, '30')
  // A card that starts at quality never gets sharper.
  const quality = firstFit(card('AMD Radeon RX 6700 XT', 0x1002, 'rdna2', 12), config)
  assert.equal(fit(30, 30, quality).upscaler_mode, 'quality')
})

test('the profile is named after the PC, in the 40 characters that a name may have', () => {
  assert.equal(fitProfile('i5-9500', 'RTX 3070'), 'i5-9500 + RTX 3070')
  assert.ok(fitProfile('Ryzen Threadripper PRO 7995WX', 'RTX PRO 6000 Blackwell Workstation Edition').length <= 40)
  assert.equal(fitProfile('', ''), 'VI8')
})

test('nothing is decided without both rounds', () => {
  const first = firstFit(card('NVIDIA GeForce RTX 3070', 0x10de, 'ampere', 8), config)
  assert.equal(finalFit(first, rounds(30, 30).slice(0, 2)), undefined)
  // A broken round still tells what it flew; one flown again counts in its place.
  const broken = rounds(30, 30).map(run => run.variant ? { ...run, status: 'failed', summary: null, partialFps: 30 } : run)
  assert.equal(Math.round(finalFit(first, broken).fps), 30)
  assert.equal(Math.round(finalFit(first, [...broken, ...rounds(20, 20)]).fps), 20)
  assert.equal(finalFit(first, rounds(30, 30).map(run => ({ ...run, status: 'cancelled' }))), undefined)
})

test('what a card lacks is split by what the game cannot run without', () => {
  assert.deepEqual(cardLacks({ missing: ['wave32', 'mesh', 'rt'] }), { needed: ['Wave32'], wanted: ['Mesh Shaders', 'Ray Tracing'] })
  for (const facts of [undefined, { missing: null }, { missing: [] }]) assert.deepEqual(cardLacks(facts), { needed: [], wanted: [] })
})

test('an old Radeon has a core of its own here, and settings every choice of which exists', async () => {
  const rx580 = { cpu: 'Intel(R) Core(TM) i7-7700K CPU @ 4.20GHz', threads: 8, ramGb: 12, missing: ['barriers', 'wave32', 'mesh', 'rt'] }
  assert.deepEqual(cardLacks(rx580).needed, ['Enhanced Barriers', 'Wave32'], 'without that core it cannot run the game')
  assert.deepEqual(cardLacks({ ...rx580, oldRadeon: true }), { needed: [], wanted: ['Mesh Shaders', 'Ray Tracing'] })
  const { readFileSync } = await import('node:fs')
  const source = readFileSync(new URL('../../crates/vi8-game/src/settings.rs', import.meta.url), 'utf8')
  for (const [key, value] of Object.entries(OLD_RADEON.settings)) {
    assert.ok(source.includes(`key: "${key}"`) || source.includes(`("${key}"`), key)
    assert.ok(source.includes(`"${value}"`), `${key} = ${value}`)
  }
})
