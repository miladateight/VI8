//! VI8: the mods by name. A mod is often many files in three folders; here they are one card with one switch, its maker's
//! address, its version, and updates from its own releases on GitHub. What is not in [`KNOWN`] shows as the file it is.
//!
//! An update is fetched from the maker's newest stable release and has to have the SHA-256 GitHub gives for it. Only the
//! places in the mod's [`Known::map`] are written, a file it replaces goes to `mods_backup` first, and anything that fails
//! puts everything back. A mod that is switched off stays off.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail, ensure};
use reqwest::{Url, blocking::Client, redirect::Policy};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, State, async_runtime};

use super::{ModList, PACKS_OFF, create_dir, metadata, read_optional, runner, runtime_file, safe_name};
use crate::{Launcher, Reply, change_mod, config::Config, reply, settings, updater::compare_versions};

const FILE: &str = "mod-library.json";
const BACKUP: &str = "mods_backup";
const STAGING: &str = "mods_new";
const MANIFEST: &str = "manifest.json";
/// Lies beside `VI8.exe` in the Full Mod package until its mods are in.
const FULL_MOD: &str = "full-mod.txt";
/// Archives on their way in, also half ones: a download goes on where it broke off.
const DOWNLOADS: &str = "mods_downloads";
/// What the page takes for "later": it asks again once the game has ended.
const PAUSED: &str = "The game is running.";
const LIMIT: u64 = 32 << 20;
/// The biggest archive, and what one may unpack to.
const MOST: u64 = 4 << 30;
const MOST_UNPACKED: u64 = 12 << 30;
const MOST_FILES: usize = 100_000;
/// How long the newest version of a mod is taken for known.
const FRESH: u64 = 6 * 3600;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// Other mods need it.
    Base,
    Mod,
    /// Models, pictures, places.
    World,
}

pub struct Known {
    id: &'static str,
    name: &'static str,
    author: &'static str,
    /// For the player, in English (the page translates it).
    about: &'static str,
    kind: Kind,
    /// `owner/name` on GitHub.
    repo: Option<&'static str>,
    /// The release's file: what stands before and after the version in its name.
    asset: Option<(&'static str, &'static str)>,
    /// How it is opened in the game.
    opens: &'static str,
    needs_vise: bool,
    /// What it consists of: files as VI8 lists them, `pack:NAME*` for folders of models and pictures.
    items: &'static [&'static str],
    /// Where the files of its archive go. The longest beginning that fits counts.
    map: &'static [(&'static str, &'static str)],
    /// Settings: written when they are missing, never replaced.
    keep: &'static [&'static str],
    /// Written only where there is one already (parts the player left out).
    optional: &'static [&'static str],
    /// The file that says its version, and what stands before it there.
    version: Option<(&'static str, &'static str)>,
    /// Why VI8 leaves installing it to its own installer.
    own_installer: bool,
    /// In the VI8 Full Mod, the set that goes in with one press.
    full: bool,
}

const NONE: Known = Known {
    id: "", name: "", author: "", about: "", kind: Kind::Mod, repo: None, asset: None, opens: "", needs_vise: false, items: &[], map: &[], keep: &[],
    optional: &[], version: None, own_installer: false, full: false,
};

pub const KNOWN: &[Known] = &[
    Known {
        id: "vise", name: "VISE", author: "letilav0", about: "The script extender. Most mods need it to work.", kind: Kind::Base,
        repo: Some("letilav0/VISE"), asset: Some(("VISE-Runner-Bundle-", "-windows-x64.zip")),
        items: &["plugins/vise-luau.asi", "plugins/vise-textures.asi", "plugins/vise-vfs.asi", "plugins/vise-menu.asi", "plugins/vise-mnk.asi", "plugins/vise-console.asi", "plugins/hello.asi"],
        map: &[
            ("vise_core.dll", "vise_core.dll"), ("ViceHook.dll", "ViceHook.dll"), ("xinput1_4.dll", "xinput1_4.dll"), ("vise-bundle.json", "vise-bundle.json"),
            ("plugins/", "plugins/"), ("scripts/", "scripts/"), ("profiles/", "profiles/"),
        ],
        keep: &["plugins/vise-menu-settings.json", "plugins/vise-mnk.ini"],
        optional: &["plugins/vise-menu.asi", "plugins/vise-mnk.asi", "plugins/vise-console.asi", "plugins/hello.asi"],
        version: Some(("vise-bundle.json", "\"version\": \"")), full: true,
        ..NONE
    },
    Known {
        id: "vicex", name: "ViceX", author: "DracoZs", about: "Menu with cars, weapons, places, police and much more.",
        repo: Some("DracoZs/ViceX"), asset: Some(("ViceX-", ".zip")), opens: "F4 · R1 + →", items: &["mods/vicex.dll"], map: &[("mods/", "mods/")],
        version: Some(("mods/vicex/build.json", "\"version\":\"")), full: true, ..NONE
    },
    Known {
        id: "protagonist-swap", name: "Protagonist Swap", author: "Sweet-Victory", about: "Play as someone else than Jason or Lucia.",
        repo: Some("Sweet-Victory/protagonist-swap-mod"), asset: Some(("protagonist-swap", ".dll")), opens: "Page Up · R1 + →", items: &["mods/protagonist-swap.dll"],
        map: &[("protagonist-swap.dll", "mods/protagonist-swap.dll")], ..NONE
    },
    Known {
        id: "modmee", name: "Modmee Character Editor", author: "Modmee", about: "Face, body, hair and clothes of the characters.",
        repo: Some("Modmee/modmee-character-editor"), asset: Some(("ModmeeCharacterEditor-", "-Universal.zip")), opens: "F5", needs_vise: true,
        items: &["plugins/modmee.asi"], map: &[("payload/editor/plugins/", "plugins/")], full: true, ..NONE
    },
    Known {
        id: "swipe", name: "Swipe", author: "Luskinha", about: "A dating app on the phone.", opens: "End", needs_vise: true,
        items: &["plugins/swipe-partner.asi", "plugins/swipe-screen.asi", "scripts/swipe.luau"], map: &[("plugins/", "plugins/"), ("scripts/", "scripts/")],
        version: Some(("scripts/swipe.luau", "Better Relationship ")), ..NONE
    },
    Known {
        id: "native-first-person", name: "Native First Person", author: "0xAuro", about: "First person with a field of view of your own.",
        repo: Some("0xAuro/NativeFirstPerson"), asset: Some(("NativeFirstPerson-v", ".zip")), needs_vise: true, items: &["plugins/NativeFirstPerson.asi"],
        map: &[("NativeFirstPerson.", "plugins/NativeFirstPerson.")], keep: &["plugins/NativeFirstPerson.ini"], full: true, ..NONE
    },
    Known {
        id: "native-quit", name: "Native Quit", author: "0xAuro", about: "Quit the game from its pause menu.",
        repo: Some("0xAuro/NativeQuit"), asset: Some(("NativeQuit-v", ".zip")), needs_vise: true, items: &["plugins/NativeQuit.asi"],
        map: &[("NativeQuit.", "plugins/NativeQuit.")], keep: &["plugins/NativeQuit.ini"], full: true, ..NONE
    },
    Known {
        id: "real-florida", name: "Real Florida Overhaul", author: "ZBGC", about: "Real places, shops, signs, car makes and apps.", kind: Kind::World,
        repo: Some("ZBGC/Real-Florida-Overhaul"), asset: Some(("Real-Florida-Overhaul-v", ".zip")), needs_vise: true,
        items: &["scripts/real_*", "scripts/the_big_w.luau", "pack:real-*", "pack:addon"], map: &[("bin/mods/", "mods/"), ("bin/scripts/", "scripts/")],
        version: Some(("real-florida-setup.json", "\"Real Florida Overhaul\":  \"")), full: true, ..NONE
    },
    Known {
        id: "persian", name: "Persian translation", author: "", about: "The game's texts in Persian.", items: &["mods/fa_persian.dll", "mods/fa_persian.asi"], ..NONE
    },
    Known {
        id: "jf-keyboard", name: "JF PC Native Controls", author: "jfmmm", about: "Built into VI8 since 0.1.8, which leaves this copy out.",
        items: &["mods/native_input.dll"], ..NONE
    },
    Known {
        id: "vi8-lights", name: "VI8 vehicle lights", author: "VI8", about: "High beam on a key of its own. Built into the PC keys since 0.1.8.",
        needs_vise: true, items: &["scripts/vi8_vehicle_lights.luau"], ..NONE
    },
    Known {
        id: "mandy-voice", name: "Mandy Voice", author: "JoJohanse", about: "Mandy's voice for Lucia.", repo: Some("JoJohanse/mandy-total-replace"),
        asset: Some(("mandy-voice-only-", ".zip")), items: &["mods/mandy-voice.asi"], own_installer: true, ..NONE
    },
];

