#Requires -Version 7.2
<#
    Build one Windows installer. With -SignUpdate, also stage the updater
    manifest for a GitHub Release. Signing is independent of Authenticode.
#>
[CmdletBinding()]
param(
    [switch]$Offline,
    [switch]$SignUpdate,
    [string]$KeyDirectory=(Join-Path $HOME '.tauri/Chuma')
)
$ErrorActionPreference='Stop'
. "$PSScriptRoot/env.ps1"
$oldFlags=$env:CARGO_ENCODED_RUSTFLAGS
$oldOffline=$env:CARGO_NET_OFFLINE
Push-Location $Project
try {
    $meta=Get-Content 'crates/desktop/tauri.conf.json' -Raw | ConvertFrom-Json
    $version=$meta.version
    if($version -notmatch '^\d+\.\d+\.\d+$'){throw 'Only stable releases use this channel.'}
    $channel=$meta.plugins.updater.endpoints[0]
    if($channel -cnotmatch '^https://github\.com/([a-zA-Z0-9._-]+/[a-zA-Z0-9._-]+)/releases/latest/download/latest\.json$'){throw 'Unexpected update URL'}
    $repo = $Matches[1]
    $stage=Join-Path $Project ".tools/release/$version"
    New-Item -ItemType Directory -Force -Path $stage|Out-Null
    $cli=Join-Path $Project 'node_modules/.bin/tauri.cmd'
    if(!(Test-Path -LiteralPath $cli)){throw 'Run npm ci first.'}
    if($SignUpdate){
        $secretPath=Join-Path $KeyDirectory 'updater.key.dpapi'
        $pubPath=Join-Path $KeyDirectory 'updater.pub'
        if(!(Test-Path -LiteralPath $secretPath) -or
           [IO.File]::ReadAllText($pubPath).Trim() -cne $meta.plugins.updater.pubkey){throw 'Use the original release key for this channel.'}
    }
    # Always rebuild from the public CSS. A personal font must never enter a release.
    # Remap absolute source paths in panic locations, including vendored dependencies.
    $flags=@()
    if ($oldFlags) { $flags += $oldFlags }
    elseif ($env:RUSTFLAGS) { $flags += $env:RUSTFLAGS.Trim() -split '\s+' }
    $flags += "--remap-path-prefix=$HOME=/home/builder","--remap-path-prefix=$Project=/src/chuma","--remap-path-prefix=\\?\$Project=/src/chuma"
    $env:CARGO_ENCODED_RUSTFLAGS=$flags -join [char]31
    & "$PSScriptRoot/build.ps1" -Offline:$Offline -SkipArchives -WithoutPersonalFont
    if($LASTEXITCODE){throw 'Public build failed'}
    if(Select-String -Quiet -Path 'crates/ui/dist/fonts/personal.css' -Pattern 'base64,'){throw 'Private type in public resources'}
    $bin=Join-Path $Project 'dist/Chuma'
    if((Get-Item "$bin/Chuma.exe").VersionInfo.ProductVersion -ne $version){throw 'Stale client version'}
    $resources=[ordered]@{}
    foreach($line in Get-Content "$bin/SHA256SUMS.txt"){
        if($line -notmatch '^([a-f0-9]{64})  ([a-z0-9./_-]+)$'){throw 'Unexpected manifest file name'}
        $hash=$Matches[1]
        $path=$Matches[2]
        if($path -match '(^/|\.\.)'){throw 'Invalid resource path'}
        $source=Join-Path $bin $path
        if((Get-FileHash -LiteralPath $source).Hash -ne $hash){throw "Changed package resource $path"}
        # Tauri collects the main binary and WebView2 loader automatically.
        if($path -notin @('Chuma.exe','WebView2Loader.dll')){$resources["../../dist/Chuma/$path"]=$path}
    }
    # This file only references the allow-listed build outputs, never a whole directory.
    $bundleConfig=Join-Path $stage 'bundle.json'
    @{bundle=@{active=$true;useLocalToolsDir=$true;resources=$resources}} |
        ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $bundleConfig -Encoding utf8NoBOM
    if($Offline){$env:CARGO_NET_OFFLINE='true'}
    Push-Location 'crates/desktop'
    try {
        & $cli bundle --ci --bundles nsis --config $bundleConfig --no-binary-patching
        if($LASTEXITCODE){throw 'NSIS packaging failed'}
    } finally { Pop-Location }
    # Tauri derives the Windows registry keys from the display name. Keep the
    # original keys so in-place updates find the existing path, language and
    # uninstaller. Reuse the exact NSIS input and tools produced by this bundle.
    $nsis=Join-Path $Project 'target/release/nsis/x64'
    $source=Get-Content -LiteralPath "$nsis/installer.nsi" -Raw
    $stableKeys=@{
        '!define UNINSTKEY "${WINDOWSUNINSTKEY}\${PRODUCTNAME}"'='!define UNINSTKEY "${WINDOWSUNINSTKEY}\Chuma"'
        '!define MANUPRODUCTKEY "${MANUKEY}\${PRODUCTNAME}"'='!define MANUPRODUCTKEY "${MANUKEY}\Chuma"'
        'DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}"'='DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Chuma"'
    }
    foreach($line in $stableKeys.Keys){
        if(!$source.Contains($line)){throw "Unexpected Tauri NSIS template. Missing $line"}
        $source=$source.Replace($line,$stableKeys[$line])
    }
    if(!$source.Contains('!define PRODUCTNAME "Chuma Connect"') -or !$source.Contains('installer-hooks.nsh') -or
       !$source.Contains(('!define VERSION "' + $version + '"'))){throw 'Wrong NSIS input'}
    $source | Set-Content -LiteralPath "$nsis/connect.nsi" -Encoding utf8NoBOM
    $compiler=Get-Item -Path 'target/.tauri/NSIS-*/makensis.exe'
    if(@($compiler).Count -ne 1){throw 'Expected one Tauri NSIS installation.'}
    Push-Location $nsis
    try {
        & $compiler.FullName /V2 /INPUTCHARSET UTF8 "/DADDITIONALPLUGINSPATH=$Project\target\.tauri\NSIS-plugins" connect.nsi
        if($LASTEXITCODE){throw 'NSIS compatibility build failed'}
    } finally { Pop-Location }
    $installerName='Chuma-Connect-Setup.exe'
    $updateName='Chuma-Setup-x64.exe'
    $stagedInstaller=Join-Path $stage $installerName
    Copy-Item -LiteralPath "$nsis/nsis-output.exe" -Destination $stagedInstaller -Force
    Copy-Item -LiteralPath $stagedInstaller -Destination "target/release/bundle/nsis/$($meta.productName)_$($version)_x64-setup.exe" -Force
    if((Get-Item -LiteralPath $stagedInstaller).Length -lt 30MB){throw 'Package is missing the networking components.'}
    if($SignUpdate) {
        # Only the signing subprocess receives the key. Neither the command line
        # nor the updater manifest contains private information.
        $proc=[Diagnostics.ProcessStartInfo]::new()
        $proc.FileName=(Get-Command node.exe).Source
        $proc.UseShellExecute=$false
        $proc.CreateNoWindow=$true
        $proc.RedirectStandardOutput=$true
        $proc.RedirectStandardError=$true
        foreach($arg in @('node_modules/@tauri-apps/cli/tauri.js','signer','sign','--app-version',$version,$stagedInstaller)){
            $proc.ArgumentList.Add($arg)
        }
        try {
            $key=[Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($secretPath),$null,[Security.Cryptography.DataProtectionScope]::CurrentUser)
            $proc.Environment['TAURI_SIGNING_PRIVATE_KEY']=[Text.Encoding]::UTF8.GetString($key)
            $proc.Environment['TAURI_SIGNING_PRIVATE_KEY_PASSWORD']=''
            $signer=[Diagnostics.Process]::Start($proc)
            $null=$signer.StandardOutput.ReadToEndAsync()
            $null=$signer.StandardError.ReadToEndAsync()
            $signer.WaitForExit()
            if($signer.ExitCode){throw 'Error signing the update.'}
        } finally {
            $null=$proc.Environment.Remove('TAURI_SIGNING_PRIVATE_KEY')
            if($key){[Array]::Clear($key,0,$key.Length)}
            if($signer){$signer.Dispose()}
        }
        $signature=[IO.File]::ReadAllText("$stagedInstaller.sig").Trim()
        $text=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($signature))
        if(!$text.Contains($version) -or !$text.Contains('trusted comment:')){throw 'Missing signed version'}
        # Older clients allow only this exact asset URL. Both assets are identical.
        Copy-Item -LiteralPath $stagedInstaller -Destination "$stage/$updateName" -Force
        $entry=[ordered]@{signature=$signature;url="https://github.com/$repo/releases/download/v$version/$updateName"}
        $manifest=[ordered]@{
            version=$version
            notes="Chuma Connect $version"
            pub_date=[DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
            platforms=@{'windows-x86_64'=$entry}
        }
        $manifest | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath "$stage/latest.json" -Encoding utf8NoBOM
        Write-Host "Release metadata: $stage/latest.json"
    }
    $final=Join-Path $Project "dist/$installerName"
    Copy-Item -LiteralPath $stagedInstaller -Destination $final -Force
    $hash=(Get-FileHash -LiteralPath $final).Hash.ToLowerInvariant()
    "$hash  $installerName"|Set-Content -LiteralPath "$stage/SHA256SUMS.txt" -Encoding ascii
    Write-Host "Installer: $final"
    Write-Host "SHA-256 $hash"
}finally{
    $env:CARGO_ENCODED_RUSTFLAGS=$oldFlags
    $env:CARGO_NET_OFFLINE=$oldOffline
    Pop-Location
}
