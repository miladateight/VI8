# build.ps1 : makes darner.exe, VI8's engine, from Darner's source (GPL-3.0-or-later) with vi8.patch. The source lies in build\native\darner.
# Needs Rust (the version its rust-toolchain.toml names), Visual Studio's C++ tools and the Windows SDK.
# -Train: a build that counts what the game runs often (whoever plays it gets data-native\profile\*.profraw). -Merge FOLDER: makes native.profdata of those.
# The usual build uses native.profdata if it is there (profile-guided optimization); -Plain: without it.
param([switch]$Test, [switch]$Train, [switch]$Plain, [string]$Merge)
$ErrorActionPreference = 'Stop'
$root = Split-Path (Split-Path $PSScriptRoot); $source = "$root\build\native\darner"; $profile_ = "$root\build\native\native.profdata"; $msvc = 'x86_64-pc-windows-msvc'
if (-not (Test-Path $source)) {
    git clone --depth 1 --branch v2026.12.30.01 https://git.gtahub.st/TrustNo1/Darner $source; if ($LASTEXITCODE) { exit 1 }
    git -C $source apply --whitespace=nowarn "$PSScriptRoot\vi8.patch"; if ($LASTEXITCODE) { 'the patch does not fit'; exit 1 }
}
if (Test-Path 'D:\Works\Tools\windows\rust') { $env:RUSTUP_HOME = 'D:\Works\Tools\windows\rust\rustup'; $env:CARGO_HOME = 'D:\Works\Tools\windows\rust\cargo' }
$cargo = if ($env:CARGO_HOME) { "$env:CARGO_HOME\bin\cargo.exe" } else { 'cargo' }
$env:RUSTUP_TOOLCHAIN = "1.98.1-$msvc"; $ErrorActionPreference = 'Continue'
if ($Merge) {
    $tool = Get-ChildItem "$env:RUSTUP_HOME\toolchains\$env:RUSTUP_TOOLCHAIN\lib\rustlib\$msvc\bin\llvm-profdata.exe"
    & $tool merge -o $profile_ (Get-ChildItem "$Merge\*.profraw").FullName; if ($LASTEXITCODE) { exit 1 }
    Get-Item $profile_ | Select-Object Name, Length; exit 0
}
Set-Location "$source\native"
if ($Test) { & $cargo test --locked -p darner-pc --lib -- ring_turns unstick flipwait textures_are program:: former_name; exit $LASTEXITCODE }
# (Each kind in a folder of its own, so that none throws another's work away. `\x1f` parts the flags: the path has blanks.)
$env:CARGO_TARGET_DIR = "$source\native\target"; $flags = @()
if ($Train) { $env:DARNER_PROFILE_TRAIN = '1'; $env:CARGO_TARGET_DIR = "$root\build\native\target-train"; $flags = '-Cprofile-generate' }
elseif (-not $Plain -and (Test-Path $profile_)) { $env:CARGO_TARGET_DIR = "$root\build\native\target-pgo"; $flags = "-Cprofile-use=$profile_" }
if ($flags) { $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f }
& $cargo build --release --locked -p darner-native --target $msvc; if ($LASTEXITCODE) { exit 1 }
$env:DARNER_NATIVE_DIR = "$env:CARGO_TARGET_DIR\$msvc\release"; Remove-Item Env:CARGO_ENCODED_RUSTFLAGS -ErrorAction SilentlyContinue
$env:CARGO_TARGET_DIR = if ($flags) { "$env:CARGO_TARGET_DIR\program" } else { "$source\target" }
Set-Location $source; & $cargo build --release --locked -p darner; if ($LASTEXITCODE) { exit 1 }
Get-Item "$env:CARGO_TARGET_DIR\release\darner.exe" | Select-Object FullName, Length, LastWriteTime | Format-List; exit 0