fn known(id: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|k| k.id == id)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Installed {
    version: String,
    /// Relative to the core's folder.
    files: Vec<String>,
    /// A mod VI8 does not know, from an archive of the player's: its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Offer {
    version: String,
    name: String,
    url: String,
    size: u64,
    sha256: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Checked {
    at: u64,
    offer: Option<Offer>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    error: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Library {
    /// New versions go in by themselves.
    auto: bool,
    installed: BTreeMap<String, Installed>,
    checked: BTreeMap<String, Checked>,
}

fn load(base: &Path) -> Result<Library> {
    match read_optional(&base.join(FILE), LIMIT)? {
        Some(bytes) => serde_json::from_slice(&bytes).with_context(|| format!("Reading {FILE}")),
        None => Ok(Library::default()),
    }
}

fn save(base: &Path, library: &Library) -> Result<()> {
    settings::atomic_write(&base.join(FILE), &serde_json::to_vec_pretty(library)?)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// `file` (with its path), `plugin`, `script` or `pack` (with its name): what switches it alone.
    kind: &'static str,
    name: String,
    path: String,
    enabled: bool,
    conflict: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    id: String,
    name: String,
    author: String,
    about: String,
    kind: Kind,
    url: String,
    opens: String,
    needs_vise: bool,
    enabled: bool,
    version: String,
    /// The newest version, once it was asked for.
    latest: String,
    /// `None`: the installed version is not known.
    update: Option<bool>,
    size: u64,
    checked: u64,
    error: String,
    can_install: bool,
    /// The version from before the last update, which can come back.
    before: String,
    items: Vec<Item>,
}

/// One mod of the VI8 Full Mod.
#[derive(Debug, Serialize)]
pub struct Part {
    id: &'static str,
    name: &'static str,
    author: &'static str,
    about: &'static str,
    installed: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shelf {
    auto: bool,
    cards: Vec<Card>,
    full: Vec<Part>,
    /// This VI8 came as the Full Mod package, and its mods are not all in yet.
    full_wanted: bool,
}

fn fits(pattern: &str, name: &str) -> bool {
    let (pattern, name) = (pattern.to_lowercase(), name.to_lowercase());
    pattern.strip_suffix('*').map_or(pattern == name, |start| name.starts_with(start))
}

fn all_items(list: &ModList) -> Vec<(String, Item)> {
    let mut out: Vec<(String, Item)> = list
        .mods
        .iter()
        .filter(|m| list.folders.iter().any(|f| f.default && f.path == m.folder))
        .map(|m| {
            let item = Item { kind: "file", name: m.name.clone(), path: m.path.display().to_string(), enabled: m.enabled, conflict: m.conflict || m.shadowed };
            (format!("mods/{}", m.name), item)
        })
        .collect();
    if let Some(vise) = &list.vise {
        for (kind, folder, items) in [("plugin", "plugins", &vise.plugins), ("script", "scripts", &vise.scripts)] {
            out.extend(items.iter().map(|i| {
                (format!("{folder}/{}", i.name), Item { kind, name: i.name.clone(), path: i.path.display().to_string(), enabled: i.enabled, conflict: i.conflict })
            }));
        }
        out.extend(vise.packs.iter().map(|p| {
            (format!("pack:{}", p.name), Item { kind: "pack", name: p.name.clone(), path: String::new(), enabled: p.enabled, conflict: p.conflict })
        }));
    }
    out
}

/// The version `text` has after `before`: numbers, dots, and what a trial version adds.
fn version_after(text: &str, before: &str) -> Option<String> {
    let rest = &text[text.find(before)? + before.len()..];
    let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || ".-_".contains(c))).unwrap_or(rest.len());
    let version = rest[..end].trim_end_matches('.').trim_start_matches('v');
    version.starts_with(|c: char| c.is_ascii_digit()).then(|| version.to_owned())
}

fn installed_version(root: &Path, mod_: &Known, library: &Library) -> String {
    let own = mod_.version.and_then(|(file, before)| {
        let places = [Some(root.join(file)), parked(root, file)];
        let bytes = places.iter().flatten().find_map(|path| read_optional(path, 4 << 20).ok().flatten())?;
        version_after(&String::from_utf8_lossy(&bytes), before)
    });
    own.or_else(|| library.installed.get(mod_.id).map(|i| i.version.clone())).unwrap_or_default()
}

/// What a version is compared by: `1.5.4-beta` is newer than 1.5.3 and older than 1.5.4.
fn newer(installed: &str, latest: &str) -> Option<bool> {
    if installed.is_empty() || latest.is_empty() {
        return None;
    }
    if installed == latest {
        return Some(false);
    }
    compare_versions(installed, latest).map(|order| order.is_lt())
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn before(root: &Path, id: &str) -> String {
    manifest(root, id).ok().flatten().map(|m| m.version).unwrap_or_default()
}

pub fn shelf(base: &Path, config: &Config, list: &ModList) -> Result<Shelf> {
    let root = runner(config)?;
    let library = load(base)?;
    let mut left = all_items(list);
    let mut cards = Vec::new();
    for mod_ in KNOWN {
        let vise = mod_.id == "vise";
        let (own, rest): (Vec<_>, Vec<_>) = left.into_iter().partition(|(path, _)| mod_.items.iter().any(|item| fits(item, path)));
        left = rest;
        if own.is_empty() && !(vise && list.vise.is_some()) {
            continue;
        }
        let items: Vec<Item> = own.into_iter().map(|(_, item)| item).collect();
        let checked = library.checked.get(mod_.id).cloned().unwrap_or_default();
        let version = installed_version(root, mod_, &library);
        let latest = checked.offer.as_ref().map(|o| o.version.clone()).unwrap_or_default();
        cards.push(Card {
            id: mod_.id.into(), name: mod_.name.into(), author: mod_.author.into(), about: mod_.about.into(), kind: mod_.kind,
            url: mod_.repo.map(|r| format!("https://github.com/{r}")).unwrap_or_default(), opens: mod_.opens.into(), needs_vise: mod_.needs_vise,
            enabled: if vise { list.vise.as_ref().is_some_and(|v| v.enabled) } else { items.iter().any(|i| i.enabled) },
            update: if checked.offer.is_some() { newer(&version, &latest) } else { Some(false) },
            version, latest, size: checked.offer.map_or(0, |o| o.size), checked: checked.at, error: checked.error,
            can_install: mod_.repo.is_some() && !mod_.own_installer, before: before(root, mod_.id), items,
        });
    }
    // Archives of the player's that VI8 does not know keep their files together too.
    for (id, installed) in library.installed.iter().filter(|(id, _)| known(id).is_none()) {
        let has = |path: &str| {
            installed.files.iter().any(|file| {
                let pack = file.strip_prefix("mods/stream/").or_else(|| file.strip_prefix("mods/textures/")).and_then(|f| f.split_once('/')).map(|(p, _)| p);
                file.eq_ignore_ascii_case(path) || pack.is_some_and(|p| path.strip_prefix("pack:").is_some_and(|name| name.eq_ignore_ascii_case(p)))
            })
        };
        let (own, rest): (Vec<_>, Vec<_>) = left.into_iter().partition(|(path, _)| has(path));
        left = rest;
        if own.is_empty() {
            continue;
        }
        let items: Vec<Item> = own.into_iter().map(|(_, item)| item).collect();
        cards.push(Card {
            id: id.clone(), name: installed.name.clone().unwrap_or_else(|| id.clone()), author: String::new(), about: String::new(), kind: Kind::Mod, url: String::new(),
            opens: String::new(), needs_vise: items.iter().any(|i| i.kind != "file"), enabled: items.iter().any(|i| i.enabled), version: installed.version.clone(),
            latest: String::new(), update: Some(false), size: 0, checked: 0, error: String::new(), can_install: false, before: before(root, id), items,
        });
    }
    let full = KNOWN
        .iter()
        .filter(|m| m.full)
        .map(|m| Part { id: m.id, name: m.name, author: m.author, about: m.about, installed: cards.iter().any(|c| c.id == m.id) })
        .collect();
    let full_wanted = metadata(&base.join(FULL_MOD))?.is_some();
    Ok(Shelf { auto: library.auto, cards, full, full_wanted })
}

/// VISE takes a missing `vise.ini` for one without its overlay, which the menus of other mods are drawn with. Its reminder
/// is off: VI8 looks for new versions itself.
const VISE_INI: &str = "[vise]\r\nenable_overlay = true\r\nlog_level = info\r\nupdate_reminder = false\r\n";

/// A mod whose maker's file has a fault VI8 has mended: `mods/modmee` in VI8's source has the change. Only that one file,
/// known by its sum, gives way; a newer version of the mod is left as it is.
struct Mended {
    file: &'static str,
    makers: &'static str,
    /// Beside `VI8.exe`.
    ours: &'static str,
}

const MENDED: &[Mended] = &[Mended {
    file: "plugins/modmee_core/modmee_core.dll",
    makers: "9fc371a2d073cbba9c1f80e461e6bfd2bf4c992ea8c95839110673786d160c9b",
    ours: "fixes/modmee_core-0.43.8.dll",
}];

/// Puts VI8's mended files in the place of the makers' faulty ones.
fn mend(base: &Path, root: &Path, list: &[Mended]) -> Result<()> {
    for one in list {
        let (here, ours) = (root.join(one.file), base.join(one.ours));
        if metadata(&here)?.is_none() || metadata(&ours)?.is_none() {
            continue;
        }
        let mut sum = Sha256::new();
        std::io::copy(&mut fs::File::open(&here)?, &mut sum)?;
        if format!("{:x}", sum.finalize()) == one.makers {
            settings::atomic_write(&here, &fs::read(&ours)?)?;
        }
    }
    Ok(())
}

/// Switches every part of a card.
fn switch(base: &Path, config: &Config, id: &str, enabled: bool) -> Result<()> {
    if id == "vise" {
        return super::set_vise_enabled(config, enabled);
    }
    let list = super::list(config);
    let card = shelf(base, config, &list)?.cards.into_iter().find(|c| c.id == id).context("Mod no longer listed. Refresh and try again.")?;
    ensure!(!card.items.iter().any(|i| i.conflict), "Multiple copies of this mod exist in the same folder");
    for item in card.items.iter().filter(|i| i.enabled != enabled) {
        match item.kind {
            "file" => drop(super::set_enabled(config, Path::new(&item.path), enabled)?),
            "pack" => super::set_pack_enabled(config, Some(&item.name), enabled)?,
            kind => super::set_vise_item_enabled(config, kind, &item.name, enabled)?,
        }
    }
    Ok(())
}

// --- releases ---

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
    browser_download_url: String,
}

/// What a release has for `mod_`. Its file has to be the maker's own, with the sum GitHub made of it.
fn offer(mod_: &Known, release: Release) -> Result<Offer> {
    let repo = mod_.repo.context("This mod has no address")?;
    ensure!(!release.draft && !release.prerelease, "No public stable release found.");
    let version = release.tag_name.trim_start_matches('v').to_owned();
    ensure!(version.len() < 40 && version_after(&version, "").as_deref() == Some(&version), "Invalid release metadata.");
    let (start, end) = mod_.asset.context("This mod has no release file")?;
    let names = [format!("{start}{version}{end}"), format!("{start}v{version}{end}"), format!("{start}{end}")];
    let asset = names.iter().find_map(|name| release.assets.iter().find(|a| a.name == *name)).with_context(|| format!("The release has no {}", names[0]))?;
    let sha256 = asset.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()));
    let url = format!("https://github.com/{repo}/releases/download/{}/{}", release.tag_name, asset.name);
    ensure!(asset.browser_download_url == url && (1..=MOST).contains(&asset.size), "Invalid release metadata.");
    Ok(Offer { version, name: asset.name.clone(), url, size: asset.size, sha256: sha256.context("The release has no checksum.")?.to_ascii_lowercase() })
}

