import { t } from '../i18n'
import { esc } from '../ui'
import type { ModChecks, ModSource, ModUpdate } from '../mods'
import { setNotice } from '../feedback'
import { renderMods, type ModChange, type ModList } from '../mods'
import { missing, progressText, renderLibrary, waiting, type Progress, type Shelf } from '../mod-library'
import { saveConfig } from '../persistence'
import { el, profileEditBlocked, tx } from '../render'
import { state } from '../state'
import { type Page, views } from '../views'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { open } from '@tauri-apps/plugin-dialog'
import { confirmAction } from '../confirm'
import { flushPendingWrites } from '../flush'
import { t as profileText } from '../i18n'
import type { Config } from '../types'
import type { ModProfiles } from '../mods'

function modsLocked(): boolean {
  return profileEditBlocked()
}

async function refreshMods(): Promise<void> {
  const id = ++state.modsRequest
  const root = state.config.paths.larpExe
  const extra = state.config.paths.modsDir
  try {
    const [next, profiles, cards] = await Promise.all([
      invoke<ModList>('list_mods', { config: state.config }),
      invoke<ModProfiles>('list_mod_profiles').catch(() => null),
      invoke<Shelf>('mod_library', { config: state.config }).catch(() => undefined),
    ])
    next.profiles = profiles
    if (id !== state.modsRequest || root !== state.config.paths.larpExe || extra !== state.config.paths.modsDir) return
    state.mods = next
    shelf = cards
    updateModsBadge()
    if (state.tab === 'Mods') views.renderPane()
  } catch (error) {
    if (id === state.modsRequest && state.tab === 'Mods') setNotice(error, true)
  }
}

async function changeMods(action: () => Promise<unknown>, status = ''): Promise<void> {
  if (modsLocked()) { views.renderPane(); return }
  state.modsBusy = true
  if (action !== checkUpdates) checks.clear()
  progress = status
  ++state.modsRequest
  const focusId = document.activeElement?.id
  if (state.tab === 'Mods') views.renderPane()
  try {
    await action()
  } catch (error) {
    setNotice(error, true)
  } finally {
    progress = ''
    state.modsBusy = false
    state.runtimeAuto?.settled()
    await refreshMods()
    if (state.tab === 'Mods' && focusId && document.activeElement === document.body) el(focusId)?.focus({ preventScroll: true })
  }
}

async function setMod(change: ModChange, enabled: boolean): Promise<void> {
  switch (change.kind) {
    case 'native': {
      const previous = state.config.launch.disableNativeMods
      state.config.launch.disableNativeMods = !enabled
      try { await saveConfig('Native mods') }
      catch (error) { state.config.launch.disableNativeMods = previous; throw error }
      break
    }
    case 'file':
      await invoke('toggle_mod', { config: state.config, path: change.path, enabled })
      break
    case 'vise':
      await invoke('toggle_vise', { config: state.config, enabled })
      break
    case 'plugin':
    case 'script':
      await invoke('toggle_vise_item', { config: state.config, kind: change.kind, name: change.name, enabled })
      break
    case 'pack':
      await invoke('toggle_pack', { config: state.config, name: change.name, enabled })
      break
    case 'card':
      await invoke('switch_mod', { config: state.config, id: change.name, enabled })
      break
    case 'auto':
      await invoke('set_mod_auto_update', { enabled })
  }
}

type ProfileAction = { kind: 'create' | 'rename' | 'select'; name: string } | { kind: 'delete' | 'restore' }

async function editModProfile(action: ProfileAction): Promise<void> {
  await changeMods(async () => {
    state.editingProfile = true
    views.updateChrome()
    try {
      if (state.pendingPaths?.size && (await Promise.all(state.pendingPaths)).includes(false)) return
      await flushPendingWrites()
      if (state.saveError) throw profileText('Save failed')
      const run = state.configQueue.then(async () => {
        const active = state.mods?.profiles?.active
        if (!active) throw 'profile-missing'
        const next = await invoke<Config>('edit_mod_profile', { config: state.config, action, active })
        // Only the local native flag belongs in config. Preserve newer, unrelated edits.
        state.config.launch.disableNativeMods = next.launch.disableNativeMods
      })
      state.configQueue = run.then(() => undefined, () => undefined)
      await run
      setNotice()
    } catch (error) {
      if (error === 'profile-name') throw profileText('Use a profile name of 1 to 40 characters.')
      if (error === 'profile-duplicate') throw profileText('A profile with that name already exists.')
      if (error === 'profile-missing') throw profileText('Could not open the profile.') + ' ' + profileText('Refresh')
      if (error === 'profile-recovery') throw profileText('A mod profile switch was interrupted. Restore the previous selection.')
      throw profileText('Could not save the profile.') + ' ' + String(error)
    } finally {
      state.editingProfile = false
      views.updateChrome()
    }
  })
}

