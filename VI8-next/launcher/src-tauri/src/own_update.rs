//! VI8: new versions from VI8's own releases on GitHub (upstream's `updater.rs` knows only VODKA's server and would put VODKA in
//! VI8's place). The page asks for the newest release; on the player's word its setup is fetched, checked against the release's
//! SHA256SUMS.txt, and started for this folder with `/S /UPDATE`. The setup waits until the launcher is closed, puts the new
//! files in and opens the launcher again. Settings, saves, caches and runtimes are not among its files.

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use reqwest::{Url, blocking::{Client, Response}, redirect::Policy};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};

use crate::updater::{UpdateInfo, UpdateProgress, compare_versions, is_newer};

const API: &str = "https://api.github.com/repos/miladateight/VI8/releases";
const PAGE: &str = "https://github.com/miladateight/VI8/releases";
const SUMS: &str = "SHA256SUMS.txt";
const VERSION: &str = include_str!("../../../VI8-VERSION");
/// The first setup that knows `/UPDATE`.
const FIRST: &str = "0.0.22";
const MOST: u64 = 256 << 20;

fn current() -> &'static str {
    VERSION.trim()
}

fn setup_name(version: &str) -> String {
    format!("VI8-{version}-Setup.exe")
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    name: Option<String>,
    body: Option<String>,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
}

/// What a release offers. Its links have to be the ones that belong to its tag.
fn offer(release: Release) -> Result<UpdateInfo> {
    let version = release.tag_name.strip_prefix('v').unwrap_or_default().to_owned();
    ensure!(
        !release.draft && !release.prerelease && version.split('.').count() == 3
            && version.split('.').all(|n| !n.is_empty() && n.len() < 6 && n.bytes().all(|b| b.is_ascii_digit())),
        "Expected a stable release"
    );
    let asset = |name: &str| {
        let asset = release.assets.iter().find(|a| a.name == name).with_context(|| format!("v{version} is missing {name}"))?;
        let own = format!("{PAGE}/download/v{version}/{name}");
        ensure!(asset.browser_download_url == own && (1..=MOST).contains(&asset.size), "Unexpected {name} for v{version}");
        Ok((own, asset.size))
    };
    let (setup, size) = asset(&setup_name(&version))?;
    let (sums, _) = asset(SUMS)?;
    Ok(UpdateInfo {
        current_version: current().to_owned(),
        update_available: is_newer(current(), &version),
        release_name: release.name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| format!("VI8 {version}")),
        release_url: format!("{PAGE}/tag/v{version}"),
        notes: release.body.unwrap_or_default(),
        asset_url: Some(setup),
        asset_size: Some(size),
        checksums_url: Some(sums),
        source: "github.com".to_owned(),
        latest_version: version,
    })
}

/// GitHub hands a release's files to a host of its own; nothing else may answer.
pub(crate) fn may_redirect(from: &[Url], to: &Url) -> bool {
    from.len() == 1
        && from[0].as_str().starts_with(PAGE)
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
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(timeout))
        .user_agent("VI8-Launcher")
        .build()
        .context("Creating HTTP client for updater")
}

fn get(client: &Client, url: &str) -> Result<Response> {
    let response = client.get(url).send().context("Checking github.com for releases")?;
    ensure!(response.status().is_success(), "github.com returned HTTP {}", response.status().as_u16());
    Ok(response)
}

fn text(response: Response, most: u64) -> Result<String> {
    let mut text = String::new();
    response.take(most + 1).read_to_string(&mut text)?;
    ensure!(text.len() as u64 <= most, "Release response exceeds size limit");
    Ok(text)
}

fn release(which: &str) -> Result<UpdateInfo> {
    let answer = text(get(&client(20)?, &format!("{API}/{which}"))?, 8 << 20)?;
    offer(serde_json::from_str(&answer).context("Parsing github.com release metadata")?)
}

pub fn check() -> Result<UpdateInfo> {
    release("latest")
}