/// GitHub hands a release's files to a host of its own; nothing else may answer.
fn may_redirect(from: &[Url], to: &Url) -> bool {
    from.len() == 1
        && from[0].host_str() == Some("github.com")
        && to.scheme() == "https"
        && to.port().is_none()
        && to.username().is_empty()
        && to.password().is_none()
        && to.host_str().is_some_and(|host| host.ends_with(".githubusercontent.com"))
}

fn client(timeout: u64) -> Result<Client> {
    Client::builder()
        .https_only(true)
        .referer(false)
        .redirect(Policy::custom(|attempt| {
            if may_redirect(attempt.previous(), attempt.url()) { attempt.follow() } else { attempt.error("Refusing unexpected or excessive release redirect") }
        }))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(timeout))
        .user_agent("VI8-Launcher")
        .build()
        .context("Cannot reach the repository host.")
}

fn newest(web: &Client, mod_: &Known) -> Result<Offer> {
    let repo = mod_.repo.context("This mod has no address")?;
    let answer = web
        .get(format!("https://api.github.com/repos/{repo}/releases/latest"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| anyhow::anyhow!(if e.is_timeout() { "Connection timed out." } else { "Cannot reach the repository host." }))?;
    match answer.status().as_u16() {
        200 => {}
        403 | 429 => bail!("Too many requests. Try again later."),
        404 => bail!("No public stable release found."),
        451 => bail!("Unavailable for legal reasons (HTTP 451)."),
        _ => bail!("Repository unavailable."),
    }
    let mut text = Vec::new();
    answer.take((8 << 20) + 1).read_to_end(&mut text)?;
    ensure!(text.len() <= 8 << 20, "Invalid release metadata.");
    offer(mod_, serde_json::from_slice(&text).map_err(|_| anyhow::anyhow!("Invalid release metadata."))?)
}

/// Asks for the newest version of every mod that is installed. Without `force` not again within [`FRESH`].
fn check(base: &Path, config: &Config, force: bool) -> Result<Shelf> {
    let list = super::list(config);
    let ids: Vec<String> = shelf(base, config, &list)?
        .cards
        .into_iter()
        .filter(|c| !c.url.is_empty() && (force || now().saturating_sub(c.checked) > FRESH))
        .map(|c| c.id)
        .collect();
    if !ids.is_empty() {
        let web = client(20)?;
        let found: Vec<(String, Result<Offer>)> = std::thread::scope(|scope| {
            let asked: Vec<_> = ids
                .iter()
                .filter_map(|id| known(id))
                .map(|mod_| {
                    let web = web.clone();
                    scope.spawn(move || (mod_.id.to_owned(), newest(&web, mod_)))
                })
                .collect();
            asked.into_iter().filter_map(|thread| thread.join().ok()).collect()
        });
        let mut library = load(base)?;
        for (id, result) in found {
            let last = library.checked.remove(&id).unwrap_or_default();
            let checked = match result {
                Ok(offer) => Checked { at: now(), offer: Some(offer), error: String::new() },
                Err(e) => Checked { at: last.at, offer: last.offer, error: format!("{e:#}") },
            };
            library.checked.insert(id, checked);
        }
        save(base, &library)?;
    }
    shelf(base, config, &list)
}

// --- putting files in ---

/// One file of an archive: its place in it, and where it goes, relative to the core's folder.
#[derive(Clone, Debug, PartialEq)]
struct Move {
    from: usize,
    to: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Manifest {
    /// The version the backup is of, and the one that took its place.
    version: String,
    after: String,
    /// Every file that was written, and whether there was one before.
    files: Vec<(String, bool)>,
    /// Set until every file is in its place: a start that finds it puts the old ones back.
    pending: bool,
}

fn manifest(root: &Path, id: &str) -> Result<Option<Manifest>> {
    read_optional(&backup_dir(root, id)?.join(MANIFEST), LIMIT)?.map(|bytes| Ok(serde_json::from_slice(&bytes)?)).transpose()
}

fn backup_dir(root: &Path, id: &str) -> Result<PathBuf> {
    ensure!(safe_name(id), "Invalid mod name");
    Ok(root.join(BACKUP).join(id))
}

/// A relative path of plain names, with `/`.
fn plain(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    (!path.is_empty() && path.split('/').all(safe_name)).then_some(path)
}

/// Where a file lies while its mod is switched off. `None`: it cannot be.
fn parked(root: &Path, to: &str) -> Option<PathBuf> {
    let (folder, name) = to.rsplit_once('/').unwrap_or(("", to));
    let pack = to.strip_prefix("mods/").filter(|rest| rest.starts_with("stream/") || rest.starts_with("textures/"));
    Some(match (folder, pack) {
        (_, Some(rest)) => root.join(PACKS_OFF).join(rest),
        ("plugins" | "scripts", _) => root.join(folder).join(".disabled").join(name),
        ("mods", _) => root.join(folder).join(format!("{name}.disabled")),
        ("", _) if name.eq_ignore_ascii_case(super::PROXY) => root.join(super::PROXY_OFF),
        _ => return None,
    })
}

/// The place `to` has now: where it is parked if that is where its mod lies.
fn place(root: &Path, to: &str) -> Result<PathBuf> {
    let here = root.join(to);
    if metadata(&here)?.is_some() {
        return Ok(here);
    }
    let Some(off) = parked(root, to) else { return Ok(here) };
    // A pack goes by its folder: a new file of one that is off belongs to the rest of it.
    let pack = to.strip_prefix("mods/").and_then(|rest| {
        let mut parts = rest.split('/');
        let (kind, name) = (parts.next()?, parts.next()?);
        (matches!(kind, "stream" | "textures") && parts.next().is_some()).then(|| root.join(PACKS_OFF).join(kind).join(name))
    });
    let is_off = match pack {
        Some(folder) => metadata(&folder)?.is_some(),
        None => metadata(&off)?.is_some(),
    };
    // (Both endings are taken for a mod that is off.)
    let other = off.with_extension("off");
    if !is_off && to.starts_with("mods/") && off.extension().is_some_and(|e| e == "disabled") && metadata(&other)?.is_some() {
        return Ok(other);
    }
    Ok(if is_off { off } else { here })
}

/// What of an archive goes where. `mod_`: by its map, else what every mod's archive may have.
fn plan(names: &[String], mod_: Option<&Known>) -> Result<Vec<Move>> {
    const ANY: &[(&str, &str)] =
        &[("mods/", "mods/"), ("plugins/", "plugins/"), ("scripts/", "scripts/"), ("bin/mods/", "mods/"), ("bin/plugins/", "plugins/"), ("bin/scripts/", "scripts/")];
    let map = mod_.map_or(ANY, |m| m.map);
    ensure!(!map.is_empty() && !mod_.is_some_and(|m| m.own_installer), "This mod has to be put in with its own installer.");
    let target = |name: &str| map.iter().filter(|(from, _)| name.starts_with(from)).max_by_key(|(from, _)| from.len()).map(|(from, to)| format!("{to}{}", &name[from.len()..]));
    // An archive often has one folder with everything in it.
    let first = names.first().and_then(|n| n.split_once('/')).map(|(first, _)| format!("{first}/"));
    let shared = first.filter(|first| names.iter().all(|n| n.starts_with(first)) && !names.iter().any(|n| target(n).is_some()));
    let mut moves = Vec::new();
    let mut seen = BTreeSet::new();
    for (from, name) in names.iter().enumerate().filter(|(_, n)| !n.ends_with('/')) {
        let name = name.strip_prefix(shared.as_deref().unwrap_or("")).unwrap_or(name);
        let Some(to) = target(name).filter(|to| !to.ends_with('/')) else { continue };
        let to = plain(&to).with_context(|| format!("Unsafe name in the archive: {name}"))?;
        let file = to.rsplit('/').next().unwrap_or(&to);
        ensure!(mod_.is_some() || !runtime_file(file), "The archive has a file that is no mod: {name}");
        ensure!(seen.insert(to.to_lowercase()), "The archive has {to} twice");
        moves.push(Move { from, to });
    }
    ensure!(!moves.is_empty(), "This archive has no mods, plugins or scripts folder. Follow its own instructions.");
    Ok(moves)
}

fn same_file(a: &Path, b: &Path) -> Result<bool> {
    let (mut a, mut b) = (fs::File::open(a)?, fs::File::open(b)?);
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut x, mut y) = (vec![0; 1 << 16], vec![0; 1 << 16]);
    loop {
        let n = a.read(&mut x)?;
        if n == 0 {
            return Ok(true);
        }
        b.read_exact(&mut y[..n])?;
        if x[..n] != y[..n] {
            return Ok(false);
        }
    }
}

fn move_over(from: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = to.parent() {
        create_dir(parent)?;
    }
    fs::rename(from, to).with_context(|| format!("Moving {}. Close the game and try again.", to.display()))
}

fn remove_tree(dir: &Path) -> Result<()> {
    if metadata(dir)?.is_some() {
        fs::remove_dir_all(dir).with_context(|| format!("Removing {}", dir.display()))?;
    }
    Ok(())
}

/// Puts back what the backup of `id` holds. The files of the version before come back; those it did not have go.
fn restore(root: &Path, id: &str) -> Result<Manifest> {
    let dir = backup_dir(root, id)?;
    let old = manifest(root, id)?.context("There is no version to go back to.")?;
    for (path, had) in &old.files {
        let path = plain(path).context("Damaged backup")?;
        let (kept, here) = (dir.join("files").join(&path), root.join(&path));
        if *had {
            // (Not there any more: an interrupted update had not come to it, or it is back already.)
            if metadata(&kept)?.is_some() {
                move_over(&kept, &here)?;
            }
        } else if metadata(&here)?.is_some_and(|m| m.is_file()) {
            fs::remove_file(&here).with_context(|| format!("Removing {}", here.display()))?;
        }
    }
    remove_tree(&dir)?;
    Ok(old)
}

/// Puts the files of `staged` (relative paths) in their places, the replaced ones into the backup. All or nothing.
fn put(root: &Path, id: &str, staging: &Path, staged: &[(String, String)], gone: &[String], versions: (&str, &str)) -> Result<Vec<String>> {
    let mut changes = Vec::new();
    for (from, to) in staged {
        let (new, here) = (staging.join(from), root.join(to));
        let had = metadata(&here)?.is_some();
        if !had || !same_file(&new, &here)? {
            changes.push((Some(new), to.clone(), had));
        }
    }
    changes.extend(gone.iter().map(|path| (None, path.clone(), true)));
    if !changes.is_empty() {
        let dir = backup_dir(root, id)?;
        remove_tree(&dir)?;
        create_dir(&dir)?;
        let mut note = Manifest {
            version: versions.0.to_owned(), after: versions.1.to_owned(), files: changes.iter().map(|(_, to, had)| (to.clone(), *had)).collect(), pending: true,
        };
        settings::atomic_write(&dir.join(MANIFEST), &serde_json::to_vec(&note)?)?;
        let done = changes.iter().try_for_each(|(new, to, had)| {
            let here = root.join(to);
            if *had {
                move_over(&here, &dir.join("files").join(to))?;
            }
            new.as_ref().map_or(Ok(()), |new| move_over(new, &here))
        });
        if let Err(e) = done {
            restore(root, id).context("The update failed, and the version before could not be put back")?;
            return Err(e);
        }
        note.pending = false;
        settings::atomic_write(&dir.join(MANIFEST), &serde_json::to_vec(&note)?)?;
    }
    Ok(staged.iter().map(|(_, to)| to.clone()).collect())
}

/// An update the launcher did not live to finish is taken back.
pub fn recover(config: &Config) -> Result<()> {
    let root = runner(config)?;
    remove_tree(&root.join(STAGING))?;
    for id in super::folder_names(&root.join(BACKUP))? {
        if manifest(root, &id)?.is_some_and(|m| m.pending) {
            restore(root, &id)?;
        }
    }
    Ok(())
}

/// Unpacks `archive` for `mod_` (or as an archive of the player's) and puts it in.
fn unpack(root: &Path, id: &str, mod_: Option<&Known>, archive: &Path, versions: (&str, &str)) -> Result<Vec<String>> {
    let staging = root.join(STAGING);
    let files = staging.join("files");
    create_dir(&files)?;
    let mut staged: Vec<(String, String)> = Vec::new();
    let is_zip = archive.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    let mut zip = if is_zip { Some(zip::ZipArchive::new(fs::File::open(archive)?).context("Opening the archive")?) } else { None };
    let names: Vec<String> = match &mut zip {
        Some(zip) => {
            ensure!(zip.len() <= MOST_FILES, "The archive has too many files");
            (0..zip.len()).map(|i| Ok(zip.by_index_raw(i)?.name().replace('\\', "/"))).collect::<Result<_>>()?
        }
        None => vec![archive.file_name().and_then(|n| n.to_str()).context("Unusual file name")?.to_owned()],
    };
    let mut unpacked = 0u64;
    for step in plan(&names, mod_)? {
        let here = place(root, &step.to)?;
        let there = metadata(&here)?.is_some();
        let named = |list: &[&str]| list.iter().any(|name| name.eq_ignore_ascii_case(&step.to));
        if mod_.is_some_and(|m| (there && named(m.keep)) || (!there && named(m.optional))) {
            continue;
        }
        let to = here.strip_prefix(root)?.to_str().context("Unusual folder name")?.replace('\\', "/");
        let new = files.join(&step.to);
        create_dir(new.parent().context("Missing parent folder")?)?;
        let mut out = fs::File::create_new(&new)?;
        let n = match &mut zip {
            Some(zip) => {
                let mut entry = zip.by_index(step.from)?;
                ensure!(entry.is_file(), "Links in the archive are not taken");
                std::io::copy(&mut (&mut entry).take(MOST_UNPACKED - unpacked + 1), &mut out).with_context(|| format!("Unpacking {}", step.to))?
            }
            None => std::io::copy(&mut fs::File::open(archive)?, &mut out)?,
        };
        unpacked += n;
        ensure!(unpacked <= MOST_UNPACKED, "The archive is too big");
        staged.push((step.to, to));
    }
    // A pack of a known mod is as its new version has it: files that are no longer in it go to the backup.
    let mut gone = Vec::new();
    let new: BTreeSet<String> = staged.iter().map(|(_, to)| to.to_lowercase()).collect();
    let packs: BTreeSet<String> = staged.iter().filter_map(|(_, to)| {
        let mut parts = to.split('/');
        let (top, kind, name) = (parts.next()?, parts.next()?, parts.next()?);
        let own = |name: &str| mod_.is_some_and(|m| m.items.iter().any(|i| i.ends_with('*') && fits(i, &format!("pack:{name}"))));
        (matches!(kind, "stream" | "textures") && parts.next().is_some() && own(name)).then(|| format!("{top}/{kind}/{name}"))
    }).collect();
    for pack in packs {
        walk(&root.join(&pack), &pack, &mut |path| if !new.contains(&path.to_lowercase()) { gone.push(path.to_owned()) })?;
    }
    put(root, id, &files, &staged, &gone, versions)
}

fn walk(dir: &Path, at: &str, found: &mut impl FnMut(&str)) -> Result<()> {
    if metadata(dir)?.is_none() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().into_string().map_err(|_| anyhow::anyhow!("Unusual file name in {at}"))?;
        let path = format!("{at}/{name}");
        match metadata(&entry.path())? {
            Some(m) if m.is_dir() => walk(&entry.path(), &path, found)?,
            Some(m) if m.is_file() => found(&path),
            _ => {}
        }
    }
    Ok(())
}

