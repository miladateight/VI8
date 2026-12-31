use super::*;
use std::io::Cursor;

struct Place {
    _temp: tempfile::TempDir,
    root: PathBuf,
    config: Config,
}

fn a_place() -> Place {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("runner");
    let mut config = Config::default();
    config.paths.larp_exe = root.join("vi8-runtime.exe");
    fs::create_dir_all(root.join("mods")).unwrap();
    fs::write(&config.paths.larp_exe, []).unwrap();
    fs::write(root.join("vise_core.dll"), "old core").unwrap();
    Place { _temp: temp, root, config }
}

impl Place {
    fn put(&self, path: &str, text: &str) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn at(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.root.join(path)).ok()
    }
    fn zip(&self, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (path, text) in files {
            zip.start_file(*path, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        let path = self.root.parent().unwrap().join(name);
        fs::write(&path, zip.finish().unwrap().into_inner()).unwrap();
        path
    }
    fn install(&self, zip: &Path) -> Result<String> {
        install_file(&self.root, &self.config, zip)
    }
    fn cards(&self) -> Vec<Card> {
        shelf(&self.root, &self.config, &crate::mods::list(&self.config)).unwrap().cards
    }
    fn card(&self, id: &str) -> Card {
        self.cards().into_iter().find(|c| c.id == id).unwrap_or_else(|| panic!("no {id}"))
    }
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

fn to(moves: Vec<Move>) -> Vec<String> {
    moves.into_iter().map(|m| m.to).collect()
}

#[test]
fn every_known_mod_is_whole() {
    let mut ids = BTreeSet::new();
    for m in KNOWN {
        assert!(ids.insert(m.id) && safe_name(m.id) && !m.name.is_empty() && !m.about.is_empty() && !m.items.is_empty(), "{}", m.id);
        assert!(m.repo.is_none() || m.asset.is_some() && (m.own_installer || !m.map.is_empty()), "{}", m.id);
        for (from, target) in m.map {
            assert_eq!(from.ends_with('/'), target.ends_with('/'), "{}: {from}", m.id);
            assert!(m.id == "vise" || ["mods/", "plugins/", "scripts/"].iter().any(|top| target.starts_with(top)), "{}: {target}", m.id);
        }
    }
}

#[test]
fn an_archive_goes_where_its_map_says_and_nowhere_else() {
    let vise = plan(&names(&["VISE-1/", "VISE-1/vise_core.dll", "VISE-1/Install.cmd", "VISE-1/plugins/vise-vfs.asi", "VISE-1/vise.ini"]), known("vise")).unwrap();
    assert_eq!(to(vise), ["vise_core.dll", "plugins/vise-vfs.asi"], "one folder around it all, no installer and no settings");
    assert_eq!(to(plan(&names(&["LICENSE", "NativeQuit.asi", "NativeQuit.ini"]), known("native-quit")).unwrap()), ["plugins/NativeQuit.asi", "plugins/NativeQuit.ini"]);
    assert_eq!(to(plan(&names(&["bin/scripts/lib/a.luau", "README.md"]), None).unwrap()), ["scripts/lib/a.luau"]);
    for bad in [&["readme.txt"][..], &["plugins/../../a.asi"], &["plugins/a.asi", "plugins/A.ASI"], &["mods/kernel32.dll"], &["plugins/setup.exe"], &["mods/c:/a.dll"]] {
        assert!(plan(&names(bad), None).is_err(), "{bad:?}");
    }
    assert!(plan(&names(&["mod/mandy-voice.asi"]), known("mandy-voice")).is_err());
}

#[test]
fn an_update_keeps_settings_and_can_be_taken_back() {
    let p = a_place();
    p.put("plugins/NativeQuit.asi", "one");
    p.put("plugins/NativeQuit.ini", "mine");
    let zip = p.zip("NativeQuit-v2.0.0.zip", &[("LICENSE", ""), ("NativeQuit.asi", "two"), ("NativeQuit.ini", "theirs")]);
    assert_eq!(p.install(&zip).unwrap(), "Native Quit");
    assert_eq!((p.at("plugins/NativeQuit.asi").as_deref(), p.at("plugins/NativeQuit.ini").as_deref()), (Some("two"), Some("mine")));
    assert_eq!(p.card("native-quit").version, "2.0.0");
    let zip = p.zip("NativeQuit-v2.1.0.zip", &[("NativeQuit.asi", "three")]);
    p.install(&zip).unwrap();
    assert_eq!((p.card("native-quit").version.as_str(), p.card("native-quit").before.as_str()), ("2.1.0", "2.0.0"));
    assert_eq!(go_back(&p.root, &p.config, "native-quit").unwrap(), "2.0.0");
    assert_eq!((p.at("plugins/NativeQuit.asi").as_deref(), p.card("native-quit").version.as_str()), (Some("two"), "2.0.0"));
    assert!(go_back(&p.root, &p.config, "native-quit").is_err(), "one version back, not two");
    assert!(!p.root.join(STAGING).exists());
}

#[test]
fn what_is_off_stays_off() {
    let p = a_place();
    p.put("plugins/.disabled/NativeQuit.asi", "one");
    p.put("mods/vicex.dll.disabled", "one");
    p.put("mods_off/stream/real-roads/a.ydr", "one");
    p.install(&p.zip("NativeQuit-v2.0.0.zip", &[("NativeQuit.asi", "two")])).unwrap();
    p.install(&p.zip("ViceX-3.0.0.zip", &[("mods/vicex.dll", "two"), ("mods/vicex/build.json", "{\"product\":\"larp\",\"version\":\"3.0.0\"}")])).unwrap();
    p.install(&p.zip("Real-Florida-Overhaul-v4.0.0.zip", &[("bin/mods/stream/real-roads/a.ydr", "two"), ("bin/mods/stream/real-roads/b.ydr", "new")])).unwrap();
    assert_eq!(p.at("plugins/.disabled/NativeQuit.asi").as_deref(), Some("two"));
    assert_eq!(p.at("mods/vicex.dll.disabled").as_deref(), Some("two"));
    assert_eq!((p.at("mods_off/stream/real-roads/a.ydr").as_deref(), p.at("mods_off/stream/real-roads/b.ydr").as_deref()), (Some("two"), Some("new")));
    assert!(!p.root.join("plugins/NativeQuit.asi").exists() && !p.root.join("mods/vicex.dll").exists() && !p.root.join("mods/stream").exists());
    assert_eq!((p.card("vicex").version.as_str(), p.card("vicex").enabled), ("3.0.0", false));
    let zip = p.zip("ModmeeCharacterEditor-0.43.8-Universal.zip", &[("payload/editor/plugins/modmee.asi", "a"), ("payload/editor/plugins/modmee_core/modmee_garment.exe", "b"), ("Install Modmee.exe", "c")]);
    p.install(&zip).unwrap();
    assert!(p.at("plugins/modmee_core/modmee_garment.exe").is_some() && !p.root.join("Install Modmee.exe").exists());
}

#[test]
fn a_pack_loses_what_its_new_version_no_longer_has() {
    let p = a_place();
    p.put("mods/stream/real-roads/old.ydr", "old");
    p.put("mods/stream/addon/of-another-mod.ydr", "keep");
    p.install(&p.zip("Real-Florida-Overhaul-v4.0.0.zip", &[("bin/mods/stream/real-roads/new.ydr", "new"), ("bin/mods/stream/addon/a.ydr", "a")])).unwrap();
    assert!(p.at("mods/stream/real-roads/old.ydr").is_none());
    assert_eq!(p.at("mods/stream/addon/of-another-mod.ydr").as_deref(), Some("keep"));
    assert_eq!(p.card("real-florida").version, "4.0.0");
    go_back(&p.root, &p.config, "real-florida").unwrap();
    assert_eq!(p.at("mods/stream/real-roads/old.ydr").as_deref(), Some("old"));
    assert!(p.at("mods/stream/real-roads/new.ydr").is_none() && p.at("mods/stream/addon/a.ydr").is_none());
}

#[test]
fn a_broken_off_update_is_taken_back_at_the_next_start() {
    let p = a_place();
    p.put("mods/a.dll", "new already");
    p.put("mods/b.dll", "old still");
    p.put("mods/c.dll", "new and not there before");
    p.put("mods_backup/x/files/mods/a.dll", "old");
    let note = Manifest { version: "1".into(), after: "2".into(), pending: true, files: vec![("mods/a.dll".into(), true), ("mods/b.dll".into(), true), ("mods/c.dll".into(), false)] };
    p.put("mods_backup/x/manifest.json", &serde_json::to_string(&note).unwrap());
    p.put("mods_new/files/mods/b.dll", "new");
    recover(&p.config).unwrap();
    assert_eq!((p.at("mods/a.dll").as_deref(), p.at("mods/b.dll").as_deref(), p.at("mods/c.dll")), (Some("old"), Some("old still"), None));
    assert!(!p.root.join(STAGING).exists() && !p.root.join("mods_backup/x").exists());
}

#[test]
fn a_file_that_cannot_be_replaced_leaves_everything_as_it_was() {
    let p = a_place();
    p.put("mods/vicex.dll", "one");
    p.put("mods/vicex/build.json", "{\"product\":\"larp\",\"version\":\"2.2.1\"}");
    assert_eq!(p.card("vicex").version, "2.2.1", "from its own file");
    p.put("mods/vicex/lang", "a file where the new version has a folder");
    let zip = p.zip("ViceX-3.0.0.zip", &[("mods/vicex.dll", "two"), ("mods/vicex/lang/de.txt", "x")]);
    assert!(p.install(&zip).is_err());
    assert_eq!((p.at("mods/vicex.dll").as_deref(), p.at("mods/vicex/lang").as_deref()), (Some("one"), Some("a file where the new version has a folder")));
    assert!(!p.root.join(STAGING).exists());
}

#[test]
fn an_unknown_archive_becomes_a_card_of_its_own_with_one_switch() {
    let p = a_place();
    let zip = p.zip("My Mod-v1.2.zip", &[("plugins/my.asi", "a"), ("scripts/my.luau", "b"), ("scripts/lib/my_lib.luau", "c"), ("readme.txt", "")]);
    assert_eq!(p.install(&zip).unwrap(), "My Mod");
    let card = p.card("zip-my mod");
    assert_eq!((card.name.as_str(), card.version.as_str(), card.items.len(), card.enabled), ("My Mod", "1.2", 2, true));
    switch(&p.root, &p.config, "zip-my mod", false).unwrap();
    assert!(!p.card("zip-my mod").enabled && p.root.join("scripts/.disabled/my.luau").exists());
    p.install(&p.zip("My Mod-v1.3.zip", &[("plugins/my.asi", "aa")])).unwrap();
    assert_eq!(p.at("plugins/.disabled/my.asi").as_deref(), Some("aa"));
}

#[test]
fn files_of_one_mod_are_one_card() {
    let p = a_place();
    for path in ["plugins/swipe-partner.asi", "plugins/swipe-screen.asi", "mods/stream/real-roads/a", "scripts/real_apps_vi.luau", "scripts/other.luau", "mods/odd.dll"] {
        p.put(path, "x");
    }
    p.put("scripts/swipe.luau", "--!nonstrict\n-- Swipe - Better Relationship 1.5.4-beta, by Luskinha.");
    let cards = p.cards();
    let ids: Vec<&str> = cards.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["vise", "swipe", "real-florida"], "the rest shows as the files they are");
    assert_eq!((p.card("swipe").items.len(), p.card("swipe").version.as_str()), (3, "1.5.4-beta"));
    assert_eq!(p.card("real-florida").items.len(), 2);
}

#[test]
fn only_the_makers_own_file_with_a_checksum_is_an_offer() {
    let mod_ = known("vicex").unwrap();
    let release = |tag: &str, name: &str, url: &str, digest: Option<&str>| Release {
        tag_name: tag.into(), draft: false, prerelease: false,
        assets: vec![Asset { name: name.into(), size: 5, digest: digest.map(str::to_owned), browser_download_url: format!("{url}/{tag}/{name}") }],
    };
    let own = "https://github.com/DracoZs/ViceX/releases/download";
    let sum = format!("sha256:{}", "AB".repeat(32));
    let good = offer(mod_, release("v3.0.1", "ViceX-3.0.1.zip", own, Some(&sum))).unwrap();
    assert_eq!((good.version.as_str(), good.sha256), ("3.0.1", "ab".repeat(32)));
    assert!(offer(mod_, release("v3.0.1", "ViceX-3.0.1.zip", own, None)).is_err(), "no checksum");
    assert!(offer(mod_, release("v3.0.1", "ViceX-3.0.1.zip", own, Some("sha256:12"))).is_err());
    assert!(offer(mod_, release("v3.0.1", "ViceX-3.0.1.zip", "https://github.com/other/ViceX/releases/download", Some(&sum))).is_err());
    assert!(offer(mod_, release("v3.0.1", "Other-3.0.1.zip", own, Some(&sum))).is_err());
    assert!(offer(mod_, release("../../a", "ViceX-3.0.1.zip", own, Some(&sum))).is_err());
    assert!(offer(mod_, Release { prerelease: true, ..release("v3.0.1", "ViceX-3.0.1.zip", own, Some(&sum)) }).is_err());
}

#[test]
fn files_come_from_github_alone() {
    let url = |s: &str| Url::parse(s).unwrap();
    let from = [url("https://github.com/a/b/releases/download/v1/x.zip")];
    assert!(may_redirect(&from, &url("https://release-assets.githubusercontent.com/a?b=c")));
    for bad in ["http://release-assets.githubusercontent.com/a", "https://evil.org/a", "https://githubusercontent.com.evil.org/a"] {
        assert!(!may_redirect(&from, &url(bad)), "{bad}");
    }
    assert!(!may_redirect(&[url("https://api.github.com/x")], &url("https://release-assets.githubusercontent.com/a")));
}

#[test]
fn versions_are_read_and_compared() {
    assert_eq!(version_after("{\"version\":\"2.2.1\"}", "\"version\":\"").as_deref(), Some("2.2.1"));
    assert_eq!(version_after("Better Relationship 1.5.4-beta, by", "Better Relationship ").as_deref(), Some("1.5.4-beta"));
    assert_eq!(version_after("version: none", "version: "), None);
    assert_eq!((newer("2.2.1", "2.2.2"), newer("2.2.2", "2.2.2"), newer("", "2.2.2")), (Some(true), Some(false), None));
    let named = |file: &str| recognised(file).map(|(m, version)| (m.id, version));
    assert_eq!(named("ModmeeCharacterEditor-0.43.8-Universal.zip"), Some(("modmee", "0.43.8".into())));
    assert_eq!(named("swipe-better-relationship-beta-vise-v1.5.4-beta.zip"), Some(("swipe", "1.5.4-beta".into())));
    assert_eq!(named("VISE-Runner-Bundle-1.2.2-windows-x64.zip"), Some(("vise", "1.2.2".into())));
    assert_eq!(named("ViceX-evil.exe.zip"), None);
}

/// Asks GitHub: `cargo test -- --ignored every_address_answers`.
#[test]
#[ignore = "needs the network"]
fn every_address_answers() {
    let web = client(20).unwrap();
    for m in KNOWN.iter().filter(|m| m.repo.is_some()) {
        let offer = newest(&web, m).unwrap_or_else(|e| panic!("{}: {e:#}", m.id));
        println!("{} {} {} {}", m.id, offer.version, offer.name, offer.size);
    }
}

#[test]
fn a_whole_download_is_not_fetched_again_and_a_wrong_one_goes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.zip");
    let offer = |text: &str| Offer {
        version: "1".into(), name: "a.zip".into(), url: "https://github.com/a/b/none".into(), size: 5, sha256: format!("{:x}", Sha256::digest(text)),
    };
    fs::write(&path, "right").unwrap();
    fetch(&offer("right"), &path, |_| bail!("asked the network")).unwrap();
    assert!(fetch(&offer("wrong"), &path, |_| bail!("asked the network")).unwrap_err().to_string().contains("not the file"));
    assert!(!path.exists(), "the next try begins anew");
}