/// Older versions whose setup can be used in the same way.
pub fn previous() -> Result<Vec<UpdateInfo>> {
    let answer = text(get(&client(20)?, &format!("{API}?per_page=50"))?, 8 << 20)?;
    let all: Vec<Release> = serde_json::from_str(&answer).context("Parsing github.com release metadata")?;
    let mut offers: Vec<_> = all.into_iter().filter_map(|release| offer(release).ok()).collect();
    offers.retain(|o| compare_versions(&o.latest_version, current()).is_some_and(|c| c.is_lt()) && !is_newer(&o.latest_version, FIRST));
    offers.sort_by(|a, b| compare_versions(&b.latest_version, &a.latest_version).unwrap_or(std::cmp::Ordering::Equal));
    Ok(offers)
}

/// The sum of `name` in a list as `sha256sum` writes it.
fn sum_of(list: &str, name: &str) -> Option<String> {
    list.lines().find_map(|line| {
        let (sum, file) = line.trim().split_once(char::is_whitespace)?;
        (file.trim_start().trim_start_matches('*') == name && sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| sum.to_ascii_lowercase())
    })
}

fn folder() -> PathBuf {
    std::env::temp_dir().join("VI8-update")
}

/// The setup of an update that is done, at the start after it.
pub fn clean_up() {
    let _ = fs::remove_dir_all(folder());
}

/// Fetches the setup of `tag` (none: the newest), checks it, starts it and closes the launcher.
pub fn install(app: &AppHandle, core: &Path, tag: Option<&str>) -> Result<UpdateInfo> {
    let _transaction = crate::updater::begin_file_transaction()?;
    let tell = |stage: &str, message: String, bytes, total| {
        let _ = app.emit("update-progress", UpdateProgress { stage: stage.to_owned(), message, bytes, total });
    };
    let here = std::env::current_exe()?.parent().context("Missing launcher folder")?.to_owned();
    let same = |a: &Path, b: &Path| fs::canonicalize(a).ok().zip(fs::canonicalize(b).ok()).is_some_and(|(a, b)| a == b);
    ensure!(
        core.file_name().is_some_and(|name| name.eq_ignore_ascii_case("vi8-runtime.exe")) && core.parent().is_some_and(|dir| same(dir, &here)),
        "The chosen core lies outside the launcher's folder. Choose the one beside VI8.exe before updating."
    );
    let info = match tag {
        Some(tag) => previous()?
            .into_iter()
            .find(|o| format!("v{}", o.latest_version) == tag)
            .context("Choose an older release from the list")?,
        None => check()?,
    };
    ensure!(tag.is_some() || info.update_available, "No newer release is available");
    let version = &info.latest_version;
    let (url, sums) = (info.asset_url.as_deref().context("Missing setup")?, info.checksums_url.as_deref().context("Missing checksums")?);
    let web = client(1800)?;
    tell("checking", format!("Fetching checksums for v{version}…"), 0, info.asset_size);
    let expected = sum_of(&text(get(&web, sums)?, 64 << 10)?, &setup_name(version))
        .with_context(|| format!("{SUMS} did not contain a SHA-256 entry for {}", setup_name(version)))?;

    clean_up();
    fs::create_dir(folder()).context("Creating temporary download file")?;
    let path = folder().join(setup_name(version));
    let mut file = fs::File::create_new(&path).context("Creating temporary download file")?;
    let mut answer = get(&web, url)?;
    let (mut hasher, mut buffer, mut bytes, mut told) = (Sha256::new(), vec![0; 1 << 16], 0u64, Instant::now());
    let message = || format!("Downloading VODKA v{version}…");
    tell("downloading", message(), 0, info.asset_size);
    loop {
        let n = answer.read(&mut buffer).context("Reading update archive")?;
        if n == 0 {
            break;
        }
        bytes += n as u64;
        ensure!(bytes <= MOST, "Update archive exceeded size limit");
        hasher.update(&buffer[..n]);
        file.write_all(&buffer[..n]).context("Writing update archive")?;
        if told.elapsed() >= Duration::from_millis(100) {
            tell("downloading", message(), bytes, info.asset_size);
            told = Instant::now();
        }
    }
    file.sync_all().context("Flushing update archive")?;
    drop(file);
    tell("verifying", "Verifying SHA-256 checksum…".into(), bytes, info.asset_size);
    let sum = format!("{:x}", hasher.finalize());
    ensure!(info.asset_size == Some(bytes) && sum == expected, "SHA-256 mismatch for {}: expected {expected}, got {sum}", setup_name(version));

    tell("restarting", format!("Installed v{version} - restarting VODKA..."), bytes, info.asset_size);
    start(&path, &here)?;
    let app = app.clone();
    // (After the page has its answer; the setup waits for the launcher's end.)
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        app.exit(0);
    });
    Ok(info)
}