async function manageProfile(action: string, selected?: string): Promise<void> {
  if (modsLocked()) return
  const active = state.mods?.profiles?.active ?? 'Default'
  if (action === 'mods-restore') return editModProfile({ kind: 'restore' })
  if (action === 'mods-select') {
    if (selected && selected !== active) await editModProfile({ kind: 'select', name: selected })
    return
  }
  if (action === 'mods-delete') {
    if (await confirmAction(profileText('Delete profile'), tx('Delete “{0}” and switch to the Default mod profile?', active),
      profileText('Delete profile')) && active === state.mods?.profiles?.active) await editModProfile({ kind: 'delete' })
    return
  }
  const rename = action === 'mods-rename'
  const prompt = confirmAction(rename ? profileText('Rename profile') : profileText('New profile'),
    `${rename ? '' : `<p>${tx('New profiles start with all mods and loaders off.')}</p>`}
    <input class="input" id="mod-profile-name" maxlength="40" autocomplete="off" dir="auto"
      aria-label="${tx('Profile name')}" placeholder="${tx('Profile name')}">`, profileText('Save profile'))
  const input = el<HTMLInputElement>('mod-profile-name')
  if (!input) return
  if (rename) input.value = active
  input.focus()
  input.select()
  input.onkeydown = event => {
    if (event.key === 'Enter' && !event.isComposing) {
      event.preventDefault()
      input.closest('dialog')?.close('confirm')
    }
  }
  if (await prompt && active === (state.mods?.profiles?.active ?? 'Default')) {
    await editModProfile({ kind: rename ? 'rename' : 'create', name: input.value.trim() })
  }
}

async function chooseModFolder(clear: boolean): Promise<void> {
  const old = state.config.paths.modsDir
  const selected = clear ? '' : await open({ directory: true, multiple: false, defaultPath: old || undefined })
  if (typeof selected !== 'string') return
  state.config.paths.modsDir = selected ? await invoke<string>('check_mods_dir', { config: state.config, path: selected }) : ''
  try { await saveConfig('Extra mods folder') }
  catch (error) { state.config.paths.modsDir = old; throw error }
}

const checks: ModChecks = new Map()
let progress = ''

let shelf: Shelf | undefined
/** The download that goes on in the background, and the mods that get their new version. */
let fetching = ''
const queue = new Set<string>()
let working = false

/** How many mods have a newer version, on the tab itself. */
function updateModsBadge(): void {
  const badge = el('nav-badge-mods')
  const count = waiting(shelf).filter(card => card.enabled).length
  if (!badge) return
  badge.hidden = !count
  badge.textContent = String(count)
  const tab = el('tab-Mods')
  if (count) tab?.setAttribute('aria-description', t('{0} updates for mods', count))
  else tab?.removeAttribute('aria-description')
}

function showProgress(payload: Progress): void {
  if (payload.stage === 'download') fetching = progressText(payload)
  else progress = progressText(payload)
  const line = document.querySelector('#mods-progress')
  if (line) line.textContent = progress || fetching
  else if (state.tab === 'Mods') views.renderPane()
}

/** Until the game has ended and nothing else of the launcher is at work. */
async function idle(): Promise<void> {
  while (modsLocked()) await new Promise(resolve => window.setTimeout(resolve, 1000))
}

/**
 * Fetches and puts in the newest version of each, one after the other. The download runs beside everything else and
 * waits while the game runs; only putting the files in holds the page. One that fails keeps no other from its update.
 */
async function updateMods(ids: string[]): Promise<void> {
  for (const id of ids) queue.add(id)
  if (state.tab === 'Mods') views.renderPane()
  if (working) return
  working = true
  const done: string[] = []
  const failed: string[] = []
  try {
    for (const id of queue) {
      const name = shelf?.cards.find(card => card.id === id)?.name ?? id
      try {
        for (let fetched = false; !fetched;) {
          await idle()
          fetched = await invoke('download_mod', { config: state.config, id }).then(() => true, error => {
            if (error === 'The game is running.') return false
            throw error
          })
        }
        fetching = ''
        await idle()
        let problem: unknown
        await changeMods(async () => {
          try { done.push(`${name} ${await invoke<string>('update_mod', { config: state.config, id })}`) }
          catch (error) { problem = error }
        }, t('Installing {0}…', name))
        if (problem) throw problem
      } catch (error) {
        failed.push(`${name}: ${t(String(error))}`)
      }
      fetching = ''
      queue.delete(id)
    }
  } finally {
    working = false
    queue.clear()
    if (state.tab === 'Mods') views.renderPane()
  }
  if (failed.length) setNotice([t('Not updated: {0}', failed.join('\n')), done.length ? t('Updated: {0}', done.join(', ')) : ''].filter(Boolean).join('\n'), true)
  else if (done.length) setNotice(t('Updated: {0}', done.join(', ')))
}

