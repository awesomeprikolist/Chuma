#Requires -Version 7.2
# Validate the fresh, local Windows and source archives before use.
[CmdletBinding()]
param([switch]$Native)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    $version = (Get-Content -Raw 'crates/desktop/tauri.conf.json' | ConvertFrom-Json).version
    if ($version -notmatch '^\d+\.\d+\.\d+$') {throw 'Expected X.Y.Z version'}
    $output = Join-Path $root 'dist'
    $test = Join-Path $root ('.tools/check-package-' + [Guid]::NewGuid().ToString('N'))
    $app = Join-Path $test 'Chuma'
    $src = Join-Path $test "Chuma-$version"
    $data = Join-Path $test 'test-data'
    $bin = Join-Path $output "Chuma-$version-windows-x64.zip"
    $sourceZip = Join-Path $output "Chuma-$version-source.zip"

    function Test-ChumaManifest([string]$Base) {
        $basePath = (Resolve-Path -LiteralPath $Base).Path
        $expected = @{}
        foreach ($line in (Get-Content -LiteralPath (Join-Path $Base 'SHA256SUMS.txt'))) {
            if ($line -notmatch '^([a-f0-9]{64})  ([a-z0-9./_-]+)$') {throw 'Invalid SHA256SUMS format'}
            $digest = $Matches[1]
            $rel = $Matches[2]
            $file = [IO.Path]::GetFullPath($rel,$basePath)
            if (!$file.StartsWith($basePath+'\') -or $expected.ContainsKey($rel)) {throw 'Invalid checksum path'}
            if ((Get-FileHash -LiteralPath $file).Hash -ne $digest) {throw "Hash mismatch for $rel"}
            $expected[$rel]=$true
        }
        return $expected
    }
    $artifacts=Test-ChumaManifest $output
    if (!$artifacts.ContainsKey([IO.Path]::GetFileName($bin)) -or !$artifacts.ContainsKey([IO.Path]::GetFileName($sourceZip))) {
        throw 'Missing release checksums'
    }
    New-Item -ItemType Directory -Path $test | Out-Null
    [IO.Compression.ZipFile]::ExtractToDirectory($sourceZip,$test)
    [IO.Compression.ZipFile]::ExtractToDirectory($bin,$test)
    $known=Test-ChumaManifest $app
    if ($known.Count+1 -ne (Get-ChildItem -LiteralPath $app -File -Recurse).Count) {throw 'Unexpected file in release ZIP'}
    foreach ($rel in @('Chuma.exe','chumactl.exe','runtime/sing-box.exe','runtime/xray.exe','runtime/libcronet.dll')) {
        if (!$known.ContainsKey($rel)) {throw "Missing package file $rel"}
        if ((Get-FileHash -LiteralPath "$app/$rel").Hash -ne (Get-FileHash -LiteralPath "$output/Chuma/$rel").Hash) {
            throw "Archive does not match local build for $rel"
        }
    }
    foreach ($rel in @('Cargo.lock','Cargo.toml','crates/desktop/src/main.rs','crates/ui/src/lib.rs','crates/engine/src/lib.rs','crates/model/src/lib.rs','crates/cli/src/main.rs','scripts/build.ps1','qa/package.ps1','README.md')) {
        if (!(Test-Path -LiteralPath "$src/$rel" -PathType Leaf)) {throw "Source archive missing $rel"}
    }
    $sources=Get-ChildItem -LiteralPath $src -File -Recurse
    foreach ($item in $sources) {
        $rel = [IO.Path]::GetRelativePath($src,$item.FullName).Replace('\','/')
        if ($rel -match '(^|/)(\.tools|artifacts|target|node_modules|gen|dist|runtime)/|\.(exe|dll|otf|ttf|pdb|chuma|vault|log)$') {
            throw "Unexpected source ZIP file $rel"
        }
        if ((Get-FileHash -LiteralPath $item.FullName).Hash -ne (Get-FileHash -LiteralPath "$root/$rel").Hash) {
            throw "Source archive does not match $rel"
        }
    }
    if (Select-String -Quiet -Path "$src/crates/ui/static/fonts/personal.css" -Pattern 'base64,') {throw 'Private type in public resources'}
    Write-Host "Verified $($known.Count) release files and $($sources.Count) source files."
    & "$app/chumactl.exe" doctor --data-dir $data
    if ($LASTEXITCODE) {throw 'Packaged diagnostic failed'}
    & "$app/chumactl.exe" check-tun --data-dir $data
    if ($LASTEXITCODE) {throw 'Packaged preflight failed'}
    & "$app/chumactl.exe" inspect "$src/qa/fixture.json" --data-dir $data
    if ($LASTEXITCODE) {throw 'Packaged import preview failed'}
    if ($Native) { & "$PSScriptRoot/native.ps1" -Executable "$app/Chuma.exe" }
} finally {Pop-Location}
