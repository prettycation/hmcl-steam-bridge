$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:RUNNER_TEMP 'hmcl fixture'
New-Item -ItemType Directory -Force $dir | Out-Null
$exe = Join-Path $dir 'HMCL.exe'
Invoke-WebRequest 'https://github.com/HMCL-dev/HMCL/releases/download/v3.17.3/HMCL-3.17.3.exe' -OutFile $exe
if ((Get-FileHash $exe).Hash -ne '1e5141a1bf2385a5300d0229747cbd615c6cc76b10baedb4240caac752adb5a0') { throw 'HMCL checksum mismatch' }
$env:HMCL_JAVA_HOME = $env:JAVA_HOME_21_X64
$fixture = Join-Path $dir '.minecraft/versions/BridgeFixture'
New-Item -ItemType Directory -Force $fixture | Out-Null
'{"id":"BridgeFixture","type":"release","mainClass":"example.Main","libraries":[],"minecraftArguments":"--version BridgeFixture","releaseTime":"2024-01-01T00:00:00Z","time":"2024-01-01T00:00:00Z"}' | Set-Content "$fixture/BridgeFixture.json" -Encoding ascii
$cli = Join-Path $dir 'hmcl-steam.exe'
Copy-Item target/release/hmcl-steam.exe $cli
Copy-Item hmcl-steam-agent.jar $dir
$items = @(& $cli live-list --hmcl $exe)
if ($LASTEXITCODE -or $items -notcontains 'BridgeFixture') { throw "Discovery failed: $items" }
Write-Host 'Located BridgeFixture through live-list.'
Start-Sleep -Seconds 4
function Test-LaunchRequest([bool] $picker) {
    $out = Join-Path $dir "stdout-$picker.txt"
    $arguments = 'live --hmcl "' + $exe + '"'
    if (!$picker) { $arguments += ' --id BridgeFixture' }
    $process = Start-Process $cli -ArgumentList $arguments -RedirectStandardOutput $out -PassThru
    try {
        for ($i=0; $i -lt 80; $i++) {
            if (Select-String -Path $out -Pattern 'HMCL requested sign-in' -Quiet) {
                Write-Host "HMCL Play invoked and requested account selection (picker=$picker)"
                return
            }
            if ($process.HasExited) { throw 'Bridge exited before requesting sign-in' }
            if ($picker) {
                $window = Get-Process java,javaw,HMCL -ErrorAction SilentlyContinue | Where-Object MainWindowTitle -eq 'Minecraft' | Select-Object -First 1
                if ($window) {
                    $shell = New-Object -ComObject WScript.Shell
                    if ($shell.AppActivate($window.Id)) { $shell.SendKeys('{ENTER}') }
                }
            }
            Start-Sleep -Seconds 1
        }
        throw "No sign-in prompt (picker=$picker)"
    } finally {
        if (!$process.HasExited) { taskkill.exe /T /F /PID $process.Id | Out-Null }
    }
}
Test-LaunchRequest $false
Start-Sleep -Seconds 3
Test-LaunchRequest $true
exit 0