#[derive(Clone, Serialize)]
struct Progress<'a> {
    id: &'a str,
    name: &'a str,
    stage: &'a str,
    bytes: u64,
    total: u64,
}

/// Fetches the file of `offer` to `to`. What is there already is kept, if it is the beginning of the right file.
fn fetch(offer: &Offer, to: &Path, mut tell: impl FnMut(u64) -> Result<()>) -> Result<()> {
    let mut file = fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(to)?;
    let (mut hasher, mut buffer, mut bytes) = (Sha256::new(), vec![0; 1 << 17], 0u64);
    if file.metadata()?.len() > offer.size {
        file.set_len(0)?;
    }
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
        bytes += n as u64;
    }
    if bytes < offer.size {
        let mut ask = client(12 * 3600)?.get(&offer.url);
        if bytes > 0 {
            ask = ask.header("Range", format!("bytes={bytes}-"));
        }
        let mut answer = ask.send().map_err(|_| anyhow::anyhow!("Cannot reach the repository host."))?;
        match answer.status().as_u16() {
            206 if bytes > 0 => {}
            200 => {
                // From the beginning after all.
                file.set_len(0)?;
                std::io::Seek::rewind(&mut file)?;
                (hasher, bytes) = (Sha256::new(), 0);
            }
            _ => bail!("Repository unavailable."),
        }
        let mut told = Instant::now();
        tell(bytes)?;
        loop {
            let n = answer.read(&mut buffer).map_err(|_| anyhow::anyhow!("The download broke off."))?;
            if n == 0 {
                break;
            }
            bytes += n as u64;
            ensure!(bytes <= offer.size, "The download is not the file that was offered.");
            hasher.update(&buffer[..n]);
            file.write_all(&buffer[..n])?;
            if told.elapsed() >= Duration::from_millis(300) {
                tell(bytes)?;
                told = Instant::now();
            }
        }
        file.sync_all()?;
        ensure!(bytes == offer.size, "The download broke off.");
    }
    if format!("{:x}", hasher.finalize()) != offer.sha256 {
        // Not worth going on with.
        drop(file);
        fs::remove_file(to)?;
        bail!("The download is not the file that was offered.");
    }
    Ok(())
}

