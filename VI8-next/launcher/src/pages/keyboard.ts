// VI8: the built-in PC keys and mouse. A picture of the keyboard says what each key does; the list below it changes them.
// The keyboard module (`keyboard\vi8-keyboard.dll`) reads its files again while the game runs, so a change is there at once.
import { invoke } from '@tauri-apps/api/core'
import { icons } from '../controls'
import { flashSaved, setNotice } from '../feedback'
import { t } from '../i18n'
import {
  changeRow, keyGroups, keyId, keysIn, moduleKey, needsKey, resetRow, rowChanged, rowKeys, rowsOf,
  type KeyGroup, type KeyRow, type Lines,
} from '../pc-keys'
import { keyRows } from '../pc-keys-rows'
import { el, tx } from '../render'
import { state } from '../state'
import { esc, navigationIndex } from '../ui'
import { type Page, views } from '../views'
import { domKeyToToken, mouseButtonToToken } from './keybinds'
import './keyboard.css'

type Keyboard = {
  installed: boolean; enabled: boolean; menuKey: string; phoneTranslated: boolean; path: string
  keys: Lines; defaults: Lines; mouse: Lines; mouseDefaults: Lines
}
type Capture = { row: string; old: string | null }

let board: Keyboard | undefined
let failure = ''
let group: KeyGroup = 'foot'
let picked = ''
let capture: Capture | null = null
let search = ''
let request = 0
const wide = () => localStorage.getItem('vi8-wide-keyboard') === '1'

const MENU_ROW = 'menu-key'

async function refreshKeyboard(): Promise<void> {
  const serial = ++request
  try {
    const next = await invoke<Keyboard>('load_keyboard', { config: state.config })
    if (serial !== request) return
    board = next
    failure = ''
  } catch (error) {
    if (serial !== request) return
    board = undefined
    failure = String(error)
  }
  draw()
}

async function save(file: 'keys' | 'options' | 'mouse', changes: Lines, label = t('Saved')): Promise<void> {
  if (!Object.keys(changes).length) return draw()
  ++request
  try {
    board = await invoke<Keyboard>('save_keyboard', { config: state.config, file, changes })
    flashSaved(label)
  } catch (error) {
    setNotice(error, true)
  }
  draw()
}

function draw(): void {
  const on = !!board?.installed && board.enabled
  const changed = on !== state.pcKeys
  state.pcKeys = on
  if (state.tab === 'Keyboard') views.renderPane()
  else if (changed && state.tab === 'Settings' && state.settingsTab === 'controls') views.drawSettingsTabContent()
}

const names: Record<string, string> = {
  MOUSE1: 'LMB', MOUSE2: 'RMB', MOUSE3: 'MMB', MOUSE4: 'MB4', MOUSE5: 'MB5', WHEELUP: 'Wheel ↑', WHEELDOWN: 'Wheel ↓',
}
const plain: Record<string, string> = {
  CAPSLOCK: 'Caps', BACKSPACE: 'Bksp', LEFT: '←', UP: '↑', RIGHT: '→', DOWN: '↓', SPACE: 'Space', TAB: 'Tab', ENTER: 'Enter',
  SHIFT: 'Shift', CTRL: 'Ctrl', ALT: 'Alt', ESC: 'Esc', '0XC0': '`', '0XBD': '-', '0XBB': '=', '0XDB': '[', '0XDD': ']', '0XDC': '\\',
  '0XBA': ';', '0XDE': "'", '0XBC': ',', '0XBE': '.', '0XBF': '/', '0X21': 'PgUp', '0X22': 'PgDn', '0X23': 'End', '0X24': 'Home',
  '0X2D': 'Ins', '0X2E': 'Del',
}

function keyName(token: string): string {
  const id = keyId(token)
  const chord = /^(SHIFT|CTRL|ALT|MOUSE\d)\+(.+)$/.exec(id)
  if (chord) return `${keyName(chord[1])} + ${keyName(chord[2])}`
  if (names[id]) return t(names[id])
  if (plain[id]) return plain[id]
  const hex = /^0X([0-9A-F]{2})$/.exec(id)
  if (hex) {
    const code = Number.parseInt(hex[1], 16)
    if (code >= 0x70 && code <= 0x87) return `F${code - 0x6f}`
  }
  return /^NUMPAD\d$/.test(id) ? `Num ${id.slice(6)}` : token
}

