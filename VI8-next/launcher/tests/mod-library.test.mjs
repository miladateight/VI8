import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { registerHooks } from 'node:module'
import test from 'node:test'
import { LAUNCHER_LANGUAGES } from '../src/i18n.ts'

registerHooks({
  resolve(specifier, context, next) {
    return next(specifier.startsWith('.') && !specifier.endsWith('.ts') ? specifier + '.ts' : specifier, context)
  },
})
globalThis.document = { documentElement: {} }
const { loose, progressText, renderLibrary, waiting } = await import('../src/mod-library.ts')
const { renderMods } = await import('../src/mods.ts')

const card = more => ({
  id: 'a', name: 'Mod <A>', author: 'Some&one', about: 'A dating app on the phone.', kind: 'mod', url: 'https://github.com/x/a', opens: 'F4', needsVise: true,
  enabled: true, version: '1.0', latest: '1.0', update: false, size: 5, checked: 1, error: '', canInstall: true, before: '',
  items: [{ kind: 'plugin', name: 'a.asi', path: '', enabled: true, conflict: false }], ...more,
})
const list = () => ({
  folders: [{ path: 'mods', default: true }], noMods: false, warnings: [], updates: {},
  mods: [{ name: 'x.dll', path: 'mods/x.dll', folder: 'mods', enabled: true }, { name: 'odd.dll', path: 'mods/odd.dll', folder: 'mods', enabled: false }],
  vise: { enabled: true, canToggle: true, pluginsDir: 'plugins', scriptsDir: 'scripts', watch: true, scripts: [], packs: [{ name: 'roads', enabled: true, conflict: false }],
    plugins: [{ name: 'a.asi', enabled: true }] },
})
const show = (cards, more = {}) => renderLibrary(list(), { auto: false, cards }, { busy: false, nativeOff: false, progress: '', ...more })

test('a card switches the whole mod, and files without one stay reachable', () => {
  const shelf = { auto: false, cards: [card({ items: [{ kind: 'file', name: 'x.dll', path: 'mods/x.dll', enabled: true }, { kind: 'plugin', name: 'a.asi', path: '', enabled: true }] })] }
  assert.deepEqual(loose(list(), shelf).map(entry => entry.change), [{ kind: 'file', path: 'mods/odd.dll' }, { kind: 'pack', name: 'roads' }])
  const html = renderLibrary(list(), shelf, { busy: false, nativeOff: false, progress: '' })
  const changes = [...html.matchAll(/data-mod="([^"]+)"/g)].map(([, value]) => JSON.parse(decodeURIComponent(value)))
  assert.deepEqual(changes[0], { kind: 'native' })
  assert.deepEqual(changes[1], { kind: 'auto' })
  assert.deepEqual(changes[2], { kind: 'card', name: 'a' })
  assert.match(html, /Mod &lt;A&gt;/)
  assert.doesNotMatch(html, /<A>|Some&one/)
  assert.match(html, /2 of 3 mods are on/)
})

test('updates are offered for what VI8 can put in, and only told for the rest', () => {
  const cards = [card({ id: 'new', latest: '2.0', update: true }), card({ id: 'own', latest: '2.0', update: true, canInstall: false }),
    card({ id: 'unknown', version: '', latest: '3.0', update: null }), card({ id: 'fine' }), card({ id: 'broken', error: 'Connection timed out.' })]
  assert.deepEqual(waiting({ auto: false, cards }).map(c => c.id), ['new'])
  const html = show(cards)
  const part = id => html.split(`data-card="${id}"`)[1].split('</article>')[0]
  assert.match(part('new'), /id="mods-update-new"[^>]*data-id="new"[^>]*>Update to 2\.0/)
  assert.match(part('own'), /Update available: 2\.0/)
  assert.doesNotMatch(part('own'), /mods-update/)
  assert.match(part('unknown'), /Latest release: 3\.0/)
  assert.match(part('fine'), /Up to date/)
  assert.match(part('broken'), /Check failed · Connection timed out\./)
  assert.doesNotMatch(html, /mods-update-all/, 'one needs no button for all')
  assert.match(show([card({ id: 'new', update: true, latest: '2' }), card({ id: 'more', update: true, latest: '2' })]), /Update all \(2\)/)
})

