//! Radeon cards before the RX 6000 (RX 400 and 500, Vega, RX 5000) have no mesh shaders, and most of them no waves of 32 and no
//! enhanced barriers, which VI8's core needs. For them a second build of the core lies beside it, with the emulation that Vodka
//! Legacy made for such cards (its authors: `CREDITS.md`). It is taken when the card is one of them and never otherwise.

use std::path::Path;

use crate::config::Config;

const AMD: u32 = 0x1002;
const VI8: &str = "vi8-runtime.exe";
pub(crate) const CORE: &str = "vi8-runtime-rx.exe";
pub(crate) const SHADERS: &str = "shader-replace-rx";

/// Whether a card of `vendor` that lacks `missing` (as `platform::missing` names it) is such a Radeon, and has the rest.
pub(crate) fn is_one(vendor: Option<u32>, missing: &[&str]) -> bool {
    vendor == Some(AMD) && missing.contains(&"mesh") && !["d3d12", "sm66", "binding"].iter().any(|needed| missing.contains(needed))
}

/// Whether the core for it lies beside `core`, which is VI8's own. (A core the player picked by hand stays.)
pub(crate) fn has_core(core: &Path) -> bool {
    core.file_name().is_some_and(|name| name.eq_ignore_ascii_case(VI8))
        && core.with_file_name(CORE).is_file()
        && core.with_file_name(SHADERS).is_dir()
}

/// Whether a card of `vendor` gets it at this start. (`VI8_OLD_RADEON=1`, for trials on another card: it does.)
pub(crate) fn wanted(vendor: Option<u32>, core: &Path) -> bool {
    if !has_core(core) {
        return false;
    }
    std::env::var_os("VI8_OLD_RADEON").is_some() || vendor == Some(AMD) && is_one(vendor, &crate::platform::missing(core).unwrap_or_default())
}

/// This start with that core and its shaders. The player's saved choices stay as they are.
pub(super) fn take(config: &mut Config) {
    let core = config.paths.larp_exe.clone();
    config.paths.larp_exe = core.with_file_name(CORE);
    config.paths.shader_replace = core.with_file_name(SHADERS);
    // (Its shaders are made otherwise: none of them is any use to VI8's own core, nor the other way round.)
    config.paths.cache_dir = config.paths.cache_dir.join("rx");
    // (The native engine needs mesh shaders.)
    config.launch.engine = crate::process::native::CLASSIC.into();
}

#[cfg(test)]
mod tests {
    use super::{AMD, CORE, SHADERS, has_core, is_one, take};
    use crate::config::Config;

    #[test]
    fn only_a_radeon_without_mesh_shaders_gets_it() {
        // RX 580, Vega; RX 5700 (waves of 32, no mesh shaders).
        assert!(is_one(Some(AMD), &["barriers", "wave32", "mesh", "rt"]) && is_one(Some(AMD), &["mesh", "rt"]));
        // RX 6600 lacks nothing. An RTX 3070 and a GTX 1060 are NVIDIA's.
        assert!(!is_one(Some(AMD), &[]) && !is_one(Some(AMD), &["rt"]));
        assert!(!is_one(Some(0x10de), &[]) && !is_one(Some(0x10de), &["mesh", "rt"]));
        // One too old for any core of ours, and a card nobody could ask.
        assert!(!is_one(Some(AMD), &["sm66", "mesh"]) && !is_one(None, &["mesh"]));
    }

    #[test]
    fn it_lies_beside_vi8s_core_and_a_picked_core_stays() {
        let root = tempfile::tempdir().unwrap();
        let core = root.path().join("vi8-runtime.exe");
        assert!(!has_core(&core));
        std::fs::write(root.path().join(CORE), "").unwrap();
        assert!(!has_core(&core), "its shaders are not there");
        std::fs::create_dir(root.path().join(SHADERS)).unwrap();
        assert!(has_core(&core) && !has_core(&root.path().join("mine.exe")));
        let mut config = Config::default();
        config.paths.larp_exe = core;
        let cache = root.path().join("cache");
        config.paths.cache_dir = cache.clone();
        take(&mut config);
        assert_eq!(config.paths.larp_exe, root.path().join(CORE));
        assert_eq!(config.paths.shader_replace, root.path().join(SHADERS));
        assert_eq!(config.launch.engine, "classic");
        assert_eq!(config.paths.cache_dir, cache.join("rx"));
    }
}