/** What a key says when it does several things. */
const mainRows = new Set(['jump', 'aim', 'fire', 'phone', 'interact', 'reload', 'attack', 'block', 'grab', 'cover', 'crouch', 'sprint', 'blinker-left', 'blinker-right', 'handbrake', 'horn', 'accelerate', 'brake', 'left', 'right', 'mouse-steer', 'menu-select', 'menu-back', 'camera-view', 'minimap', 'enter-vehicle'])

/** On a key there is room for the thing alone, not for how it is pressed. */
const brief = (label: string) => t(label).replace(/\s*[(（].*$/, '')

const wheel: Record<string, string> = { WHEELUP: '▲', WHEELDOWN: '▼' }
/** Long words get smaller letters, so that none is broken. */
function small(label: string): string {
  const longest = Math.max(...label.split(/[\s/]+/).map(word => [...word].reduce((sum, letter) => sum + (/[\u1100-\uffdc]/.test(letter) ? 1.8 : 1), 0)))
  return `<small${longest >= 10 ? ' class="tiny"' : longest >= 8 ? ' class="tight"' : ''}>${esc(label)}</small>`
}

type Cap = [id: string, units?: number]
const F_ROW: Cap[] = [['ESC'], ['', 0.5], ...Array.from({ length: 12 }, (_, n): Cap => ['0X' + (0x70 + n).toString(16).toUpperCase()])]
const ROWS: Cap[][] = [
  [['0XC0'], ...[...'1234567890'].map((n): Cap => [n]), ['0XBD'], ['0XBB'], ['BACKSPACE', 2]],
  [['TAB', 1.5], ...[...'QWERTYUIOP'].map((n): Cap => [n]), ['0XDB'], ['0XDD'], ['0XDC', 1.5]],
  [['CAPSLOCK', 1.8], ...[...'ASDFGHJKL'].map((n): Cap => [n]), ['0XBA'], ['0XDE'], ['ENTER', 2.2]],
  [['SHIFT', 2.3], ...[...'ZXCVBNM'].map((n): Cap => [n]), ['0XBC'], ['0XBE'], ['0XBF'], ['SHIFT', 1.7], ['UP']],
  [['CTRL', 1.4], ['', 1.1], ['ALT', 1.3], ['SPACE', 5.8], ['ALT', 1.2], ['CTRL', 1.2], ['LEFT'], ['DOWN'], ['RIGHT']],
]
const NUMPAD: Cap[][] = [['7', '8', '9'], ['4', '5', '6'], ['1', '2', '3'], ['0']].map(row => row.map((n): Cap => ['NUMPAD' + n, n === '0' ? 3 : 1]))

function cap([id, units = 1]: Cap, map: Map<string, KeyRow[]>, chords: Map<string, KeyRow[]>): string {
  const style = `style="--w:${units}"`
  if (!id) return `<span class="cap-gap" ${style}></span>`
  const rows = map.get(id) ?? []
  const more = [...chords].filter(([key]) => key.endsWith('+' + id))
  const all = [...rows, ...more.flatMap(([, list]) => list)]
  const title = [...rows.map(row => t(row.label)), ...more.map(([key, list]) => `${keyName(key)}: ${list.map(row => t(row.label)).join(', ')}`)].join('\n')
  const first = rows.find(row => mainRows.has(row.id)) ?? rows[0] ?? all[0]
  return `<button type="button" class="cap${first ? ' used' : ''}${more.length && !rows.length ? ' with' : ''}" ${style} data-key="${esc(id)}" data-group="${first?.group ?? ''}"
    aria-pressed="${picked === id}" title="${esc(title)}" aria-label="${esc(keyName(id) + (title ? ': ' + title.replaceAll('\n', ', ') : ''))}">
    <b>${esc(wheel[id] ?? keyName(id))}</b>${first ? small(brief(first.label)) : ''}${all.length > 1 ? `<i>+${all.length - 1}</i>` : ''}</button>`
}

function picture(shown: Keyboard): string {
  const all = keysIn(group, shown.keys)
  const map = new Map([...all].filter(([key]) => !key.includes('+')))
  const chords = new Map([...all].filter(([key]) => key.includes('+')))
  const row = (caps: Cap[]) => `<div class="cap-row">${caps.map(one => cap(one, map, chords)).join('')}</div>`
  const mouse = (id: string, name: string) => cap([id], map, chords).replace('class="cap', `class="cap m-${name}`)
  return `<div class="board${wide() ? ' wide' : ''}" dir="ltr">
    <div class="board-keys">${wide() ? row(F_ROW) : ''}${ROWS.map(row).join('')}</div>
    ${wide() ? `<div class="board-pad">${NUMPAD.map(row).join('')}</div>` : ''}
    <div class="board-mouse" aria-label="${tx('Mouse')}">
      ${mouse('MOUSE1', 'left')}${mouse('WHEELUP', 'up')}${mouse('MOUSE3', 'mid')}${mouse('WHEELDOWN', 'down')}${mouse('MOUSE2', 'right')}
      ${mouse('MOUSE5', 'side')}${mouse('MOUSE4', 'side')}
    </div>
  </div>`
}

function pill(row: string, key: string, last: boolean): string {
  if (capture?.row === row && capture.old === key) return listening()
  return `<span class="kb-pill"><button type="button" class="kb-pill-key" data-capture="${esc(row)}" data-old="${esc(key)}"
      title="${tx('Click to change')}">${esc(keyName(key))}</button>${last ? '' : `<button type="button" class="kb-pill-remove" data-remove="${esc(row)}" data-old="${esc(key)}"
      aria-label="${tx('Remove {0}', keyName(key))}">${icons.close}</button>`}</span>`
}

const listening = () => `<span class="kb-capture-box"><span class="kb-capture-prompt" role="status">${tx('Press key / mouse…')}</span>
  <button type="button" class="btn sm ghost" data-cancel="1">${tx('Cancel')}</button></span>`

function rowHtml(row: KeyRow, shown: Keyboard): string {
  const keys = rowKeys(row, shown.keys)
  const keep = needsKey(row) && keys.length < 2
  const adding = capture?.row === row.id && capture.old === null
  return `<div class="key-line${keys.some(key => keyId(key) === picked) ? ' is-picked' : ''}" data-row="${esc(row.id)}">
    <span class="key-name">${tx(row.label)}</span>
    <div class="kb-pills" role="group" aria-label="${tx(row.label)}">
      ${keys.map(key => pill(row.id, key, keep)).join('')}
      ${adding ? listening() : `<button type="button" class="kb-add-btn" data-capture="${esc(row.id)}" aria-label="${tx('Add a key to {0}', t(row.label))}">${keys.length ? '+' : t('+ Bind')}</button>`}
      ${rowChanged(row, shown.keys, shown.defaults) ? `<button type="button" class="key-reset" data-reset="${esc(row.id)}" title="${tx('Default')}" aria-label="${tx('Put {0} back', t(row.label))}">${icons.revert}</button>` : ''}
    </div>
  </div>`
}

function rows(shown: Keyboard): string {
  const words = search.trim().toLowerCase().split(/\s+/).filter(Boolean)
  const list = words.length
    ? keyRows.filter(row => {
        const text = [row.label, t(row.label), ...rowKeys(row, shown.keys).map(keyName)].join(' ').toLowerCase()
        return words.every(word => text.includes(word))
      })
    : rowsOf(group)
  return list.length ? list.map(row => rowHtml(row, shown)).join('') : `<p class="empty-state">${tx('Nothing found.')}</p>`
}

function pickedLine(shown: Keyboard): string {
  if (!picked) return `<p class="key-hint">${tx('Click a key to see everything it does.')}</p>`
  const all = keyGroups.map(({ id, label }) => ({ label, rows: keysIn(id, shown.keys) }))
  const said = new Set<string>()
  const parts = all.flatMap(({ label, rows }) => [...rows].filter(([key]) => key === picked || key.endsWith('+' + picked)).flatMap(([key, list]) => list.map(row => {
    const id = key + row.id
    if (said.has(id)) return ''
    said.add(id)
    return `<li><span>${tx(keyGroups.find(g => g.id === row.group)?.label ?? label)}</span> ${key === picked ? '' : `<b>${esc(keyName(key))}</b> `}${tx(row.label)}</li>`
  }))).filter(Boolean)
  return `<div class="key-detail"><strong>${esc(keyName(picked))}</strong><ul>${parts.join('') || `<li>${tx('Nothing is on this key.')}</li>`}</ul></div>`
}

const switchRow = (key: string, label: string, on: boolean, note = '', file = 'mouse') => `<label class="key-line"><span class="key-name">${tx(label)}${note ? `<small>${tx(note)}</small>` : ''}</span>
  <span class="switch"><input type="checkbox" role="switch" data-${file}="${key}" aria-label="${tx(label)}"${on ? ' checked' : ''}><span class="switch-track" aria-hidden="true"></span></span></label>`

function mouseHtml({ mouse, menuKey, phoneTranslated }: Keyboard): string {
  const aim = Math.min(0.01, Math.max(0.0001, Number(mouse.AimSensitivity) || 0.0015))
  // The slider moves by equal steps for the hand: twice as fast is the same way everywhere.
  const at = Math.round(Math.log(aim / 0.0001) / Math.log(100) * 100)
  const steers = (key: string) => mouse[key]?.toLowerCase() === 'vehicle'
  return `<section class="key-card"><h2>${tx('Mouse')}</h2>
      <div class="key-line"><label class="key-name" for="key-aim">${tx('Aim sensitivity')}</label>
        <span class="key-slider"><input type="range" class="slider-input" id="key-aim" min="0" max="100" step="1" value="${at}" style="--fill:${at}%"><output for="key-aim">${at}</output></span></div>
      ${switchRow('InvertY', 'Invert Y axis', mouse.InvertY === '1')}
      ${switchRow('AimToggle', 'Click once to aim, again to stop', mouse.AimToggle === '1')}
      ${switchRow('MousePlane', 'The mouse flies planes', steers('MousePlane'))}
      ${switchRow('MouseHelicopter', 'The mouse flies helicopters', steers('MouseHelicopter'))}
      ${switchRow('MouseCar', 'The mouse steers cars', steers('MouseCar'), 'Off: only while the left button is held.')}
    </section>
    <section class="key-card"><h2>${tx('In the game')}</h2>
      <div class="key-line"><span class="key-name">${tx('Menu with more options')}<small>${tx('Speed limiter, walking pace, mouse in vehicles. Needs a restart of the game.')}</small></span>
        <div class="kb-pills">${capture?.row === MENU_ROW ? listening() : `${menuKey.toLowerCase() === 'none' ? '' : `<span class="kb-pill"><button type="button" class="kb-pill-key" data-capture="${MENU_ROW}" data-old="${esc(menuKey)}">${esc(keyName(menuKey))}</button><button type="button" class="kb-pill-remove" data-remove="${MENU_ROW}" data-old="${esc(menuKey)}" aria-label="${tx('Remove {0}', keyName(menuKey))}">${icons.close}</button></span>`}
          ${menuKey.toLowerCase() === 'none' ? `<button type="button" class="kb-add-btn" data-capture="${MENU_ROW}">${t('+ Bind')}</button>` : ''}`}</div></div>
      ${switchRow('PhoneTranslated', 'Translate the phone too', phoneTranslated, 'For mods that translate the game. Off: the phone keeps the game\'s own language. Needs a restart of the game.', 'option')}
      <div class="key-line"><span class="key-name">${tx('Put all keys back')}<small>${tx('Your keys from before are kept in a file beside them.')}</small></span>
        <button type="button" class="btn sm" data-reset-all="1">${icons.revert}<span>${tx('Reset')}</span></button></div>
    </section>`
}

function render(): string {
  if (!board) return `<div class="empty-state">${failure ? esc(t(failure)) : tx('Loading…')}</div>`
  if (!board.installed) return `<div class="keys-page"><p class="callout">${tx('The PC keys are not beside this core. Install VI8 again to get them.')}</p>
    <button type="button" class="btn" data-jump-settings="keybinds">${tx('Classic keys')}</button></div>`
  const mode = (on: boolean, label: string, note: string) => `<button type="button" class="key-mode" role="radio" aria-checked="${board!.enabled === on}" data-mode="${on ? 1 : 0}" tabindex="${board!.enabled === on ? 0 : -1}">
    <b>${tx(label)}</b><small>${tx(note)}</small></button>`
  return `<div class="keys-page" id="keys-page">
    <div class="key-modes" role="radiogroup" aria-label="${tx('Keyboard')}">
      ${mode(true, 'PC keys', 'Every action has a key of its own, as in GTA V and RDR2.')}
      ${mode(false, 'Classic keys', 'The keyboard presses the buttons of a controller.')}
    </div>
    ${board.enabled ? `
    <div class="key-bar">
      <div class="segmented" role="radiogroup" aria-label="${tx('Situation')}">${keyGroups.map(({ id, label }) =>
        `<button type="button" class="seg-btn" role="radio" data-keys-group="${id}" aria-checked="${group === id && !search}" tabindex="${group === id ? 0 : -1}">${tx(label)}</button>`).join('')}</div>
      <label class="key-search">${icons.search}<input type="search" id="key-search" value="${esc(search)}" placeholder="${tx('Find an action or a key')}" aria-label="${tx('Find an action or a key')}"></label>
    </div>
    ${picture(board)}
    <div class="key-under">${pickedLine(board)}
      <button type="button" class="link-btn" data-wide="1">${wide() ? tx('Small keyboard') : tx('With F keys and number pad')}</button></div>
    <div class="key-list">${rows(board)}</div>
    <div class="key-cards">${mouseHtml(board)}</div>`
    : `<div class="key-classic"><p>${tx('The keys of the classic keyboard are in the settings.')}</p>
      <button type="button" class="btn" data-jump-settings="keybinds">${icons.settings}<span>${tx('Key bindings')}</span></button></div>`}
  </div>`
}

function commit(token: string): void {
  if (!capture || !board) return
  const { row: id, old } = capture
  stopCapture()
  const key = moduleKey(token)
  if (id === MENU_ROW) {
    if (/^(mouse|wheel)/i.test(key) || key.includes('+')) { setNotice(t('Choose a key of the keyboard.'), true); draw(); return }
    void save('options', { MenuKey: key.replace(/^0x(7[0-9a-f]|8[0-7])$/i, (_, hex) => 'F' + (Number.parseInt(hex, 16) - 0x6f)) })
    return
  }
  const row = keyRows.find(row => row.id === id)
  if (!row) return
  picked = keyId(key).replace(/^.*\+(?=.)/, '')
  void save('keys', changeRow(row, board.keys, old, key), t('Keybind saved'))
}

let heldModifier = ''
const modifier = (event: KeyboardEvent) => ({ Shift: 'Shift', Control: 'Ctrl', Alt: 'Alt' })[event.key]

/** Listens before anything else of the page: a key pressed now is an answer, not a command. */
function onKey(event: KeyboardEvent): void {
  event.preventDefault()
  event.stopImmediatePropagation()
  const mod = modifier(event)
  if (event.type === 'keyup') {
    // A modifier by itself counts as it is let go; with another key it was part of that one.
    if (mod && heldModifier === mod) commit(mod)
    return
  }
  if (event.repeat) return
  if (event.key === 'Escape') { stopCapture(); draw(); return }
  if (mod) { heldModifier = mod; return }
  const token = domKeyToToken(event)
  if (!token) return
  commit(heldModifier ? `${heldModifier}+${moduleKey(token)}` : token)
}

function onPointer(event: MouseEvent): void {
  if ((event.target as Element).closest('[data-cancel]')) return
  event.preventDefault()
  event.stopImmediatePropagation()
  if (event.type !== 'mousedown') return
  const token = mouseButtonToToken(event.button)
  if (!token) return
  // The click that follows belongs to the answer too.
  const swallow = (after: Event) => { after.preventDefault(); after.stopImmediatePropagation() }
  for (const type of ['click', 'auxclick', 'contextmenu']) window.addEventListener(type, swallow, { capture: true, once: true })
  window.setTimeout(() => { for (const type of ['click', 'auxclick', 'contextmenu']) window.removeEventListener(type, swallow, true) }, 400)
  commit(token)
}

function onWheel(event: WheelEvent): void {
  event.preventDefault()
  event.stopImmediatePropagation()
  if (event.deltaY) commit(event.deltaY < 0 ? 'WheelUp' : 'WheelDown')
}

function startCapture(next: Capture): void {
  stopCapture()
  capture = next
  heldModifier = ''
  window.addEventListener('keydown', onKey, true)
  window.addEventListener('keyup', onKey, true)
  window.addEventListener('mousedown', onPointer, true)
  window.addEventListener('contextmenu', onPointer, true)
  window.addEventListener('wheel', onWheel, { capture: true, passive: false })
  window.addEventListener('blur', cancelCapture)
}

function stopCapture(): void {
  capture = null
  window.removeEventListener('keydown', onKey, true)
  window.removeEventListener('keyup', onKey, true)
  window.removeEventListener('mousedown', onPointer, true)
  window.removeEventListener('contextmenu', onPointer, true)
  window.removeEventListener('wheel', onWheel, true)
  window.removeEventListener('blur', cancelCapture)
}

function cancelCapture(): void {
  stopCapture()
  draw()
}

function clicked(event: MouseEvent): void {
  const button = (event.target as Element).closest<HTMLButtonElement>('button')
  if (!button || !board) return
  const data = button.dataset
  const rowOf = (id: string) => keyRows.find(row => row.id === id)
  if (data.mode !== undefined) void save('options', { Enabled: data.mode })
  else if (data.keysGroup) { group = data.keysGroup as KeyGroup; search = ''; picked = ''; draw() }
  else if (data.key) { picked = picked === data.key ? '' : data.key; draw() }
  else if (data.wide) { localStorage.setItem('vi8-wide-keyboard', wide() ? '0' : '1'); draw() }
  else if (data.cancel) cancelCapture()
  else if (data.capture) { startCapture({ row: data.capture, old: data.old ?? null }); draw() }
  else if (data.remove === MENU_ROW) void save('options', { MenuKey: 'none' })
  else if (data.remove && data.old) {
    const row = rowOf(data.remove)
    if (row) void save('keys', changeRow(row, board.keys, data.old, null), t('Keybind removed'))
  } else if (data.reset) {
    const row = rowOf(data.reset)
    if (row) void save('keys', resetRow(row, board.keys, board.defaults))
  } else if (data.resetAll) {
    ++request
    void invoke<Keyboard>('reset_keyboard', { config: state.config })
      .then(next => { board = next; flashSaved(t('Saved')) }).catch(error => setNotice(error, true)).finally(draw)
  } else return
  event.stopPropagation()
}

function mounted(): void {
  const page = el('keys-page')
  if (!page) return
  page.addEventListener('click', clicked)
  page.addEventListener('change', event => {
    const input = event.target as HTMLInputElement
    if (input.dataset.mouse) {
      event.stopPropagation()
      const key = input.dataset.mouse
      const value = /^Mouse/.test(key) ? (input.checked ? 'vehicle' : 'camera') : input.checked ? '1' : '0'
      void save('mouse', { [key]: value })
    } else if (input.dataset.option) {
      event.stopPropagation()
      void save('options', { [input.dataset.option]: input.checked ? '1' : '0' })
    } else if (input.id === 'key-aim') {
      event.stopPropagation()
      void save('mouse', { AimSensitivity: (0.0001 * 100 ** (Number(input.value) / 100)).toFixed(6) }, t('Sensitivity saved'))
    }
  })
  page.addEventListener('input', event => {
    const input = event.target as HTMLInputElement
    if (input.id === 'key-search') {
      event.stopPropagation()
      search = input.value
      const list = page.querySelector('.key-list')
      if (list && board) list.innerHTML = rows(board)
    } else if (input.id === 'key-aim') {
      event.stopPropagation()
      input.style.setProperty('--fill', input.value + '%')
      const output = page.querySelector('output')
      if (output) output.textContent = input.value
    }
  })
  page.addEventListener('keydown', event => {
    const button = event.target
    const caps = [...page.querySelectorAll<HTMLButtonElement>('.key-modes [role=radio]')]
    if (!(button instanceof HTMLButtonElement) || !caps.includes(button)) return
    const next = navigationIndex(event.key, caps.indexOf(button), caps.length, document.documentElement.dir === 'rtl')
    if (next === null) return
    event.preventDefault()
    event.stopPropagation()
    caps[next].click()
  })
}

const keyboardPage: Page = { render, mounted, restoreFocus: true }

export { keyboardPage, refreshKeyboard, stopCapture }