/// Fetches a small file in two parts: `cargo test -- --ignored a_download_goes_on`.
#[test]
#[ignore = "needs the network"]
fn a_download_goes_on_where_it_broke_off() {
    let dir = tempfile::tempdir().unwrap();
    let offer = newest(&client(20).unwrap(), known("native-quit").unwrap()).unwrap();
    let path = dir.path().join(&offer.name);
    fetch(&offer, &path, |_| Ok(())).unwrap();
    let whole = fs::read(&path).unwrap();
    fs::write(&path, &whole[..whole.len() / 3]).unwrap();
    let mut first = None;
    fetch(&offer, &path, |bytes| { first.get_or_insert(bytes); Ok(()) }).unwrap();
    assert_eq!((fs::read(&path).unwrap() == whole, first), (true, Some(whole.len() as u64 / 3)));
}

#[test]
fn github_is_asked_once_for_a_check_a_download_and_an_update() {
    let p = a_place();
    let mod_ = known("vicex").unwrap();
    let made = |version: &str, repo: &str| Offer {
        version: version.into(), name: format!("ViceX-{version}.zip"), size: 5, sha256: "ab".repeat(32),
        url: format!("https://github.com/{repo}/releases/download/v{version}/ViceX-{version}.zip"),
    };
    assert_eq!(offered(&p.root, mod_, |_| Ok(made("3.0.0", "DracoZs/ViceX"))).unwrap().version, "3.0.0");
    assert_eq!(offered(&p.root, mod_, |_| bail!("asked again")).unwrap().version, "3.0.0");
    let mut library = load(&p.root).unwrap();
    library.checked.get_mut("vicex").unwrap().at -= FRESH + 1;
    save(&p.root, &library).unwrap();
    assert_eq!(offered(&p.root, mod_, |_| Ok(made("3.0.1", "DracoZs/ViceX"))).unwrap().version, "3.0.1", "too old by now");
    // A changed file does not lead elsewhere.
    library.checked.insert("vicex".into(), Checked { at: now(), offer: Some(made("9.9.9", "other/ViceX")), error: String::new() });
    save(&p.root, &library).unwrap();
    assert!(offered(&p.root, mod_, |_| bail!("asked again")).is_err());
}

