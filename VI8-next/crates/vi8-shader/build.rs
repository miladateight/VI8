// Shared manifest framework adapted from ka1qux / Clancy.
#[allow(dead_code)]
mod translation_format;
use std::{env, fs, path::PathBuf};
use translation_format as format;

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // Watching a nonexistent path makes Cargo rebuild on every invocation.
    // Watch its parent until the first table is generated.
    let tables = if root.join("translation").is_dir() { "translation" } else { "." };
    for input in format::INPUTS.into_iter().chain(["src", tables]) {
        println!("cargo:rerun-if-changed={input}");
    }
    let digest = format::sources_digest(&root).expect("translator sources");
    println!("cargo:rustc-env=LARP_SHADER_SOURCES_DIGEST={}", format::hex(&digest));
    let release = env::var("PROFILE").as_deref() == Ok("release")
        && env::var("TARGET").as_deref() == Ok("x86_64-pc-windows-msvc")
        && env::var_os("CARGO_FEATURE_HOST").is_some()
        && env::var_os("CARGO_FEATURE_DIAGNOSTICS").is_none();
    println!("cargo:rustc-env=LARP_SHADER_RELEASE={}", u8::from(release));
    println!("cargo:rerun-if-env-changed=LARP_SHADER_SOURCE_ONLY");
    let source_only = match env::var("LARP_SHADER_SOURCE_ONLY").as_deref() {
        Ok("1") => true,
        Ok("0") | Err(env::VarError::NotPresent) => false,
        _ => panic!("LARP_SHADER_SOURCE_ONLY must be 0 or 1"),
    };
    assert!(!source_only || release, "source-only packaging requires a release Windows host build");
    println!("cargo:rustc-env=LARP_SHADER_SOURCE_ONLY_BUILD={}", u8::from(source_only));
    println!("cargo:rustc-env=LARP_SHADER_CACHE_MODE=VODKA-SHADER-CACHE-MODE:{};",
        if source_only { "source-only" } else { "profile-table" });
    let (text, packed, ids) = if source_only {
        // An unpublished developer build must use its exact source/settings
        // cache identity, not claim an upstream corpus validated our changes.
        println!("cargo:warning=developer build explicitly uses source-only shader keys");
        Default::default()
    } else {
        format::read_directory(&root.join("translation")).unwrap_or_else(|err| {
            println!("cargo:warning=translation table unavailable ({err}), using source keys");
            Default::default()
        })
    };
    fs::write(out.join("translation-manifest.txt"), text).unwrap();
    fs::write(out.join("translation-digests.bin"), packed).unwrap();
    fs::write(out.join("translation-ids.bin"), ids).unwrap();
}
