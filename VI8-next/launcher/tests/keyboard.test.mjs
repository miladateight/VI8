import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { registerHooks } from 'node:module'
import test from 'node:test'
import { LAUNCHER_LANGUAGES, setLanguage } from '../src/i18n.ts'

registerHooks({
  resolve(specifier, context, next) {
    return next(specifier.startsWith('.') && !specifier.endsWith('.ts') ? specifier + '.ts' : specifier, context)
  },
})
globalThis.document = { documentElement: {} }
const { changeRow, keyGroups, keyId, keysIn, lineKeys, moduleKey, needsKey, resetRow, rowChanged, rowKeys, rowsOf } = await import('../src/pc-keys.ts')
const { keyRows } = await import('../src/pc-keys-rows.ts')

const shipped = Object.fromEntries(readFileSync(new URL('../../../keyboard/docs/vi8-bindings.ini', import.meta.url), 'utf8')
  .split(/\r?\n/).map(line => /^([^#;=]+?)\s*=\s*([^#;]*?)\s*(?:[#;].*)?$/.exec(line)).filter(Boolean).map(([, name, value]) => [name, value]))
const row = id => keyRows.find(row => row.id === id)

test('every row stands for lines the keyboard module ships, and every group has rows', () => {
  assert.equal(new Set(keyRows.map(row => row.id)).size, keyRows.length)
  for (const { id, lines, side } of keyRows) {
    for (const line of lines) {
      assert.ok(Object.hasOwn(shipped, line), `${id}: ${line}`)
      assert.equal(line.startsWith('Axis '), side != null, `${id}: ${line}`)
    }
  }
  for (const { id } of keyGroups) assert.ok(rowsOf(id).length, id)
})

test('the shipped keys are the wished ones', () => {
  const keys = Object.fromEntries(keyRows.map(row => [row.id, rowKeys(row, shipped).join()]))
  assert.deepEqual([keys.horn, keys['blinker-left'], keys['blinker-right'], keys['high-beam'], keys.headlights], ['H', 'Q', 'E', 'T', 'L'])
  assert.deepEqual([keys['camera-view'], keys.map, keys.attack, keys.aim], ['V', 'M', 'R,Mouse1', 'Mouse2'])
  assert.deepEqual([keys['pitch-forward'], keys['roll-left']], ['Numpad8,Up', 'Numpad4,Left'])
})

test('a change touches only the lines and the side it is about', () => {
  assert.deepEqual(changeRow(row('horn'), shipped, 'H', 'N'), { INPUT_VEH_HORN: 'none, N' })
  assert.deepEqual(changeRow(row('horn'), shipped, null, 'Shift+B'), { INPUT_VEH_HORN: 'none, H, Shift+B' })
  assert.deepEqual(changeRow(row('horn'), shipped, 'H', null), { INPUT_VEH_HORN: 'none' })
  assert.deepEqual(changeRow(row('horn'), shipped, 'H', 'h'), { INPUT_VEH_HORN: 'none, h' })
  // Both lines of crouching follow, and the owner of the second stays.
  assert.deepEqual(changeRow(row('crouch'), shipped, 'Ctrl', 'K'), { B: 'K, Backspace', INPUT_DUCK: 'K @ INPUT_JUMP' })
  const lean = changeRow(row('lean-back'), shipped, 'Ctrl', 'K')
  assert.deepEqual(lean, { 'Axis INPUT_VEH_MOVE_UD': 'K, Shift' })
  const both = changeRow(row('lean-back'), shipped, null, 'K')
  assert.deepEqual(both, { 'Axis INPUT_VEH_MOVE_UD': 'Ctrl, Shift, K, none' })
  assert.deepEqual([lineKeys(both['Axis INPUT_VEH_MOVE_UD'], 0), lineKeys(both['Axis INPUT_VEH_MOVE_UD'], 1)], [['Ctrl', 'K'], ['Shift']])
  assert.deepEqual(changeRow(row('horn'), shipped, null, 'H'), {}, 'a key it has already')
})

test('what was changed is marked and goes back', () => {
  const lines = { ...shipped, ...changeRow(row('roll-left'), shipped, 'Numpad4', 'J') }
  assert.ok(rowChanged(row('roll-left'), lines, shipped) && !rowChanged(row('roll-right'), lines, shipped) && !rowChanged(row('horn'), lines, shipped))
  assert.deepEqual({ ...lines, ...resetRow(row('roll-left'), lines, shipped) }, shipped)
  assert.ok(needsKey(row('forward')) && needsKey(row('lean-back')) && !needsKey(row('horn')))
})

test('one key has one name, however it is written', () => {
  assert.deepEqual(['0x14', 'CapsLock', 'Num5', 'Numpad5', 'F3', '0x72', 'Shift+Num5', 'Mouse3+WheelDown'].map(keyId),
    ['CAPSLOCK', 'CAPSLOCK', 'NUMPAD5', 'NUMPAD5', '0X72', '0X72', 'SHIFT+NUMPAD5', 'MOUSE3+WHEELDOWN'])
  assert.deepEqual(['CapsLock', 'F3', 'Num5', 'W', '0xBC'].map(moduleKey), ['0x14', '0x72', 'Numpad5', 'W', '0xBC'])
  const drive = keysIn('drive', shipped)
  assert.ok(drive.get('Q').some(row => row.id === 'blinker-left') && drive.get('T').some(row => row.id === 'high-beam'))
  assert.ok(!keysIn('foot', shipped).get('Q').some(row => row.id === 'blinker-left'))
})

test('every row has its name in every language', async () => {
  for (const [code] of LAUNCHER_LANGUAGES.filter(([code]) => !['en', 'auto'].includes(code))) {
    await setLanguage(code, null)
    const catalog = (await import(`../src/locales/${code}.ts`)).default
    for (const { label } of [...keyRows, ...keyGroups]) assert.ok(catalog[label]?.trim(), `${code}: ${label}`)
  }
  await setLanguage('en', null)
})
