# SPDX-License-Identifier: AGPL-3.0-only
# Installs, updates and removes Volti for real, with invented settings. It changes the settings of
# the current user, so it only runs on a machine of GitHub Actions.
# Usage: ./scripts/try-install.ps1 -Setup <new setup> [-Old <setup of Volti 1.1.2>]
param([Parameter(Mandatory)][string]$Setup, [string]$Old = '')
$ErrorActionPreference = 'Stop'
if (!$env:GITHUB_ACTIONS) { throw 'This script only runs on GitHub Actions.' }

$app = "$env:LOCALAPPDATA\Programs\Volti"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$uninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{C09F5E69-BD13-420C-AAB7-79630B2658CF}_is1'
$settings = 'HKCU:\Software\Volti'
$failures = 0
function Check([string]$what, [bool]$ok, $saw = '') {
  if (!$ok) { $script:failures++ }
  Write-Host "$(if ($ok) { 'PASS' } else { 'FAIL' })  $what  $saw"
}
function Install([string]$file, [string]$with) {
  $p = Start-Process $file -ArgumentList $with -PassThru
  if (!$p.WaitForExit(90000)) { $p.Kill(); throw "$file did not finish" }
  $p.ExitCode
}
function Running { @(Get-Process Volti -ErrorAction SilentlyContinue | Where-Object Path -eq "$app\Volti.exe") }
function Value([string]$key, [string]$name) { (Get-ItemProperty $key -ErrorAction SilentlyContinue).$name }
function Uninstall {
  Start-Process "$app\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait
  for ($i = 0; (Test-Path "$app\Volti.exe") -and $i -lt 40; $i++) { Start-Sleep -Milliseconds 250 }
}

Write-Host '--- From nothing'
Check 'installs' ((Install $Setup '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART') -eq 0)
$version = (Get-Item "$app\Volti.exe").VersionInfo.ProductVersion
Check 'registers the version' ((Value $uninstall 'DisplayVersion') -eq $version) $version
Check 'starts with Windows' ((Value $run 'Volti') -eq "`"$app\Volti.exe`" --background")
Check 'start menu' (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Volti\Volti.lnk")
Start-Process "$app\Volti.exe" '--background'; Start-Sleep 4
Check 'runs' ((Running).Count -eq 1)
Check 'installs over itself while it runs' ((Install $Setup '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART') -eq 0)
Check 'closed the one that was running' ((Running).Count -eq 0)
Start-Process "$app\Volti.exe" '--background'; Start-Sleep 4
Uninstall
Check 'the uninstaller closes it' ((Running).Count -eq 0)
Check 'the uninstaller removes it' (!(Test-Path "$app\Volti.exe") -and !(Test-Path $uninstall))
Check 'no longer starts with Windows' ($null -eq (Value $run 'Volti'))

if ($Old) {
  Write-Host '--- From Volti 1.1.2'
  Check 'installs the old one' ((Install $Old '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /TASKS="startup"') -eq 0)
  Check 'it is the old one' ((Value $uninstall 'DisplayVersion') -eq '1.1.2')
  $sha = [Security.Cryptography.SHA256]::Create()
  $hash = { param($id) -join ($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($id)) | ForEach-Object { $_.ToString('X2') }) }
  New-Item $settings -Force | Out-Null
  Set-ItemProperty $settings "AliasTray$(& $hash 'mouse')" 'Mouse de teste'
  Set-ItemProperty $settings '0Low' 33 -Type DWord
  Set-ItemProperty $settings 'Theme' 'Dracula'
  Set-ItemProperty $settings 'Language' 'pt-BR'
  $before = (Get-ItemProperty $settings | Select-Object * -ExcludeProperty PS*) | ConvertTo-Json -Compress
  $minute = [int][Math]::Floor([DateTimeOffset]::UtcNow.ToUnixTimeSeconds() / 60)
  New-Item -ItemType Directory -Force "$env:LOCALAPPDATA\Volti" | Out-Null
  $log = "{`"mouse`":`"$($minute - 3000):80;$($minute - 60):64`"}"
  [IO.File]::WriteAllText("$env:LOCALAPPDATA\Volti\battery-log.json", $log)
  Start-Process "$app\Volti.exe" '--background'; Start-Sleep 4
  Check 'the old one runs' ((Running).Count -eq 1)
  Start-Process "$app\Volti.UI.exe"; Start-Sleep 4
  Check 'with its window open' (@(Get-Process Volti.UI -ErrorAction SilentlyContinue).Count -eq 1)
  # The same words that Volti 1.1.2 gives to the installer.
  $words = "/SILENT /CLOSEAPPLICATIONS /NORESTART /SUPPRESSMSGBOXES /VOLTIUPDATE /DIR=`"$app`""
  Check 'updates with the old one open' ((Install $Setup $words) -eq 0)
  Start-Sleep 5
  Check 'it is the new one' ((Get-Item "$app\Volti.exe").VersionInfo.ProductVersion -eq $version)
  Check 'registers the new version' ((Value $uninstall 'DisplayVersion') -eq $version)
  $left = (Get-ChildItem $app -Recurse -File | ForEach-Object { $_.FullName.Substring($app.Length + 1) } | Sort-Object) -join ', '
  Check 'nothing old is left' ($left -eq 'LICENSE, RUST-LICENSES.txt, THIRD_PARTY_NOTICES.md, unins000.dat, unins000.exe, Volti.exe') $left
  Check 'comes back beside the clock' ((Running).Count -eq 1)
  Check 'still starts with Windows' ((Value $run 'Volti') -eq "`"$app\Volti.exe`" --background")
  $after = Get-ItemProperty $settings
  $kept = ($before | ConvertFrom-Json).PSObject.Properties | Where-Object { $after.($_.Name) -ne $_.Value }
  Check 'keeps what was chosen' (!$kept) ($kept.Name -join ', ')
  $history = Get-ChildItem "$env:LOCALAPPDATA\Volti\devices" -ErrorAction SilentlyContinue | Get-Content -Raw
  Check 'brings the history' ("$history" -match 'id=mouse' -and "$history" -match ':64')
  Uninstall
  Check 'removes it' (!(Test-Path $app) -and (Running).Count -eq 0)
}
Write-Host "$failures failed"
exit [int]($failures -gt 0)
