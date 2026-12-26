# Builds or tests this personal copy. Output and temporary files stay in "At8 Vi\build".
#   .\build-personal.ps1                 release build of vodka.exe
#   .\build-personal.ps1 -Test           tests of storage, list translators and subrender
#   .\build-personal.ps1 -Train          PGO training build; it writes its counts to "At8 Vi\pgo\raw"
#   .\build-personal.ps1 -Profdata FILE  release build that uses a merged PGO profile
param([switch]$Test, [switch]$Train, [string]$Profdata)

$root = Split-Path -Parent $PSScriptRoot
$drive = Split-Path -Qualifier $PSScriptRoot
$build = Join-Path $root 'build'
$tmp = Join-Path $build 'tmp'
New-Item -ItemType Directory -Force $tmp | Out-Null

$env:RUSTUP_HOME = "$drive\Works\Tools\windows\rust\rustup"
$env:CARGO_HOME = "$drive\Works\Tools\windows\rust\cargo"
$env:CARGO_TARGET_DIR = $build
$env:TMP = $tmp
$env:TEMP = $tmp
$cargo = "$env:CARGO_HOME\bin\cargo.exe"

# As the published builds are made (scripts/build-release.ps1): AVX2 and friends.
$flags = @('-C', 'target-cpu=x86-64-v3')
$cargoArgs = @('build', '--release', '--locked', '-p', 'larp')
if ($Train) {
    $raw = Join-Path $root 'pgo\raw'
    New-Item -ItemType Directory -Force $raw | Out-Null
    $flags += @('-C', "profile-generate=$($raw.Replace('\', '/'))")
    $cargoArgs += @('--features', 'pgo-flush')
    $env:CARGO_TARGET_DIR = Join-Path $build 'pgo-train'
}
if ($Profdata) {
    $file = (Resolve-Path -LiteralPath $Profdata -ErrorAction Stop).Path
    $flags += @('-C', "profile-use=$($file.Replace('\', '/'))")
    # Hot calls keep the normal inlining limit. At PGO's own (3000) the translator threads' function
    # takes in the whole draw path and LLVM never finishes it.
    $flags += @('-C', 'llvm-args=-hot-callsite-threshold=275')
    $env:CARGO_TARGET_DIR = Join-Path $build 'pgo-use'
    # Fat LTO with a profile stalls in rustc 1.98 (LLVM 22), so the last step uses thin LTO. These
    # arguments reach the vodka binary alone. The feature keeps its names as in the training build;
    # pgo_use leaves the flusher itself out.
    $cargoArgs = @('rustc', '--release', '--locked', '-p', 'larp', '--bin', 'vodka', '--features', 'pgo-flush')
    $last = @('--', '-C', 'lto=thin', '--cfg', 'pgo_use')
}
# With a target named, build scripts and macros run on this PC without the flags.
if ($Train -or $Profdata) { $cargoArgs += @('--target', 'x86_64-pc-windows-msvc') }
if ($Profdata) { $cargoArgs += $last }
# The encoded form, as the project path has a space in it.
Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f

Set-Location $PSScriptRoot
if ($Test) {
    & $cargo test --locked -p larp-hle -p larp-gpu --lib -- dstorage list::thin stall::
    $first = $LASTEXITCODE
    & $cargo test --locked -p larp -- subrender
    if ($first -ne 0) { exit $first }
} else {
    & $cargo @cargoArgs
}
exit $LASTEXITCODE
