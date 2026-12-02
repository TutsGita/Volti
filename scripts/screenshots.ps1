# Saves screenshots of the panel (demo data) and of the tray preview and battery notice to a folder.
# Usage: ./scripts/screenshots.ps1 [-OutputPath build/screenshots]
param([string]$OutputPath='build/screenshots')
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$output=$(if([IO.Path]::IsPathRooted($OutputPath)){$OutputPath}else{Join-Path $root $OutputPath}).TrimEnd('\','/')
& (Join-Path $PSScriptRoot 'build.ps1') | Out-Null
New-Item -ItemType Directory -Force $output | Out-Null
Get-ChildItem $output -Filter '*.png' | Remove-Item

function Wait-Tool($process, [string]$name) {
  if(!$process.WaitForExit(60000)){ $process.Kill(); throw "$name did not finish." }
  if($process.ExitCode -ne 0){ throw "$name failed with exit code $($process.ExitCode)." }
}

$panel=Start-Process (Join-Path $root 'build/Volti/Volti.UI.exe') -ArgumentList '--demo','--capture',"`"$output`"" -PassThru
Wait-Tool $panel 'The panel screenshots'

$compiler=Join-Path $env:WINDIR 'Microsoft.NET/Framework64/v4.0.30319/csc.exe'
$sources=@('src/Shared','src/Monitor','tools/Screenshots') | ForEach-Object {Get-ChildItem (Join-Path $root $_) -Filter '*.cs'} | Select-Object -ExpandProperty FullName
$tool=Join-Path $root 'build/Volti/Volti.TrayScreenshots.exe'
try {
  & $compiler /nologo /target:winexe /main:Volti.TrayScreenshots /reference:System.Web.Extensions.dll "/win32manifest:$root/src/Volti.manifest" "/out:$tool" $sources
  if($LASTEXITCODE -ne 0){throw 'Screenshot tool compilation failed.'}
  $tray=Start-Process $tool -ArgumentList "`"$output`"" -PassThru
  Wait-Tool $tray 'The tray screenshots'
} finally {
  if(Test-Path $tool){ Remove-Item $tool }
}
$files=Get-ChildItem $output -Filter '*.png'
if($files.Count -lt 10){ throw "Only $($files.Count) screenshots were saved." }
$files | ForEach-Object { $_.Name }
