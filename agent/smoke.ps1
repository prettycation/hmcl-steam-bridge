$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:RUNNER_TEMP 'hmcl fixture'
New-Item -ItemType Directory -Force $dir | Out-Null
$exe = Join-Path $dir 'HMCL.exe'
Invoke-WebRequest 'https://github.com/HMCL-dev/HMCL/releases/download/v3.17.3/HMCL-3.17.3.exe' -OutFile $exe
if ((Get-FileHash $exe).Hash -ne '1e5141a1bf2385a5300d0229747cbd615c6cc76b10baedb4240caac752adb5a0') { throw 'HMCL checksum mismatch' }
$env:HMCL_JAVA_HOME = $env:JAVA_HOME_21_X64
$env:HMCL_STEAM_SESSION = $dir
$env:HMCL_STEAM_MODE = 'list'
$env:HMCL_JAVA_OPTS = '"-javaagent:' + (Resolve-Path 'hmcl-steam-agent.jar').Path + '"'
$fixture = Join-Path $dir '.minecraft/versions/BridgeFixture'
New-Item -ItemType Directory -Force $fixture | Out-Null
'{"id":"BridgeFixture","type":"release","mainClass":"example.Main","libraries":[],"minecraftArguments":"--version BridgeFixture","releaseTime":"2024-01-01T00:00:00Z","time":"2024-01-01T00:00:00Z"}' | Set-Content "$fixture/BridgeFixture.json" -Encoding ascii
Start-Process $exe -WorkingDirectory $dir
for ($i=0; $i -lt 100; $i++) {
    if (Test-Path "$dir/error") { throw (Get-Content "$dir/error") }
    if (Test-Path "$dir/instances") {
        $items = @(Get-Content "$dir/instances")
        Write-Host "Found $($items.Count) visible instances"
        if ($items -notcontains 'BridgeFixture') { throw 'Fixture not found' }
        exit 0
    }
    Start-Sleep -Seconds 1
}
Write-Host "Agent started: $(Test-Path "$dir/ready")"
Get-ChildItem $dir -Recurse -Filter '*.log' | ForEach-Object {
    Get-Content $_.FullName | Select-String 'Exception|ERROR|WARNING|JavaFX Version' | Select-Object -Last 5
}
throw 'Timed out waiting for HMCL'
