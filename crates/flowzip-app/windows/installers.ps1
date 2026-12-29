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
  $mpv = Join-Path (Split-Path $Program) 'libmpv-2.dll'
  Until "$($Kind): and the player's mpv" { Test-Path $mpv }
  $app = Start-Process $Program -PassThru
  Until "$($Kind): it is in the right-click menu" { (Entries) -eq 4 }
  Stop-Process -Id $app.Id -Force
  Start-Sleep 2
  & $Remove
  Until "$Kind uninstalls it" { -not (Test-Path $Program) -and -not (Test-Path $mpv) }
  Until "$($Kind): and out of the menu again" { (Entries) -eq 0 }
}
$setup = (Get-ChildItem "$Dist\*-setup.exe").FullName
$msi = (Get-ChildItem "$Dist\*.msi").FullName
# The .msi first: it goes where FlowZip was before, if it was.
$log = "$env:TEMP\flowzip-msi.log"
try {
  Run 'msiexec' '/i', "`"$msi`"", '/qn', '/norestart', '/l*v', "`"$log`""
  Try-It 'msi' "$env:ProgramFiles\FlowZip\flowzip-app.exe" { Run 'msiexec' '/x', "`"$msi`"", '/qn', '/norestart' }
} catch {
  Select-String -Path $log -Pattern 'INSTALLDIR|Error|Return value 3|flowzip-app.exe' | Select-Object -First 40 | ForEach-Object { Write-Host $_.Line }
  throw
}
# What it looks like: a picture of its first page, for whoever changes it.
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
$look = Start-Process $setup -PassThru
Start-Sleep 8
$s = [Windows.Forms.SystemInformation]::VirtualScreen
$b = New-Object Drawing.Bitmap $s.Width, $s.Height
[Drawing.Graphics]::FromImage($b).CopyFromScreen($s.Location, [Drawing.Point]::Empty, $s.Size)
$b.Save("$PWD\setup.png")
Stop-Process -Id $look.Id -Force -ErrorAction SilentlyContinue
Start-Sleep 1
Run $setup '/S'
Try-It 'setup.exe' "$env:LOCALAPPDATA\FlowZip\flowzip-app.exe" { Run "$env:LOCALAPPDATA\FlowZip\uninstall.exe" '/S' }
# What the last search for a key that is gone ended with isn't how this did.
exit 0
