// VI8: the mods as cards. What belongs together has one switch, its maker's name and address, its version and its updates.
import { icons } from './controls'
import { t } from './i18n'
import type { ModChange, ModList } from './mods'
import { esc, renderSwitch } from './ui'

type Item = { kind: 'file' | 'plugin' | 'script' | 'pack'; name: string; path: string; enabled: boolean; conflict: boolean }
export type Card = {
  id: string; name: string; author: string; about: string; kind: 'base' | 'mod' | 'world'; url: string; opens: string
  needsVise: boolean; enabled: boolean; version: string; latest: string; update: boolean | null; size: number; checked: number
  error: string; canInstall: boolean; before: string; items: Item[]
}
/** One mod of the VI8 Full Mod. */
export type Part = { id: string; name: string; author: string; about: string; installed: boolean }
export type Shelf = { auto: boolean; cards: Card[]; full?: Part[]; fullWanted?: boolean }
export type Progress = { id: string; name: string; stage: string; bytes: number; total: number }

/** Mods with a newer version that VI8 can put in. */
export const waiting = (shelf: Shelf | undefined) => shelf?.cards.filter(card => card.update && card.canInstall) ?? []

/** What is not in yet of the VI8 Full Mod, in the order it goes in: what the others need comes first. */
export const missing = (shelf: Shelf | undefined) => shelf?.full?.filter(part => !part.installed) ?? []

const change = (value: ModChange) => encodeURIComponent(JSON.stringify(value))
const itemChange = ({ kind, name, path }: Item): ModChange => kind === 'file' ? { kind, path } : { kind, name }

/** The hue of a mod's mark comes from its name, so that it is the same every time. */
const hue = (id: string) => [...id].reduce((sum, letter) => (sum * 31 + letter.charCodeAt(0)) % 360, 7)
const mark = (name: string) => (name.match(/[A-Z0-9]/g)?.slice(0, 2).join('') || name.slice(0, 2)).toUpperCase()

export function sizeOf(bytes: number): string {
  return bytes >= 1e9 ? t('{0} GB', (bytes / 1e9).toFixed(1)) : t('{0} MB', Math.max(1, Math.round(bytes / 1e6)))
}

export function progressText({ name, stage, bytes, total }: Progress): string {
  return stage === 'download'
    ? t('Downloading {0}: {1}', name, `${total ? Math.floor(bytes / total * 100) : 0}%`)
    : t('Installing {0}…', name)
}

function state(card: Card, busy: boolean): string {
  const button = (action: string, label: string, style = '') =>
    `<button type="button" class="btn sm ${style}" id="mods-${action}-${esc(card.id)}" data-action="mods-${action}" data-id="${esc(card.id)}" ${busy ? 'disabled' : ''}>${esc(label)}</button>`
  if (card.update && card.canInstall) return button('update', t('Update to {0}', card.latest), 'primary')
  if (card.update) return `<small>${esc(t('Update available: {0}', card.latest))}</small>`
  if (card.update === null) return `<small>${esc(t('Latest release: {0}', card.latest))}</small>${card.canInstall ? button('update', t('Install'), 'ghost') : ''}`
  if (card.error) return `<small class="mod-failure">${esc(t('Check failed'))} · ${esc(t(card.error))}</small>`
  return card.latest ? `<small class="mod-current">${icons.check}${esc(t('Up to date'))}</small>` : ''
}

