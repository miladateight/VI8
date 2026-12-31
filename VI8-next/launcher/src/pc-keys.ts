// VI8: the lines of the keyboard module's `native-bindings.ini` as rows with keys, and back.
import { keyRows, type KeyGroup, type KeyRow } from './pc-keys-rows'

export type { KeyGroup, KeyRow }
export type Lines = Record<string, string>

export const keyGroups: { id: KeyGroup; label: string }[] = [
  { id: 'foot', label: 'On foot' },
  { id: 'fight', label: 'Combat' },
  { id: 'drive', label: 'Driving' },
  { id: 'fly', label: 'Flying' },
  { id: 'menus', label: 'Phone and menus' },
  { id: 'more', label: 'More' },
]

const isNone = (key: string) => key.toLowerCase() === 'none'

function split(value: string): { keys: string[]; owner: string } {
  const at = value.indexOf('@')
  const list = (at < 0 ? value : value.slice(0, at)).split(',').map(key => key.trim())
  return { keys: list.length === 1 && !list[0] ? [] : list, owner: at < 0 ? '' : ' ' + value.slice(at).trim() }
}

/** The keys of one line, "none" and empty places left out. */
export function lineKeys(value: string, side?: 0 | 1): string[] {
  const { keys } = split(value)
  return keys.filter((key, at) => key && !isNone(key) && (side == null || at % 2 === side))
}

/** A row shows the keys of its first line. */
export function rowKeys(row: KeyRow, lines: Lines): string[] {
  const keys = lineKeys(lines[row.lines[0]] ?? '', row.side)
  return [...new Map(keys.map(key => [key.toLowerCase(), key])).values()]
}

/** Walking needs its four keys and an axis both sides: their last key stays. */
export function needsKey(row: KeyRow): boolean {
  return row.lines.some(line => line.startsWith('Move') || line.startsWith('Axis '))
}

function withKeys(value: string, side: 0 | 1 | undefined, change: (keys: string[]) => string[]): string {
  const { keys, owner } = split(value)
  if (side != null) {
    const other = lineKeys(value, side === 0 ? 1 : 0)
    const own = change(lineKeys(value, side))
    const [plus, minus] = side === 0 ? [own, other] : [other, own]
    const pairs = Math.max(plus.length, minus.length)
    return Array.from({ length: pairs }, (_, at) => [plus[at] ?? 'none', minus[at] ?? 'none']).flat().join(', ')
  }
  const blocked = keys.length > 0 && isNone(keys[0])
  return [...(blocked ? ['none'] : []), ...change(keys.filter(key => key && !isNone(key)))].join(', ') + owner
}

/** The lines to write so that `row` has `next` in place of `old` (no `old`: one key more; no `next`: one key fewer). */
export function changeRow(row: KeyRow, lines: Lines, old: string | null, next: string | null): Lines {
  const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase()
  const out: Lines = {}
  for (const line of row.lines) {
    if (!Object.hasOwn(lines, line)) continue
    const value = withKeys(lines[line], row.side, keys => {
      const kept = keys.flatMap(key => old != null && same(key, old) ? (next ? [next] : []) : [key])
      if (next && !kept.some(key => same(key, next))) kept.push(next)
      return kept.filter((key, at) => kept.findIndex(other => same(other, key)) === at)
    })
    if (value !== lines[line]) out[line] = value
  }
  return out
}

/** The lines to write so that `row` is as VI8 ships it. An axis line takes its other side along. */
export function resetRow(row: KeyRow, lines: Lines, defaults: Lines): Lines {
  return Object.fromEntries(row.lines
    .filter(line => Object.hasOwn(defaults, line) && lines[line] !== defaults[line])
    .map(line => [line, defaults[line]]))
}

export function rowChanged(row: KeyRow, lines: Lines, defaults: Lines): boolean {
  const all = (from: Lines) => row.lines.map(line => lineKeys(from[line] ?? '', row.side).join().toLowerCase()).join(';')
  return all(lines) !== all(defaults)
}

export const rowsOf = (group: KeyGroup) => keyRows.filter(row => row.group === group)

/** What a key does in one situation. Walking goes on in a fight, and the mouse and the phone are the same everywhere. */
const shown: Record<KeyGroup, { groups: KeyGroup[]; also?: string[] }> = {
  foot: { groups: ['foot'], also: ['weapon-wheel', 'phone', 'pause', 'reload', 'fire', 'aim', 'sidearms', 'long-guns', 'melee-weapon', 'explosives'] },
  fight: { groups: ['fight'], also: ['forward', 'back', 'left', 'right', 'sprint', 'crouch', 'cover', 'pause'] },
  drive: { groups: ['drive'], also: ['enter-vehicle', 'camera-view', 'map', 'minimap', 'phone', 'pause', 'weapon-wheel', 'look-behind', 'special-ability', 'character-selector', 'left', 'right'] },
  fly: { groups: ['fly'], also: ['enter-vehicle', 'camera-view', 'map', 'minimap', 'phone', 'pause'] },
  menus: { groups: ['menus'] },
  more: { groups: ['more'] },
}

export function keysIn(group: KeyGroup, lines: Lines): Map<string, KeyRow[]> {
  const { groups, also = [] } = shown[group]
  const map = new Map<string, KeyRow[]>()
  for (const row of keyRows.filter(row => groups.includes(row.group) || also.includes(row.id))) {
    for (const key of rowKeys(row, lines)) {
      const id = keyId(key)
      map.set(id, [...(map.get(id) ?? []), row])
    }
  }
  return map
}

/** One spelling for each key: `0x14` and `CapsLock`, `Num5` and `Numpad5`. */
export function keyId(token: string): string {
  const key = token.trim().toUpperCase()
  const chord = /^(SHIFT|CTRL|ALT|MOUSE\d)\+(.+)$/.exec(key)
  if (chord) return `${chord[1]}+${keyId(chord[2])}`
  if (key === '0X14') return 'CAPSLOCK'
  const f = /^F(\d{1,2})$/.exec(key)
  if (f) return '0X' + (0x6f + Number(f[1])).toString(16).toUpperCase()
  return key.replace(/^NUM(?=\d$)/, 'NUMPAD')
}

/** A key of the launcher's own capture as the module spells it. */
export function moduleKey(token: string): string {
  if (token === 'CapsLock') return '0x14'
  const f = /^F(\d{1,2})$/.exec(token)
  if (f) return '0x' + (0x6f + Number(f[1])).toString(16).toUpperCase()
  return token.replace(/^Num(?=\d$)/, 'Numpad')
}