/** The VI8 Full Mod: what is not in yet of it. What did not work out is still on the page, to try again. */
async function installFullMod(): Promise<void> {
  await updateMods(missing(shelf).map(part => part.id))
  if (shelf?.fullWanted && !missing(shelf).length) await invoke('full_mod_done').catch(() => undefined)
}

/** The package that is called Full Mod puts its mods in by itself, once VI8 is set up. */
function wantedMods(): boolean {
  if (!shelf?.fullWanted || state.firstRunPending) return false
  if (missing(shelf).length) setNotice(t('The mods of the VI8 Full Mod are on their way. The Mods page shows how far they are.'))
  void installFullMod()
  return true
}

async function addMods(paths: string[]): Promise<void> {
  await changeMods(async () => {
    const names: string[] = []
    for (const path of paths) names.push(await invoke<string>('install_mod_file', { config: state.config, path }))
    if (names.length) setNotice(t('Installed: {0}', names.join(', ')))
  }, t('Installing…'))
}

async function goBack(id: string): Promise<void> {
  const card = shelf?.cards.find(card => card.id === id)
  if (!card || modsLocked()) return
  if (await confirmAction(t('Back to {0}', card.before), tx('{0} goes back to the version it had before its last update.', card.name), t('Back to {0}', card.before))) {
    await changeMods(async () => { await invoke('restore_mod', { config: state.config, id }) })
  }
}

/** At the start: asks for new versions, and puts them in when the player wants that. Never beside a running game. */
async function keepModsCurrent(): Promise<void> {
  void listen<Progress>('mod-progress', ({ payload }) => showProgress(payload))
  void getCurrentWebview().onDragDropEvent(({ payload }) => {
    if (payload.type === 'drop' && state.tab === 'Mods' && !modsLocked()) void addMods(payload.paths.filter(path => /[.](zip|dll)$/i.test(path)))
  })
  try { shelf = await invoke<Shelf>('check_mods', { config: state.config, force: false }) }
  catch { return }
  updateModsBadge()
  if (wantedMods()) return
  const ids = waiting(shelf).filter(card => card.enabled).map(card => card.id)
  if (shelf.auto && ids.length && !state.firstRunPending) void updateMods(ids)
  else if (state.tab === 'Mods') views.renderPane()
}

function renderModsPage(): string {
  const busy = modsLocked()
  const library = state.mods && shelf
    ? renderLibrary(state.mods, shelf, { busy, nativeOff: state.config.launch.disableNativeMods, progress: progress || fetching, queue })
    : undefined
  return renderMods(state.mods, state.config.paths.modsDir, state.config.launch.disableNativeMods, busy, { checks, progress, library })
}

function repositoryDialog(path: string, source?: ModSource | null): Promise<{ repo: string | null; version: string } | undefined> {
  const dialog = document.createElement('dialog')
  dialog.className = 'save-confirm mod-dialog'
  dialog.setAttribute('aria-labelledby', 'mod-dialog-title')
  dialog.innerHTML = `<form method="dialog">
    <h2 id="mod-dialog-title">${esc(t('Link a repository'))}</h2>
    <bdi class="mod-path" dir="ltr">${esc(path)}</bdi>
    <label><bdi>GitHub / Forgejo</bdi>
      <input name="repo" dir="ltr" required maxlength="240" autocomplete="off" autofocus spellcheck="false"
        placeholder="https://github.com/owner/repo" value="${esc(source?.repo ?? '')}"></label>
    <p>${esc(t('Use owner/repo or an HTTPS repository URL on github.com, git.vodka.build or codeberg.org.'))}</p>
    <label>${esc(t('Installed version (optional)'))}
      <input name="version" dir="ltr" maxlength="255" placeholder="v1.0.0" value="${esc(source?.version ?? '')}"></label>
    <p>${esc(t('Links follow file paths. Review the link and version after replacing a file.'))}</p>
    <p>${esc(t('Only use repositories you trust. Leave the version blank if you don’t know it.'))}</p>
    <div class="version-actions">
      <button class="btn sm primary" value="save">${esc(t('Save link'))}</button>
      ${source ? `<button class="btn sm" formnovalidate value="unlink">${esc(t('Unlink'))}</button>` : ''}
      <button class="btn sm" formnovalidate value="cancel">${esc(t('Cancel'))}</button>
    </div></form>`
  document.body.append(dialog)
  return new Promise(resolve => {
    dialog.onclose = () => {
      const data = new FormData(dialog.querySelector('form')!)
      dialog.remove()
      resolve(dialog.returnValue === 'unlink' ? { repo: null, version: '' }
        : dialog.returnValue === 'save' ? { repo: String(data.get('repo')).trim(), version: String(data.get('version') ?? '').trim() }
          : undefined)
    }
    dialog.showModal()
  })
}

