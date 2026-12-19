# Smoke-test a freshly built Chuma binary only, using a new isolated user data dir.
param([string]$Executable = 'dist/Chuma/Chuma.exe')
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
Set-Location $root
$exe=Get-Item -LiteralPath $Executable
if (!$exe.FullName.StartsWith($root + [IO.Path]::DirectorySeparatorChar) -or $exe.Name -ine 'chuma.exe') {throw 'Expected the project Chuma executable'}
if(Get-Process -Name 'chuma' -ErrorAction SilentlyContinue){throw 'An instance of Chuma is already open. No test was started.'}
$profile=Join-Path $root ('.tools/native-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force $profile | Out-Null
$env:CHUMA_DATA_DIR=Join-Path $profile 'config'
$env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $profile 'webview'
$listener=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0)
$listener.Start()
$port=$listener.LocalEndpoint.Port
$listener.Stop()
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-address=127.0.0.1 --remote-debugging-port=$port --disable-background-networking --disable-sync"
$process=Start-Process -FilePath $exe.FullName -WindowStyle Hidden -PassThru -WorkingDirectory $exe.DirectoryName
try{
    node qa/native.mjs $port
    if($LASTEXITCODE -ne 0){throw "Native UI test failed, process exit $($process.ExitCode)"}
    if(!$process.WaitForExit(6000)){throw "Window close did not exit Chuma."}
    if($process.ExitCode -ne 0){throw "Exit code $($process.ExitCode)"}
    Write-Output 'Native client exited normally'
    $cli=Join-Path $exe.DirectoryName 'chumactl.exe'
    $saved=(& $cli list --json --data-dir $env:CHUMA_DATA_DIR | ConvertFrom-Json).settings
    if ($LASTEXITCODE -ne 0 -or !$saved.motion -or $saved.test_url -ne 'http://192.0.2.1/check') {
        throw 'Test settings did not persist across processes.'
    }
    Write-Output 'Reopened test profile. Motion enabled.'
}finally{
    if(!$process.HasExited){
        $null=$process.CloseMainWindow()
        if(!$process.WaitForExit(4000)){$process.Kill();$process.WaitForExit()}
    }
    $process.Dispose()
}