fn updatable(id: &str) -> Result<&'static Known> {
    known(id).filter(|m| m.repo.is_some() && !m.own_installer).context("This mod cannot be updated here.")
}

/// What the last question for new versions found, while it is [`FRESH`]: GitHub answers only sixty an hour. Else asks.
fn offered(base: &Path, mod_: &Known, ask: impl FnOnce(&Known) -> Result<Offer>) -> Result<Offer> {
    let mut library = load(base)?;
    let own = format!("https://github.com/{}/releases/download/", mod_.repo.context("This mod has no address")?);
    let kept = library.checked.get(mod_.id).filter(|c| now().saturating_sub(c.at) < FRESH).and_then(|c| c.offer.clone());
    let offer = match kept.filter(|o| o.url.starts_with(&own)) {
        Some(offer) => offer,
        None => {
            let offer = ask(mod_)?;
            library.checked.insert(mod_.id.to_owned(), Checked { at: now(), offer: Some(offer.clone()), error: String::new() });
            save(base, &library)?;
            offer
        }
    };
    ensure!(safe_name(&offer.name) && offer.size <= MOST, "Invalid release metadata.");
    Ok(offer)
}

/// The newest file of a mod, whole and checked, into [`DOWNLOADS`]. Beside a running game too: no mod is touched.
fn download(app: &AppHandle, state: &Launcher, config: &Config, id: &str) -> Result<()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let mod_ = updatable(id)?;
    let _one = ONE.try_lock().map_err(|_| anyhow::anyhow!("Another installation or update is already in progress"))?;
    let offer = offered(&state.base, mod_, |m| newest(&client(20)?, m))?;
    let dir = runner(config)?.join(DOWNLOADS);
    create_dir(&dir)?;
    // Half a file of an older version is of no use any more.
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name != offer.name && recognised(&name).is_some_and(|(m, _)| m.id == id) && metadata(&entry.path())?.is_some_and(|m| m.is_file()) {
            fs::remove_file(entry.path())?;
        }
    }
    fetch(&offer, &dir.join(&offer.name), |bytes| {
        // Pictures come first: the rest is fetched when the game has ended.
        ensure!(!state.runner.busy(), PAUSED);
        let _ = app.emit("mod-progress", Progress { id, name: mod_.name, stage: "download", bytes, total: offer.size });
        Ok(())
    })
}

