# build.ps1 : makes darner.exe, VI8's second engine, from Darner's source (GPL-3.0-or-later) with vi8.patch. The source lies in build\native\darner.
# Needs Rust (the version its rust-toolchain.toml names), Visual Studio's C++ tools and the Windows SDK.
param([switch]$Test)
$ErrorActionPreference = 'Stop'
$root = Split-Path (Split-Path $PSScriptRoot); $source = "$root\build\native\darner"
if (-not (Test-Path $source)) {
    git clone --depth 1 --branch v2026.12.30.01 https://git.gtahub.st/TrustNo1/Darner $source; if ($LASTEXITCODE) { exit 1 }
    git -C $source apply --whitespace=nowarn "$PSScriptRoot\vi8.patch"; if ($LASTEXITCODE) { 'the patch does not fit'; exit 1 }
}
if (Test-Path 'D:\Works\Tools\windows\rust') { $env:RUSTUP_HOME = 'D:\Works\Tools\windows\rust\rustup'; $env:CARGO_HOME = 'D:\Works\Tools\windows\rust\cargo' }
$cargo = if ($env:CARGO_HOME) { "$env:CARGO_HOME\bin\cargo.exe" } else { 'cargo' }
$env:RUSTUP_TOOLCHAIN = '1.98.1-x86_64-pc-windows-msvc'; $ErrorActionPreference = 'Continue'
Set-Location "$source\native"
if ($Test) { & $cargo test --locked -p darner-pc --lib -- unstick; exit $LASTEXITCODE }
& $cargo build --release --locked -p darner-native --target x86_64-pc-windows-msvc; if ($LASTEXITCODE) { exit 1 }
$env:DARNER_NATIVE_DIR = "$source\native\target\x86_64-pc-windows-msvc\release"
Set-Location $source; & $cargo build --release --locked -p darner; exit $LASTEXITCODE