function cardHtml(card: Card, busy: boolean, viseOn: boolean, queued: boolean): string {
  const conflict = card.items.some(item => item.conflict)
  const missing = card.needsVise && !viseOn && card.enabled
  const parts = card.items.length > 1 || card.kind === 'base' ? `<details class="mod-parts"><summary>${esc(t('Parts ({0})', card.items.length))}</summary>
    ${card.items.map(item => `<label class="mod-part"><bdi>${esc(item.name)}</bdi>${renderSwitch('mod', change(itemChange(item)), item.name, item.enabled, busy || item.conflict)}</label>`).join('')}</details>` : ''
  return `<article class="mod-card${card.enabled ? '' : ' is-off'}" data-card="${esc(card.id)}">
    <header>
      <span class="mod-mark" style="--hue:${hue(card.id)}" aria-hidden="true">${esc(mark(card.name))}</span>
      <div class="mod-title"><h3><bdi>${esc(card.name)}</bdi></h3><small>${[card.author, card.version && `<bdi>${esc(card.version)}</bdi>`].filter(Boolean).map((part, at) => at === 0 && card.author ? esc(part) : part).join(' · ')}</small></div>
      ${renderSwitch('mod', change({ kind: 'card', name: card.id }), card.name, card.enabled, busy || conflict)}
    </header>
    ${card.about ? `<p>${esc(t(card.about))}</p>` : ''}
    ${conflict ? `<p class="mod-failure">${esc(t('File conflict'))}</p>` : missing ? `<p class="mod-failure">${esc(t('Needs VISE, which is off.'))}</p>` : ''}
    <footer>
      ${card.opens ? `<span class="mod-opens" title="${esc(t('Opens it in the game'))}">${icons.keyboard}<b>${esc(card.opens)}</b></span>` : ''}
      <span class="mod-state">${state(card, busy || queued)}</span>
      ${card.before ? `<button type="button" class="icon-link" data-action="mods-back" data-id="${esc(card.id)}" id="mods-back-${esc(card.id)}" title="${esc(t('Back to {0}', card.before))}" aria-label="${esc(`${card.name}: ${t('Back to {0}', card.before)}`)}" ${busy ? 'disabled' : ''}>${icons.revert}</button>` : ''}
      ${card.url ? `<button type="button" class="icon-link" data-action="mods-page" data-id="${esc(card.id)}" id="mods-page-${esc(card.id)}" title="${esc(card.url)}" aria-label="${esc(`${card.name}: ${card.url}`)}">${icons.website}</button>` : ''}
    </footer>
    ${parts}
  </article>`
}

/** The set that goes in with one press. Gone once all of it is in: every mod has its card then. */
function fullMod(shelf: Shelf, busy: boolean, queue: ReadonlySet<string>): string {
  const left = missing(shelf)
  if (!left.length) return ''
  const waits = left.filter(part => !queue.has(part.id))
  return `<section class="mod-shelf mod-full"><h2>VI8 Full Mod</h2>
    <p>${esc(t('Good mods in one go. VI8 fetches each from its own maker\'s page. About 1.7 GB in all.'))}</p>
    <ul>${(shelf.full ?? []).map(part => `<li${part.installed ? ' class="is-in"' : ''}><b><bdi>${esc(part.name)}</bdi></b> <small>${esc(t('by {0}', part.author))}${part.installed ? ` · ${esc(t('Installed'))}` : ''}</small><span>${esc(t(part.about))}</span></li>`).join('')}</ul>
    <button type="button" class="btn primary" id="mods-full" data-action="mods-full" ${busy || !waits.length ? 'disabled' : ''}>${icons.download}${esc(t('Install all ({0})', left.length))}</button>
  </section>`
}

/** Files that belong to no card. */
export function loose(list: ModList, shelf: Shelf): { label: string; change: ModChange; enabled: boolean; conflict: boolean }[] {
  const taken = new Set(shelf.cards.flatMap(card => card.items.map(item => item.kind === 'file' ? item.path : `${item.kind}:${item.name}`)))
  const vise = list.vise
  return [
    ...list.mods.map(mod => ({ id: mod.path, label: mod.name, change: { kind: 'file', path: mod.path } as ModChange, enabled: mod.enabled, conflict: mod.conflict || mod.shadowed })),
    ...(vise?.plugins ?? []).map(item => ({ id: `plugin:${item.name}`, label: item.name, change: { kind: 'plugin', name: item.name } as ModChange, enabled: item.enabled, conflict: item.conflict })),
    ...(vise?.scripts ?? []).map(item => ({ id: `script:${item.name}`, label: item.name, change: { kind: 'script', name: item.name } as ModChange, enabled: item.enabled, conflict: item.conflict })),
    ...(vise?.packs ?? []).map(item => ({ id: `pack:${item.name}`, label: item.name, change: { kind: 'pack', name: item.name } as ModChange, enabled: item.enabled, conflict: item.conflict })),
  ].filter(entry => !taken.has(entry.id))
}

