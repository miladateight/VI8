# vi8-release.ps1 0.0.12 "what changed" : one version. Number into the source, commit, build with PGO into out\0.0.12, tag v0.0.12.
param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version, [Parameter(Mandatory)][string]$What)
Set-Location $PSScriptRoot
if (git tag -l "v$Version") { throw "v$Version exists already" }
[IO.File]::WriteAllText("$PSScriptRoot\VI8-next\VI8-VERSION", $Version)
git add -A; if ($LASTEXITCODE) { throw 'git add failed' }
git commit -q -m "VI8 ${Version}: $What" -m 'Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>'
if ($LASTEXITCODE) { throw 'git commit failed' }
$commit = git rev-parse HEAD
& "$PSScriptRoot\build\tmp\build.ps1" $Version
$log = Get-Content "$PSScriptRoot\build\tmp\$Version.log" -Tail 1
if ($log -notmatch "^built $([regex]::Escape($Version)) ") { throw "not built, not tagged: $log" }
$hash = (Get-FileHash "$PSScriptRoot\out\$Version\vi8-runtime.exe").Hash.Substring(0, 12).ToLower()
git tag -a "v$Version" $commit -m "$What (vi8-runtime.exe $hash)"
"v$Version $hash"
