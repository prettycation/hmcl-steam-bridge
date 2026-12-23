$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:RUNNER_TEMP 'hmcl fixture'
New-Item -ItemType Directory -Force $dir | Out-Null
$exe = Join-Path $dir 'HMCL-3.17.3.exe'
Invoke-WebRequest 'https://github.com/HMCL-dev/HMCL/releases/download/v3.17.3/HMCL-3.17.3.exe' -OutFile $exe
if ((Get-FileHash $exe).Hash -ne '1e5141a1bf2385a5300d0229747cbd615c6cc76b10baedb4240caac752adb5a0') { throw 'HMCL checksum mismatch' }
$env:HMCL_JAVA_HOME = $env:JAVA_HOME_21_X64
$fixture = Join-Path $dir '.minecraft/versions/BridgeFixture'
New-Item -ItemType Directory -Force $fixture | Out-Null
'{"id":"BridgeFixture","type":"release","mainClass":"example.Main","libraries":[],"minecraftArguments":"--version BridgeFixture","releaseTime":"2024-01-01T00:00:00Z","time":"2024-01-01T00:00:00Z"}' | Set-Content "$fixture/BridgeFixture.json" -Encoding ascii
$cli = Join-Path $dir 'hmcl-steam.exe'
Copy-Item target/release/hmcl-steam.exe $cli
Copy-Item hmcl-steam-agent.jar $dir
if (Test-Path probe/minecraft-presence-agent.jar) { Copy-Item probe/minecraft-presence-agent.jar $dir }
Remove-Item Env:HMCL_STEAM_HMCL -ErrorAction SilentlyContinue
if (!((& $cli detect) -match 'HMCL: .*HMCL-3\.17\.3\.exe')) { throw 'Detection failed' }
$items = @(& $cli live-list)
if ($LASTEXITCODE -or $items -notcontains 'BridgeFixture') { throw "Discovery failed: $items" }
Write-Host 'Located BridgeFixture through live-list.'
Start-Sleep -Seconds 4
function Test-LaunchRequest([bool] $picker) {
    $out = Join-Path $dir "stdout-$picker.txt"
    $arguments = 'live'
    if (!$picker) { $arguments += ' --id BridgeFixture' }
    $err = Join-Path $dir "stderr-$picker.txt"
    $process = Start-Process $cli -ArgumentList $arguments -RedirectStandardOutput $out -RedirectStandardError $err -PassThru
    try {
        for ($i=0; $i -lt 80; $i++) {
            if (Select-String -Path $out -Pattern 'HMCL requested sign-in' -Quiet) {
                Start-Sleep -Milliseconds 500
                if ((Test-Path probe/minecraft-presence-agent.jar) -and !(Select-String -Path $out -Pattern "Presence hook: INSTALLED" -Quiet)) { throw "Real HMCL did not accept the presence hook: $(Get-Content $out -Raw)" }
                Write-Host "HMCL Play invoked and requested account selection (picker=$picker)"
                return
            }
            if ($process.HasExited) { throw 'Bridge exited before requesting sign-in' }
            Start-Sleep -Seconds 1
        }
        throw "No sign-in prompt (picker=$picker). Bridge output: $(Get-Content $out -Raw); errors: $(Get-Content $err -Raw)"
    } finally {
        if (!$process.HasExited) { taskkill.exe /T /F /PID $process.Id | Out-Null }
    }
}
Test-LaunchRequest $false
Start-Sleep -Seconds 3
javac --release 17 -d fixture-classes agent/PickerTest.java
if ($LASTEXITCODE) { throw 'Could not compile UI test' }
"Premain-Class: PickerTest" | Set-Content picker-test.mf -Encoding ascii
jar cfm picker-test.jar picker-test.mf -C fixture-classes .
if ($LASTEXITCODE) { throw 'Could not package UI test' }
$env:HMCL_JAVA_OPTS = '"-javaagent:' + (Resolve-Path 'picker-test.jar').Path + '"'
$env:PICKER_RESULT = Join-Path $dir 'picker-clicked.txt'
Test-LaunchRequest $true
if ((Get-Content $env:PICKER_RESULT) -ne 'BridgeFixture') { throw 'Picker fixture was not selected' }
Write-Host 'Verified selection in the real Swing picker.'
exit 0
