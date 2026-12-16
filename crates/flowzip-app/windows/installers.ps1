# Installs FlowZip from each of its installers, starts it, and looks at what is left once it is
# uninstalled. It is the machine's only FlowZip then, so only on CI: installers.ps1 <folder with both>
param([string]$Dist)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'only on CI' }
$keys = '*\shell\FlowZip.1', '*\shell\FlowZip.2', '*\shell\FlowZip.3', 'AllFilesystemObjects\shell\FlowZip.Zip'
function Entries { @($keys | Where-Object { $null = cmd /c "reg query ""HKCU\Software\Classes\$_"" 2>nul"; $LASTEXITCODE -eq 0 }).Count }
function Until([string]$What, [scriptblock]$Test) {
  foreach ($i in 1..120) { if (& $Test) { Write-Host "ok  $What"; return }; Start-Sleep -Milliseconds 500 }
  throw "not in time: $What"
}
function Run([string]$Program, [string[]]$With) {
  $p = Start-Process $Program -ArgumentList $With -PassThru -Wait
  if ($p.ExitCode -ne 0) { throw "$Program ended with $($p.ExitCode)" }
}
function Try-It([string]$Kind, [string]$Program, [scriptblock]$Remove) {
  Until "$Kind installs it" { Test-Path $Program }
  $app = Start-Process $Program -PassThru
  Until "$($Kind): it is in the right-click menu" { (Entries) -eq 4 }
  Stop-Process -Id $app.Id -Force
  Start-Sleep 2
  & $Remove
  Until "$Kind uninstalls it" { -not (Test-Path $Program) }
  Until "$($Kind): and out of the menu again" { (Entries) -eq 0 }
}
$setup = (Get-ChildItem "$Dist\*-setup.exe").FullName
$msi = (Get-ChildItem "$Dist\*.msi").FullName
Run $setup '/S'
Try-It 'setup.exe' "$env:LOCALAPPDATA\FlowZip\flowzip-app.exe" { Run "$env:LOCALAPPDATA\FlowZip\uninstall.exe" '/S' }
Run 'msiexec' '/i', "`"$msi`"", '/qn', '/norestart'
Try-It 'msi' "$env:ProgramFiles\FlowZip\flowzip-app.exe" { Run 'msiexec' '/x', "`"$msi`"", '/qn', '/norestart' }
