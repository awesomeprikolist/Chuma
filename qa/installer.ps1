#Requires -Version 7.2
# Validate NSIS contents without touching the workstation's installed applications.
param([switch]$Native,[string]$SevenZip=(Join-Path $env:ProgramFiles '7-Zip/7z.exe'))
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    if(!(Test-Path -LiteralPath $SevenZip -PathType Leaf)){throw 'Specify a trusted 7z.exe path using -SevenZip.'}
    $ver=(Get-Content 'crates/desktop/tauri.conf.json' -Raw | ConvertFrom-Json).version
    $dest=Join-Path $root ('.tools/check-nsis-'+[Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $dest|Out-Null
    $setup=Join-Path $root 'dist/Chuma-Connect-Setup.exe'
    & $SevenZip x -y "-o$dest" $setup | Select-Object -Last 5
    if($LASTEXITCODE){throw 'NSIS archive extraction failed'}
    $files=Get-Content 'dist/Chuma/SHA256SUMS.txt'
    foreach($line in $files){
        if($line -notmatch '^([a-f0-9]{64})  ([a-z0-9./_-]+)$'){throw 'Invalid package manifest'}
        $entry=Join-Path $dest $Matches[2]
        if((Get-FileHash -LiteralPath $entry).Hash -ne $Matches[1]){throw "Installed payload differs at $entry"}
    }
    $icons = foreach($name in @('ruby','burgundy','garnet','ivory','onyx','sapphire','malachite','plum')){
        $source = if($name -eq 'onyx'){'crates/desktop/icons/icon.ico'}else{"crates/desktop/icons/variants/$name.ico"}
        $hash=(Get-FileHash -LiteralPath (Join-Path $dest "app-icons/connect/$name.ico")).Hash
        if($hash -ne (Get-FileHash -LiteralPath $source).Hash){throw "Wrong taskbar icon for $name"}
        $hash
    }
    if(($icons | Sort-Object -Unique).Count -ne 8){throw 'Duplicate taskbar icons'}
    $exe=Join-Path $dest 'chuma.exe'
    foreach ($file in @($setup,$exe)) {
        if ((Get-Item -LiteralPath $file).VersionInfo.ProductName -cne 'Chuma Connect') {throw "Wrong product name for $file"}
    }
    if((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ne $ver){throw 'Wrong executable version'}
    Write-Output "Verified $($files.Count) NSIS payload files and client version $ver."
    $data=Join-Path $dest 'test-profile'
    & "$dest/chumactl.exe" doctor --data-dir $data
    if($LASTEXITCODE){throw 'Diagnostic failed'}
    & "$dest/chumactl.exe" check-tun --data-dir $data
    if($LASTEXITCODE){throw 'TUN preflight failed'}
    & "$dest/chumactl.exe" inspect 'qa/fixture.json' --data-dir $data
    if($LASTEXITCODE){throw 'Test profiles were not read'}
    if($Native){
        & "$PSScriptRoot/native.ps1" -Executable $exe
    }
} finally {Pop-Location}