fn update(app: &AppHandle, base: &Path, config: &Config, id: &str) -> Result<String> {
    let mod_ = updatable(id)?;
    let root = runner(config)?;
    let offer = offered(base, mod_, |m| newest(&client(20)?, m))?;
    let old = installed_version(root, mod_, &load(base)?);
    let archive = root.join(DOWNLOADS).join(&offer.name);
    ensure!(metadata(&archive)?.is_some_and(|m| m.len() == offer.size), "The download broke off.");
    let tell = |stage: &str| drop(app.emit("mod-progress", Progress { id, name: mod_.name, stage, bytes: offer.size, total: offer.size }));
    tell("install");
    // (Once more: it may have lain there since the last start.)
    fetch(&offer, &archive, |_| Ok(()))?;
    let staging = root.join(STAGING);
    remove_tree(&staging)?;
    let done = unpack(root, id, Some(mod_), &archive, (&old, &offer.version));
    let _ = remove_tree(&staging);
    let files = done?;
    let _ = fs::remove_file(&archive);
    let mut library = load(base)?;
    library.installed.insert(id.to_owned(), Installed { version: offer.version.clone(), files, name: None });
    library.checked.insert(id.to_owned(), Checked { at: now(), offer: Some(offer.clone()), error: String::new() });
    note_version(root, mod_, &offer.version)?;
    save(base, &library)?;
    if id == "vise" && metadata(&root.join("vise.ini"))?.is_none() {
        settings::atomic_write(&root.join("vise.ini"), VISE_INI.as_bytes())?;
    }
    mend(base, root, MENDED)?;
    Ok(offer.version)
}