test('nothing can be pressed while something is going on', () => {
  const html = show([card({ update: true, latest: '2.0', before: '0.9' })], { busy: true, progress: 'Downloading' })
  assert.match(html, /role="status" id="mods-progress">Downloading/)
  for (const action of ['update', 'back', 'library-check', 'add']) assert.match(html, new RegExp(`data-action="mods-${action}"[^>]*disabled`), action)
  for (const input of html.match(/<input[^>]*>/g)) assert.match(input, / disabled/)
})

test('a download leaves everything else free, only its own mod waits', () => {
  const cards = [card({ id: 'a', update: true, latest: '2' }), card({ id: 'b', update: true, latest: '2' }), card({ id: 'c', update: true, latest: '2' })]
  const html = show(cards, { progress: 'Downloading A: 5%', queue: new Set(['a']) })
  assert.match(html, /id="mods-update-a"[^>]*disabled/)
  assert.doesNotMatch(html, /id="mods-update-b"[^>]*disabled/)
  assert.match(html, /Update all \(2\)/)
  assert.doesNotMatch(html.match(/<input[^>]*>/)[0], /disabled/)
})

test('a mod that needs VISE says so when that is off', () => {
  const off = { ...list(), vise: { ...list().vise, enabled: false } }
  const html = renderLibrary(off, { auto: false, cards: [card()] }, { busy: false, nativeOff: false, progress: '' })
  assert.match(html, /Needs VISE, which is off\./)
  assert.doesNotMatch(show([card()]), /Needs VISE/)
})

test('the old list folds under the cards and is whole without them', () => {
  assert.match(renderMods(list(), '', false, false, { library: '<b>cards</b>' }), /<b>cards<\/b>[\s\S]*<details class="mod-files"[\s\S]*x\.dll[\s\S]*<\/details>\s*<\/div>$/)
  assert.doesNotMatch(renderMods(list(), '', false, false), /mod-files/)
  assert.equal(progressText({ id: 'a', name: 'A', stage: 'download', bytes: 1, total: 4 }), 'Downloading A: 25%')
})

test('what the known mods are is told in every language', async () => {
  const source = readFileSync(new URL('../src-tauri/src/mods/library.rs', import.meta.url), 'utf8')
  const texts = [...source.matchAll(/about: "([^"]+)"/g)].map(([, text]) => text)
  assert.ok(texts.length > 8)
  for (const [code] of LAUNCHER_LANGUAGES.filter(([code]) => !['en', 'auto'].includes(code))) {
    const catalog = (await import(`../src/locales/${code}.ts`)).default
    for (const text of texts) assert.ok(catalog[text]?.trim(), `${code}: ${text}`)
  }
})

test('the Full Mod names every maker, installs what is missing and goes once all of it is in', async () => {
  const { missing } = await import('../src/mod-library.ts')
  const full = [
    { id: 'vise', name: 'VISE', author: 'letilav0', about: '', installed: true },
    { id: 'b', name: 'B & <C>', author: 'Draco', about: 'A dating app on the phone.', installed: false },
  ]
  const draw = (full, more = {}) => renderLibrary(list(), { auto: false, cards: [card()], full }, { busy: false, nativeOff: false, progress: '', ...more })
  const html = draw(full)
  assert.deepEqual(missing({ auto: false, cards: [], full }).map(part => part.id), ['b'])
  assert.match(html, /VI8 Full Mod/)
  assert.match(html, /by letilav0 · Installed/)
  assert.match(html, /B &amp; &lt;C&gt;[\s\S]*by Draco/)
  assert.match(html, /data-action="mods-full" >[\s\S]*?Install all \(1\)/)
  assert.match(draw(full, { queue: new Set(['b']) }), /data-action="mods-full" disabled/)
  assert.doesNotMatch(draw(full.map(part => ({ ...part, installed: true }))), /mods-full/)
})