#[cfg(windows)]
fn start(setup: &Path, folder: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let folder = folder.to_str().context("Unusual launcher folder")?;
    // NSIS takes the folder as the rest of the line, without quotes.
    std::process::Command::new(setup)
        .raw_arg(format!("/S /UPDATE /D={}", folder.trim_start_matches(r"\\?\")))
        .current_dir(std::env::temp_dir())
        .spawn()
        .context("Starting the setup")?;
    Ok(())
}

#[cfg(not(windows))]
fn start(_: &Path, _: &Path) -> Result<()> {
    anyhow::bail!("Use the manual Linux release archive")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(tag: &str, url: &str) -> Release {
        let version = tag.trim_start_matches('v');
        let asset = |name: String| Asset { browser_download_url: format!("{url}/download/{tag}/{name}"), name, size: 5 };
        Release {
            tag_name: tag.into(), draft: false, prerelease: false, name: None, body: None,
            assets: vec![asset(setup_name(version)), asset(SUMS.into())],
        }
    }

    #[test]
    fn only_a_release_of_ours_is_an_offer() {
        let info = offer(made("v99.0.1", PAGE)).unwrap();
        assert!(info.update_available && info.latest_version == "99.0.1" && info.current_version == current());
        assert!(!offer(made("v0.0.1", PAGE)).unwrap().update_available);
        assert!(!offer(made(&format!("v{}", current()), PAGE)).unwrap().update_available);
        for tag in ["99.0.1", "v99.0", "v99.0.1-beta", "v99.0.x", "v../../a"] {
            assert!(offer(made(tag, PAGE)).is_err(), "{tag}");
        }
        assert!(offer(made("v99.0.1", "https://github.com/other/VI8/releases")).is_err());
        assert!(offer(Release { prerelease: true, ..made("v99.0.1", PAGE) }).is_err());
        assert!(offer(Release { assets: vec![], ..made("v99.0.1", PAGE) }).is_err());
    }

    #[test]
    fn files_come_from_github_alone() {
        let url = |s: &str| Url::parse(s).unwrap();
        let from = [url(&format!("{PAGE}/download/v1.0.0/{SUMS}"))];
        assert!(may_redirect(&from, &url("https://release-assets.githubusercontent.com/a?b=c")));
        for bad in ["http://release-assets.githubusercontent.com/a", "https://githubusercontent.com.evil.org/a", "https://evil.org/a", "https://a@x.githubusercontent.com/a"] {
            assert!(!may_redirect(&from, &url(bad)), "{bad}");
        }
        assert!(!may_redirect(&[url(API)], &url("https://release-assets.githubusercontent.com/a")));
        assert!(!may_redirect(&[from[0].clone(), from[0].clone()], &url("https://release-assets.githubusercontent.com/a")));
    }

    #[test]
    fn the_sum_belongs_to_the_named_file() {
        let sum = "AB".repeat(32);
        let list = format!("{}  VI8-1.0.0-portable.zip\n{sum}  VI8-1.0.0-Setup.exe\n", "0".repeat(64));
        assert_eq!(sum_of(&list, "VI8-1.0.0-Setup.exe"), Some(sum.to_lowercase()));
        assert_eq!(sum_of(&list, "VI8-1.0.1-Setup.exe"), None);
        assert_eq!(sum_of("abc  VI8-1.0.0-Setup.exe", "VI8-1.0.0-Setup.exe"), None);
    }

    /// Asks GitHub: `cargo test -- --ignored the_newest_release`.
    #[test]
    #[ignore = "needs the network"]
    fn the_newest_release_can_be_read() {
        let info = check().unwrap();
        println!("{} of {:?} bytes; older: {:?}", info.latest_version, info.asset_size, previous().unwrap().len());
        let sums = text(get(&client(20).unwrap(), info.checksums_url.as_deref().unwrap()).unwrap(), 64 << 10).unwrap();
        assert!(sum_of(&sums, &setup_name(&info.latest_version)).is_some());
    }
}