async function checkUpdates(): Promise<void> {
  const paths = Object.entries(state.mods?.updates ?? {}).filter(([, source]) => source).map(([path]) => path)
  checks.clear()
  const config = structuredClone(state.config)
  const request = state.modsRequest
  // Keep the number of simultaneous metadata requests bounded. A broken
  // repository must not hide updates from other authors.
  const pending = paths.values()
  async function worker() {
    for (const path of pending) {
      if (request !== state.modsRequest) return
      const source = state.mods?.updates?.[path]
      const result = await invoke<ModUpdate>('check_mod_update', { config, path }).catch(error => String(error))
      if (request !== state.modsRequest) return
      if (source && (typeof result === 'string' ||
        (source.repo === result.source.repo && source.version === result.source.version))) {
        checks.set(path, { source, result })
      }
      progress = `${t('Checking…')} ${checks.size}/${paths.length}`
      if (state.tab === 'Mods') views.renderPane()
    }
  }
  await Promise.all([worker(), worker(), worker()])
}

function wireModKeys(): void {
  for (const row of document.querySelectorAll<HTMLElement>('.mods-page .mod-row')) {
    row.onkeydown = event => {
      if (event.key === 'ArrowLeft' || event.key === 'ArrowRight' || event.key === 'Enter') {
        event.preventDefault()
        row.querySelector('input')?.click()
      } else if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
        event.preventDefault()
        const controls = [...document.querySelectorAll<HTMLInputElement>('.mods-page [data-mod]:enabled')]
        const index = controls.indexOf(event.target as HTMLInputElement)
        controls[(index + (event.key === 'ArrowUp' ? -1 : 1) + controls.length) % controls.length]?.focus()
      }
    }
  }
}

const modsPage: Page = {
  render: renderModsPage, restoreFocus: true, mounted: wireModKeys,
}

async function runModAction(name: string, triggerBtn?: HTMLButtonElement): Promise<void> {
  const path = triggerBtn?.dataset.path
  const id = triggerBtn?.dataset.id
  switch (name) {
    case 'mods-link': {
      if (!path || modsLocked()) return
      const input = await repositoryDialog(path, state.mods?.updates[path])
      if (input) await changeMods(async () => {
        await invoke('link_mod', { config: state.config, path, ...input })
      }, t('Saving…'))
      break
    }
    case 'mods-check':
      await changeMods(checkUpdates, t('Checking…'))
      break
    case 'mods-library-check':
      await changeMods(async () => { shelf = await invoke<Shelf>('check_mods', { config: state.config, force: true }) }, t('Checking…'))
      break
    case 'mods-update':
      if (id) void updateMods([id])
      break
    case 'mods-update-all':
      void updateMods(waiting(shelf).map(card => card.id))
      break
    case 'mods-full':
      void installFullMod()
      break
    case 'mods-back':
      if (id) await goBack(id)
      break
    case 'mods-page':
      if (id) await invoke('open_mod_page', { id })
      break
    case 'mods-add': {
      const files = await open({ multiple: true, filters: [{ name: 'ZIP', extensions: ['zip', 'dll'] }] })
      if (files) await addMods([files].flat())
      break
    }
    case 'mods-refresh':
      checks.clear()
      await refreshMods()
      break
    case 'mods-open':
      await invoke('open_mods_folder', { config: state.config, kind: triggerBtn?.dataset.folder })
      break
    case 'mods-clear':
    case 'mods-browse':
      await changeMods(() => chooseModFolder(name === 'mods-clear'))
      break
    case 'mods-restore':
    case 'mods-new':
    case 'mods-select':
    case 'mods-rename':
    case 'mods-delete':
      await manageProfile(name, triggerBtn?.dataset.name)
      break
  }
}

export { addMods, changeMods, keepModsCurrent, modsPage, refreshMods, runModAction, setMod, wantedMods }
