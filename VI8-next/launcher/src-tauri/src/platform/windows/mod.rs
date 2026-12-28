pub(crate) mod lease;
pub(crate) mod instance;
pub(crate) mod shortcut;
mod desktop;
pub(crate) mod dll_search;
pub(crate) use desktop::{open, startup_error};
pub(crate) mod checks;
mod approval;
mod driver_cache;
mod dxr;
mod launch;
mod pagefile;
pub(crate) mod review;
pub(crate) use review::{apply as setup_apply, preview as setup_preview};
mod paths;
mod profile;
pub(crate) use launch::*;
pub(crate) use profile::*;
mod display;
mod hardware;
pub(crate) use display::{displays, primary_display};
pub(crate) use hardware::detect;
pub(crate) use paths::*;

use crate::config::Config;
use anyhow::Result;
use std::path::Path;
pub(crate) fn ready(_: &Path) -> Result<()> {
    Ok(())
}
pub(crate) fn accept(_: &Path, _: bool) -> Result<Config> {
    anyhow::bail!("Linux settings import is unavailable")
}
pub(crate) fn dry_check(_: Config) -> Result<String> {
    anyhow::bail!("Linux setup is unavailable")
}
pub(crate) fn install_compiler(_: bool) -> Result<String> {
    anyhow::bail!("Linux compiler setup is unavailable")
}
pub(crate) fn host_facts(_: &Path, _: &Config, facts: super::Capabilities) -> super::Capabilities {
    facts
}

/// VI8: the memory of this PC in GB (0: not known).
pub(crate) fn ram_gb() -> f64 {
    checks::ram_gb()
}

/// VI8: what the card the title would use lacks of what it needs ([`dxr::missing`]).
pub(crate) fn missing(runner: &Path) -> Option<Vec<&'static str>> {
    let card = hardware::adapters().into_iter().next()?;
    dxr::missing((card.luid.LowPart, card.luid.HighPart), dxr::agility_dir(runner).as_deref())
}
