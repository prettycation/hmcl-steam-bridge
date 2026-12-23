$ErrorActionPreference = 'Stop'
$gui = (Resolve-Path 'target/release/hmcl-steam-gui.exe').Path
$bytes = [IO.File]::ReadAllBytes($gui)
$pe = [BitConverter]::ToInt32($bytes,60)
if ([BitConverter]::ToUInt16($bytes,$pe+92) -ne 2) { throw 'Expected GUI subsystem' }
$p = Start-Process $gui -ArgumentList '--help' -PassThru -Wait
if ($p.ExitCode) { throw 'GUI entry failed' }
Write-Host 'Verified Windows GUI entry'
$env:STEAM_DIR = Join-Path $env:RUNNER_TEMP 'test steam'
$config = Join-Path $env:STEAM_DIR 'userdata/42/config'
New-Item -ItemType Directory -Force $config | Out-Null
& ./target/release/hmcl-steam.exe add --live
if ($LASTEXITCODE) { throw 'Could not add shortcut' }
$vdf = [Text.Encoding]::UTF8.GetString([IO.File]::ReadAllBytes("$config/shortcuts.vdf"))
if (!$vdf.Contains('hmcl-steam-gui.exe')) { throw 'Missing GUI target' }
$files = @(Get-ChildItem "$config/grid" -File)
if ($files.Count -ne 4) { throw 'Missing Minecraft artwork' }
$portrait = $files | Where-Object BaseName -Match '^\d+p$'
if (!$portrait) { throw 'Missing portrait' }
$icon = $files | Where-Object Name -Match '^\d+_icon\.ico$'
if (!$icon -or !$vdf.Contains($icon.FullName)) { throw 'Missing shortcut icon path' }
$ico = [IO.File]::ReadAllBytes($icon.FullName)
if ([BitConverter]::ToUInt16($ico,2) -ne 1 -or [BitConverter]::ToUInt16($ico,4) -ne 1) { throw 'Invalid shortcut ICO' }
Write-Host 'Verified downloaded Minecraft shortcut icon'
[IO.File]::WriteAllText($portrait.FullName, 'custom')
& ./target/release/hmcl-steam.exe add --live
if ($LASTEXITCODE -or [IO.File]::ReadAllText($portrait.FullName) -ne 'custom') { throw 'Replaced custom cover' }
Write-Host 'Verified grid artwork and custom cover preservation'