/// Real Florida's own installer writes its version into a file of its own; without it the next start would show the old one.
fn note_version(root: &Path, mod_: &Known, version: &str) -> Result<()> {
    if mod_.id == "real-florida" {
        settings::atomic_write(&root.join("real-florida-setup.json"), format!("{{\n    \"{}\":  \"{version}\"\n}}", mod_.name).as_bytes())?;
    }
    Ok(())
}

/// The mod an archive's name belongs to, and the version in it.
fn recognised(file: &str) -> Option<(&'static Known, String)> {
    KNOWN.iter().find_map(|m| {
        let (start, end) = m.asset.or(match m.id {
            "swipe" => Some(("swipe-better-relationship-beta-vise-", ".zip")),
            _ => None,
        })?;
        let version = file.strip_prefix(start)?.strip_suffix(end)?.trim_start_matches('v');
        (version.is_empty() || version_after(version, "").as_deref() == Some(version)).then(|| (m, version.to_owned()))
    })
}

/// A mod from an archive the player has.
fn install_file(base: &Path, config: &Config, path: &Path) -> Result<String> {
    let root = runner(config)?;
    let file = path.file_name().and_then(|n| n.to_str()).context("Unusual file name")?;
    let size = metadata(path)?.filter(|m| m.is_file()).context("Choose a ZIP file.")?.len();
    ensure!((1..=MOST).contains(&size), "The archive is too big");
    let mod_ = recognised(file);
    ensure!(mod_.is_some() || path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")), "Choose a ZIP file.");
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let (id, name, version) = match &mod_ {
        Some((m, version)) => (m.id.to_owned(), m.name.to_owned(), version.clone()),
        None => {
            // `Name-v1.2` or `Name_1.2`: the version is its own.
            let at = regex::Regex::new(r"[-_ ]v?(\d+(?:\.\d+)+[\w.-]*)$")?;
            let version = at.captures(stem).map(|c| c[1].to_owned()).unwrap_or_default();
            let name = at.replace(stem, "").trim().to_owned();
            ensure!(safe_name(&name), "Unusual file name");
            (format!("zip-{}", name.to_lowercase()), name, version)
        }
    };
    let staging = root.join(STAGING);
    remove_tree(&staging)?;
    let library = load(base)?;
    let old = mod_.as_ref().map_or_else(|| library.installed.get(&id).map(|i| i.version.clone()).unwrap_or_default(), |(m, _)| installed_version(root, m, &library));
    let done = unpack(root, &id, mod_.as_ref().map(|(m, _)| *m), path, (&old, &version));
    let _ = remove_tree(&staging);
    let files = done?;
    let mut library = library;
    library.installed.insert(id, Installed { version: version.clone(), files, name: mod_.is_none().then(|| name.clone()) });
    if let Some((m, _)) = &mod_ {
        note_version(root, m, &version)?;
    }
    save(base, &library)?;
    Ok(name)
}

fn go_back(base: &Path, config: &Config, id: &str) -> Result<String> {
    let root = runner(config)?;
    let old = restore(root, id)?;
    let mut library = load(base)?;
    if old.version.is_empty() {
        library.installed.remove(id);
    } else if let Some(installed) = library.installed.get_mut(id) {
        installed.version.clone_from(&old.version);
    }
    if let Some(mod_) = known(id).filter(|_| !old.version.is_empty()) {
        note_version(root, mod_, &old.version)?;
    }
    save(base, &library)?;
    Ok(old.version)
}

// --- the page ---

#[tauri::command]
pub async fn mod_library(state: State<'_, Launcher>, config: Config) -> Reply<Shelf> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        // Never in the way of an update that is running: it holds the same lock.
        let _ = change_mod(&state, || recover(&config).and_then(|()| mend(&state.base, runner(&config)?, MENDED)));
        reply(shelf(&state.base, &config, &super::list(&config)))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn check_mods(state: State<'_, Launcher>, config: Config, force: bool) -> Reply<Shelf> {
    let base = state.base.clone();
    async_runtime::spawn_blocking(move || reply(check(&base, &config, force))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn download_mod(app: AppHandle, state: State<'_, Launcher>, config: Config, id: String) -> Reply<()> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || reply(download(&app, &state, &config, &id))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn update_mod(app: AppHandle, state: State<'_, Launcher>, config: Config, id: String) -> Reply<String> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || change_mod(&state, || update(&app, &state.base, &config, &id))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn install_mod_file(state: State<'_, Launcher>, config: Config, path: PathBuf) -> Reply<String> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || change_mod(&state, || install_file(&state.base, &config, &path))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn restore_mod(state: State<'_, Launcher>, config: Config, id: String) -> Reply<String> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || change_mod(&state, || go_back(&state.base, &config, &id))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn switch_mod(state: State<'_, Launcher>, config: Config, id: String, enabled: bool) -> Reply<()> {
    change_mod(&state, || switch(&state.base, &config, &id, enabled))
}

#[tauri::command]
pub fn set_mod_auto_update(state: State<'_, Launcher>, enabled: bool) -> Reply<()> {
    change_mod(&state, || {
        let mut library = load(&state.base)?;
        library.auto = enabled;
        save(&state.base, &library)
    })
}

/// The mods of the Full Mod package are in: the next start does not ask for them again.
#[tauri::command]
pub fn full_mod_done(state: State<'_, Launcher>) -> Reply<()> {
    let mark = state.base.join(FULL_MOD);
    reply(metadata(&mark).and_then(|there| if there.is_some() { Ok(fs::remove_file(&mark)?) } else { Ok(()) }))
}

/// Opens a mod's page: one of the addresses above, nothing else.
#[tauri::command]
pub fn open_mod_page(id: String) -> Reply<()> {
    reply((|| {
        let repo = known(&id).and_then(|m| m.repo).context("This mod has no address")?;
        crate::platform::open(format!("https://github.com/{repo}").as_ref())
    })())
}

#[cfg(test)]
mod tests;