#[test]
fn the_full_mod_starts_with_what_the_others_need_and_can_be_fetched() {
    let full: Vec<_> = KNOWN.iter().filter(|m| m.full).collect();
    assert_eq!(full[0].id, "vise");
    assert_eq!(full.last().unwrap().id, "real-florida", "the big one last");
    for m in &full {
        assert!(m.repo.is_some() && m.asset.is_some() && !m.own_installer && !m.author.is_empty(), "{}", m.id);
    }
    let place = a_place();
    let look = || shelf(&place.root, &place.config, &crate::mods::list(&place.config)).unwrap();
    assert!(!look().full_wanted && look().full.iter().all(|p| !p.installed || p.id == "vise"));
    place.put(FULL_MOD, "");
    place.put("mods/vicex.dll", "x");
    assert!(look().full_wanted && look().full.iter().any(|p| p.id == "vicex" && p.installed));
}

#[test]
fn only_the_makers_faulty_file_gives_way_to_the_mended_one() {
    let place = a_place();
    let list = [Mended { file: "plugins/m/core.dll", makers: "2689367b205c16ce32ed4200942b8b8b1e262dfc70d9bc9fbc77c49699a4f1df", ours: "fixes/core.dll" }];
    let mend = || mend(&place.root, &place.root, &list).unwrap();
    mend();
    place.put("plugins/m/core.dll", "ok");
    mend();
    assert_eq!(place.at("plugins/m/core.dll").as_deref(), Some("ok"), "no mended file beside VI8");
    place.put("fixes/core.dll", "mended");
    mend();
    assert_eq!(place.at("plugins/m/core.dll").as_deref(), Some("mended"));
    place.put("plugins/m/core.dll", "newer");
    mend();
    assert_eq!(place.at("plugins/m/core.dll").as_deref(), Some("newer"));
}
