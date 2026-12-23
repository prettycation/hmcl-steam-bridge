$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:RUNNER_TEMP 'Explorer handoff test'
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item target/release/hmcl-steam-gui.exe,probe/probe.cjs,probe/minecraft-presence-agent.jar $dir
rustc --edition 2021 agent/HandoffFixture.rs -o "$dir/hmcl-steam.exe"
if ($LASTEXITCODE) { throw 'Could not compile handoff fixture' }
$env:SteamAppId = '123456'
$env:SteamGameId = '987654'
$env:HMCL_STEAM_TEST_INHERITED = 'should-not-cross-explorer'
try {
    $stub = Start-Process "$dir/hmcl-steam-gui.exe" -ArgumentList 'live --id "测试 instance" --hmcl "C:\My Games\HMCL.exe"' -PassThru
    if (!$stub.WaitForExit(35000)) { Stop-Process -Id $stub.Id -Force; throw "Shortcut did not exit: $(Get-Content "$dir/handoff-error.txt" -ErrorAction SilentlyContinue)" }
    if ($stub.ExitCode) { throw "Shell handoff failed: $($stub.ExitCode) $(Get-Content "$dir/handoff-error.txt" -ErrorAction SilentlyContinue)" }
    if (Test-Path "$dir/handoff-result.txt") { throw 'Worker started before shortcut exit grace period' }
    for ($i=0; $i -lt 30 -and !(Test-Path "$dir/handoff-result.txt"); $i++) { Start-Sleep -Seconds 1 }
    $rows = @(Get-Content "$dir/handoff-result.txt" -Encoding utf8)
    $expected = @('live','--id','测试 instance','--hmcl','C:\My Games\HMCL.exe','explorer','explorer.exe',"$($stub.Id)",'absent','SteamAppId=','marker=')
    if (Compare-Object $expected $rows -SyncWindow 0) { throw "Unexpected handoff result: $($rows -join '; ')" }
    Write-Host 'EXPLORER HANDOFF PASS: independent parent, original arguments, clean environment, and shortcut exited'
    Start-Sleep -Seconds 5
} finally {
    Remove-Item Env:SteamAppId,Env:SteamGameId,Env:HMCL_STEAM_TEST_INHERITED -ErrorAction SilentlyContinue
}
