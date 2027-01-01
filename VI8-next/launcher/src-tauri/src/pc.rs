//! VI8: what the launcher shows of this PC, and what its tuning (`src/tune.ts`) has to know beside the card's name:
//! the processor, the memory, and which of the things the title cannot do without the card lacks.

use std::path::PathBuf;

use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PcFacts {
    /// As the processor names itself.
    pub cpu: Option<String>,
    pub threads: usize,
    pub ram_gb: f64,
    /// What the card or its driver lacks (`platform::missing`); none if it could not be asked.
    pub missing: Option<Vec<&'static str>>,
    /// A Radeon before the RX 6000, and the core for those is there (`process::old_radeon`): what it lacks does not stop the game.
    pub old_radeon: bool,
}

#[tauri::command]
pub async fn pc_facts(larp_exe: PathBuf) -> Result<PcFacts, String> {
    tauri::async_runtime::spawn_blocking(move || PcFacts {
        cpu: cpu_name(),
        threads: std::thread::available_parallelism().map_or(1, usize::from),
        ram_gb: crate::platform::ram_gb(),
        missing: crate::platform::missing(&larp_exe),
        old_radeon: crate::process::old_radeon::wanted(crate::hardware::detect().vendor_id, &larp_exe),
    })
    .await
    .map_err(|error| error.to_string())
}

#[cfg(target_arch = "x86_64")]
fn cpu_name() -> Option<String> {
    use std::arch::x86_64::__cpuid;
    // (Every processor of 64 bits has CPUID; the first leaf tells whether it has a name.)
    if __cpuid(0x8000_0000).eax < 0x8000_0004 {
        return None;
    }
    let bytes: Vec<u8> = (0x8000_0002u32..=0x8000_0004)
        .map(|leaf| __cpuid(leaf))
        .flat_map(|r| [r.eax, r.ebx, r.ecx, r.edx])
        .flat_map(u32::to_le_bytes)
        .take_while(|&b| b != 0)
        .collect();
    let name = String::from_utf8_lossy(&bytes).split_whitespace().collect::<Vec<_>>().join(" ");
    (!name.is_empty()).then_some(name)
}

#[cfg(not(target_arch = "x86_64"))]
fn cpu_name() -> Option<String> {
    None
}

#[cfg(all(test, windows, target_arch = "x86_64"))]
#[test]
fn this_pc_has_a_name_memory_and_an_answer_about_its_card() {
    let name = cpu_name().unwrap();
    assert!(name.len() > 5 && !name.contains("  ") && !name.contains('\0'), "{name}");
    assert!(crate::platform::ram_gb() > 1.0);
    // (A build server without a card gives none; a card that runs the title lacks nothing.)
    println!("{name}, {:.1} GB, lacks {:?}", crate::platform::ram_gb(), crate::platform::missing(std::path::Path::new("vi8-runtime.exe")));
}