export function renderLibrary(list: ModList, shelf: Shelf, { busy, nativeOff, progress, queue = new Set() }: { busy: boolean; nativeOff: boolean; progress: string; queue?: ReadonlySet<string> }): string {
  const viseOn = !!list.vise?.enabled
  const off = nativeOff || list.noMods
  const section = (kind: Card['kind'], title: string, note = '') => {
    const cards = shelf.cards.filter(card => card.kind === kind)
    return cards.length ? `<section class="mod-shelf"><h2>${esc(t(title))}</h2>${note ? `<p>${esc(t(note))}</p>` : ''}
      <div class="mod-cards">${cards.map(card => cardHtml(card, busy, viseOn, queue.has(card.id))).join('')}</div></section>` : ''
  }
  const rest = loose(list, shelf)
  const updates = waiting(shelf).filter(card => !queue.has(card.id))
  const mods = shelf.cards.filter(card => card.kind !== 'base')
  const on = mods.filter(card => card.enabled).length + rest.filter(entry => entry.enabled).length
  return `<div class="mod-top">
      <div class="mod-count"><strong>${off ? esc(t('Mods are off')) : esc(t('{0} of {1} mods are on', on, mods.length + rest.length))}</strong>
        ${renderSwitch('mod', change({ kind: 'native' }), 'Native mods', !off, busy || list.noMods)}</div>
      <div class="mod-tools">
        ${updates.length > 1 ? `<button type="button" class="btn primary" id="mods-update-all" data-action="mods-update-all" ${busy ? 'disabled' : ''}>${icons.download}${esc(t('Update all ({0})', updates.length))}</button>` : ''}
        <button type="button" class="btn" id="mods-library-check" data-action="mods-library-check" ${busy ? 'disabled' : ''}>${icons.refresh}${esc(t('Check for updates'))}</button>
        <button type="button" class="btn" id="mods-add" data-action="mods-add" ${busy ? 'disabled' : ''}>${icons.upload}${esc(t('Add a mod (ZIP)'))}</button>
      </div>
    </div>
    ${progress ? `<p class="callout" role="status" id="mods-progress">${esc(progress)}</p>` : ''}
    <label class="mod-auto"><span><b>${esc(t('Keep mods up to date'))}</b><small>${esc(t('New versions come from the makers\' own pages when VI8 starts. The version before stays, to go back to.'))}</small></span>
      ${renderSwitch('mod', change({ kind: 'auto' }), 'Keep mods up to date', shelf.auto, busy)}</label>
    ${fullMod(shelf, busy, queue)}
    ${section('mod', 'Mods')}
    ${section('world', 'World and looks')}
    ${section('base', 'Needed by other mods', 'Switch these off and the mods that need them stop working.')}
    ${rest.length ? `<section class="mod-shelf"><h2>${esc(t('Other files'))}</h2><p>${esc(t('VI8 does not know these. They work all the same.'))}</p>
      <div class="mod-loose">${rest.map(entry => `<label class="mod-part"><bdi>${esc(entry.label)}</bdi>${entry.conflict ? `<small>${esc(t('File conflict'))}</small>` : ''}${renderSwitch('mod', change(entry.change), entry.label, entry.enabled, busy || entry.conflict)}</label>`).join('')}</div></section>` : ''}`
}
