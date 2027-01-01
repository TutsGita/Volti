# SPDX-License-Identifier: AGPL-3.0-only
# Tests and builds Volti and writes the files of a release to dist/:
# installer, portable ZIP, source ZIP and SHA256SUMS.txt.
# Usage: ./scripts/package.ps1 [-Cargo <cargo.exe>] [-Toolchain <name>] [-Iscc <ISCC.exe>]
param([string]$Cargo = 'cargo', [string]$Toolchain = '', [string]$Iscc = '')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$dist = Join-Path $root 'dist'
$version = (Select-String -Path "$root/Cargo.toml" -Pattern '^version = "([^"]+)"').Matches[0].Groups[1].Value

if (!$Iscc) {
  $places = "${env:ProgramFiles(x86)}/Inno Setup 6/ISCC.exe", "$env:LOCALAPPDATA/Programs/Inno Setup 6/ISCC.exe"
  $Iscc = $places | Where-Object { Test-Path $_ } | Select-Object -First 1
  if (!$Iscc) { throw 'Install Inno Setup 6 or pass -Iscc with the path of ISCC.exe.' }
}

# The folders of whoever builds do not go into the program.
$homes = @($env:CARGO_HOME, $env:RUSTUP_HOME, "$env:USERPROFILE\.cargo", "$env:USERPROFILE\.rustup") | Where-Object { $_ }
$flags = @("--remap-path-prefix=$root=volti") + ($homes | ForEach-Object { "--remap-path-prefix=$_=rust" })
$with = @(if ($Toolchain) { "+$Toolchain" })
# With the Microsoft linker the program carries its own C library. Releases are made this way.
if ((& $Cargo @with -vV) -match 'windows-msvc') { $flags += '-Ctarget-feature=+crt-static' }
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
foreach ($step in @('test'), @('build', '--release')) {
  & $Cargo @with $step[0] --manifest-path "$root/Cargo.toml" --locked @($step | Select-Object -Skip 1)
  if ($LASTEXITCODE -ne 0) { throw "cargo $step failed" }
}

if (Test-Path $dist) { Remove-Item $dist -Recurse }
$app = Join-Path $dist 'Volti'
New-Item -ItemType Directory -Force $app | Out-Null
$files = "target/release/Volti.exe", 'LICENSE', 'THIRD_PARTY_NOTICES.md', 'RUST-LICENSES.txt'
$files | ForEach-Object { Copy-Item (Join-Path $root $_) $app }
$built = (Get-Item "$app/Volti.exe").VersionInfo.ProductVersion
if ($built -ne $version) { throw "Volti.exe says $built and Cargo.toml says $version" }

& $Iscc /Qp "/DAppVersion=$version" "/DBuildDir=$app" "$root/installer/Volti.iss"
if ($LASTEXITCODE -ne 0) { throw 'The installer was not built.' }
Compress-Archive -Path "$app/*" -DestinationPath "$dist/Volti-$version-portable.zip"
# Only what is in Git: nothing else from this folder can slip in.
git -C $root archive --format=zip --prefix="Volti-$version/" -o "$dist/Volti-$version-source.zip" HEAD
if ($LASTEXITCODE -ne 0) { throw 'The source ZIP was not built.' }

$sums = 'Setup.exe', 'portable.zip', 'source.zip' | ForEach-Object {
  $name = "Volti-$version-$_"
  "$((Get-FileHash "$dist/$name" -Algorithm SHA256).Hash.ToLower())  $name"
}
[IO.File]::WriteAllText("$dist/SHA256SUMS.txt", ($sums -join "`n") + "`n")
Get-ChildItem $dist -File | ForEach-Object { '{0,10:N0}  {1}' -f $_.Length, $_.Name }
