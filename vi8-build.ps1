# Builds VI8 (fork of VODKA 0.9.2, GPL-3.0-or-later) the way the published VODKA builds are made:
# fat LTO, one codegen unit, x86-64-v3, optionally PGO. Everything stays in "At8 Vi\build-vi8".
#   .\vi8-build.ps1 -Name base                      plain build            -> out\base\vi8-runtime.exe
#   .\vi8-build.ps1 -Name train -Train              PGO training build     -> writes counts to "pgo8\raw"
#   .\vi8-build.ps1 -Name pgo1 -Profdata FILE       build that uses a merged profile
#   .\vi8-build.ps1 -Test                           unit tests of the crates VI8 changes
param([string]$Name = 'base', [switch]$Train, [string]$Profdata, [switch]$Test, [string]$Cpu = 'x86-64-v3',
      [string]$Toolchain = 'stable-x86_64-pc-windows-msvc', [string]$Source = 'VI8', [string]$RawDir = 'pgo8\raw', [string[]]$TestFilter = @(), [switch]$Lld, [string[]]$More = @())
$root = $PSScriptRoot
$drive = Split-Path -Qualifier $root
$build = Join-Path $root 'build-vi8'
$tmp = Join-Path $build 'tmp'
New-Item -ItemType Directory -Force $tmp | Out-Null
# (Some tests want 16 GB free where they put their files: those use Windows' own folder.)
$testTmp = $env:TEMP
$env:RUSTUP_HOME = "$drive\Works\Tools\windows\rust\rustup"
$env:CARGO_HOME = "$drive\Works\Tools\windows\rust\cargo"
$env:RUSTUP_TOOLCHAIN = $Toolchain
$env:TMP = $tmp; $env:TEMP = $tmp
# C and C++ parts (sound decoder, unpacking, allocator) with clang-cl, as the source prefers: the sound is 7 to 10 % faster,
# its samples the same to the last bit. Without LLVM there it is Microsoft's compiler, as before.
$llvm = "$drive\Works\Tools\windows\llvm\bin"
if (Test-Path "$llvm\clang-cl.exe") { $env:PATH = "$llvm;$env:PATH"; $env:CC_PREFER_CLANG_CL_OVER_MSVC = '1' }
$cargo = "$env:CARGO_HOME\bin\cargo.exe"
$triple = 'x86_64-pc-windows-msvc'
Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
$flags = @('-C', "target-cpu=$Cpu")
$kind = 'plain'
$features = @()
if ($Train) {
    $kind = 'train'
    $raw = Join-Path $root $RawDir
    New-Item -ItemType Directory -Force $raw | Out-Null
    $flags += @('-C', "profile-generate=$($raw.Replace('\', '/'))")
}
if ($Profdata) {
    $kind = 'use'
    $file = (Resolve-Path -LiteralPath $Profdata -ErrorAction Stop).Path
    $flags += @('-C', "profile-use=$($file.Replace('\', '/'))")
}
# (-Lld: LLVM's linker, which lays functions that call each other side by side, by the profile. -More: further compiler arguments.)
if ($Lld) { $flags += @('-C', "linker=$env:RUSTUP_HOME\toolchains\$Toolchain\lib\rustlib\x86_64-pc-windows-msvc\bin\rust-lld.exe", '-C', 'linker-flavor=lld-link'); $kind += '-lld' }
if ($More) { $flags += $More; $kind += '-' + (($More -join '') -replace '[^A-Za-z0-9]').Substring(0, 12) }
# The feature takes part in symbol names, so it is the same in training and in use.
if ($Train -or $Profdata) { $features = @('--features', 'pgo-flush') }
if ($Profdata) { $flags += @('--cfg', 'pgo_use') }
# The encoded form, as the project path has a space in it.
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
$env:CARGO_TARGET_DIR = Join-Path $build $kind
Set-Location (Join-Path $root $Source)
if ($Test) {
    $env:CARGO_TARGET_DIR = Join-Path $build 'test'
    $env:CARGO_PROFILE_TEST_DEBUG = '0'
    $env:TMP = $testTmp; $env:TEMP = $testTmp
    $env:PATH = "$drive\Works\Tools\windows\python;$env:PATH" # (One test asks Python.)
    & $cargo test --locked -p vi8-hle -p vi8-gpu -p vi8-loader --lib --target $triple -- @TestFilter
    exit $LASTEXITCODE
}
$clock = [Diagnostics.Stopwatch]::StartNew()
& $cargo build --release --locked -p vi8-runtime --bin vi8-runtime --target $triple @features
$code = $LASTEXITCODE
if ($code -eq 0) {
    $out = Join-Path $root "out\$Name"
    New-Item -ItemType Directory -Force $out | Out-Null
    foreach ($one in 'vi8-runtime.exe', 'vi8_runtime.pdb') {
        Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR "$triple\release\$one") $out -Force
    }
    # A profile whose names no longer fit is ignored without a word (a new dependency
    # or another folder changes every name): the code the profile calls hot must then
    # be laid out in sections of its own, and the file is over 42 MB instead of 41.4.
    if ($Profdata -and (Get-Item (Join-Path $out 'vi8-runtime.exe')).Length -lt 42000000) {
        "THE PROFILE WAS NOT USED in $Name (vi8-runtime.exe is too small)"
        exit 9
    }
    "built $Name in $([int]$clock.Elapsed.TotalSeconds) s: $((Get-FileHash (Join-Path $out 'vi8-runtime.exe')).Hash.Substring(0, 12))"
}
exit $code
