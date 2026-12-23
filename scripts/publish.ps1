#Requires -Version 7.2
<#
    Publish an already tested and signed release from a clean, pushed commit.
    Upload the installer and metadata to one draft, verify their hashes on
    GitHub, then publish. An existing tag/release is never overwritten.
#>
[CmdletBinding()]
param([string]$NotesFile)
$ErrorActionPreference='Stop'
. "$PSScriptRoot/env.ps1"
Push-Location $Project
try{
    $gh=Join-Path $Project '.tools/gh/bin/gh.exe'
    if(!(Test-Path -LiteralPath $gh)){$gh=(Get-Command gh.exe).Source}
    $conf=Get-Content 'crates/desktop/tauri.conf.json' -Raw |ConvertFrom-Json
    $version=$conf.version
    if($version -notmatch '^\d+\.\d+\.\d+$' -or
       $conf.plugins.updater.endpoints[0] -cnotmatch '^https://github\.com/([a-zA-Z0-9._-]+/[a-zA-Z0-9._-]+)/releases/latest/download/latest\.json$'){throw 'Invalid channel.'}
    $repo=$Matches[1]
    $tag="v$version"
    $stage=Join-Path $Project ".tools/release/$version"
    $setup=Join-Path $Project 'dist/Chuma-Connect-Setup.exe'
    $legacy=Join-Path $stage 'Chuma-Setup-x64.exe'
    $meta=Join-Path $stage 'latest.json'
    $manifest=Get-Content -LiteralPath $meta -Raw|ConvertFrom-Json
    if($manifest.version -ne $version -or
       $manifest.platforms.'windows-x86_64'.url -cne "https://github.com/$repo/releases/download/$tag/Chuma-Setup-x64.exe"){throw 'Wrong release manifest.'}
    $hash=(Get-FileHash -LiteralPath $setup).Hash.ToLowerInvariant()
    if((Get-Content -LiteralPath "$stage/SHA256SUMS.txt") -ne "$hash  Chuma-Connect-Setup.exe" -or
       (Get-FileHash -LiteralPath $legacy).Hash -ne $hash){throw 'Installer hash mismatch'}
    $dirty=git status --porcelain=v1
    if($LASTEXITCODE -or $dirty){throw 'Commit changes before publishing.'}
    $sha=git rev-parse HEAD
    if($LASTEXITCODE -or $sha -notmatch '^[a-f0-9]{40}$'){throw 'Unknown commit.'}
    $remote=& $gh api "repos/$repo/commits/main" --jq .sha
    if($LASTEXITCODE -or $remote -cne $sha){throw 'Push the tested commit to main first.'}
    $releases=& $gh api "repos/$repo/releases?per_page=100" --jq '.[].tag_name'
    if($LASTEXITCODE -or $releases -contains $tag){throw 'Cannot create this release. Check existing releases.'}
    foreach($published in $releases){
        if($published -match '^v(\d+\.\d+\.\d+)$' -and [version]$Matches[1] -ge [version]$version){throw 'A newer or equal version already exists.'}
    }
    $tags=& $gh api "repos/$repo/git/matching-refs/tags/$tag" --jq '.[].ref'
    if($LASTEXITCODE -or $tags -contains "refs/tags/$tag"){throw 'Use a new tag.'}
    cargo test --locked -p chuma --features release-check verify_local_release
    if($LASTEXITCODE){throw 'Local updater check failed.'}
    $notes=if($NotesFile){Get-Content -LiteralPath $NotesFile -Raw}else{"Chuma Connect $version для Windows x64"}
    $body=Join-Path $stage 'release.md'
    @($notes.Trim(),'','Для установки скачайте **Chuma-Connect-Setup.exe**. Для автообновления прежних версий доступны идентичный файл Chuma-Setup-x64.exe и манифест latest.json.','','SHA-256','',('    '+$hash)) | Set-Content -LiteralPath $body -Encoding utf8NoBOM
    & $gh release create $tag $setup $legacy $meta --repo $repo --draft --target $sha --title "Chuma Connect $version" --notes-file $body
    if($LASTEXITCODE){throw 'Release upload failed.'}
    $draft=& $gh api "repos/$repo/releases?per_page=100" | ConvertFrom-Json | ForEach-Object {$_} | Where-Object {$_.tag_name -ceq $tag}
    if($LASTEXITCODE -or !$draft.draft -or $draft.assets.Count -ne 3){throw 'Unexpected draft state.'}
    foreach($path in $setup,$legacy,$meta){
        $asset=$draft.assets |Where-Object {$_.name -ceq [IO.Path]::GetFileName($path)}
        if(!$asset -or $asset.digest -ne ('sha256:'+(Get-FileHash -LiteralPath $path).Hash)){throw 'GitHub asset hash mismatch. Draft left unpublished.'}
    }
    & $gh release edit $tag --repo $repo --draft=false --latest
    if($LASTEXITCODE){throw 'Unable to publish the verified draft.'}
    & $gh release view $tag --repo $repo --json url,tagName,isDraft,isPrerelease
    if($LASTEXITCODE){throw 'Publication could not be verified.'}
}finally{Pop-Location}
