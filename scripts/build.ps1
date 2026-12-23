#Requires -Version 7.2
<#
  Build the Rust/WASM interface first, then the native shell. Only known
  package files are zipped. User profiles and local font data never enter
  the source archive.
#>
[CmdletBinding()]
param(
    [switch]$Offline,
    [switch]$WithoutPersonalFont,
    [string]$PriestacyZip,
    [switch]$SkipArchives
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/env.ps1"
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'Windows x64 is required to package this version of Chuma.'
}

function New-ChumaZip {
    param([string]$Directory, [string[]]$Names, [string]$Prefix, [string]$Output)
    $tmp = "$Output.$([Guid]::NewGuid().ToString('N')).part"
    $base = (Resolve-Path -LiteralPath $Directory).Path
    $archive = [IO.Compression.ZipFile]::Open($tmp, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($name in ($Names | Sort-Object -Unique)) {
            $file = Get-Item -LiteralPath (Join-Path $base $name)
            if (!$file.FullName.StartsWith($base + '\') -or $file.PSIsContainer -or $file.LinkType) {
                throw "Unexpected packaging input $name"
            }
            $entry = "$Prefix/$($name.Replace('\','/'))"
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
                $archive, $file.FullName, $entry, [IO.Compression.CompressionLevel]::Optimal
            )
        }
    } finally { $archive.Dispose() }
    Move-Item -LiteralPath $tmp -Destination $Output -Force
}

$previousOffline = $env:CARGO_NET_OFFLINE
Push-Location $Project
try {
    if ($Offline) { $env:CARGO_NET_OFFLINE = 'true' }
    $version = (Get-Content -Raw 'crates/desktop/tauri.conf.json' | ConvertFrom-Json).version
    if ($version -notmatch '^\d+\.\d+\.\d+$') {throw 'Expected X.Y.Z version'}
    $output = Join-Path $Project 'dist/Chuma'
    $release = Join-Path $Project 'target/release'
    if ((Get-Process -Name 'chuma' -ErrorAction SilentlyContinue) | Where-Object { $_.Path -eq "$output\Chuma.exe" }) {
        throw 'Close this copy of Chuma before rebuilding.'
    }
    & "$PSScriptRoot/fetch-runtime.ps1" -Offline:$Offline
    & "$PSScriptRoot/ui.ps1" -PriestacyZip $PriestacyZip -WithoutPersonalFont:$WithoutPersonalFont
    cargo build --locked --release --jobs 8 -p chuma -p chumactl
    if ($LASTEXITCODE) {throw 'Desktop build failed'}
    $loader = Join-Path $release 'WebView2Loader.dll'
    $loaderExpected = '86545B66CDB0603BC26B626FB9AD610CB6E71F28D468F5EA66DF23B03DDA96D5'
    if (Test-Path -LiteralPath $loader) {
        if ((Get-FileHash -LiteralPath $loader).Hash -ne $loaderExpected) {throw 'Unexpected WebView2 loader'}
    } elseif (rustc -vV | Select-String 'host: x86_64-pc-windows-gnu') {
        throw 'Missing WebView2Loader.dll for GNU build'
    }
    $files = [ordered]@{
        'Chuma.exe' = "$release/chuma.exe"
        'chumactl.exe' = "$release/chumactl.exe"
        'README.md' = 'README.md'
        'README.en.md' = 'README.en.md'
        'LICENSE' = 'LICENSE'
        'docs/COMPATIBILITY.md' = 'docs/COMPATIBILITY.md'
        'docs/THIRD-PARTY.md' = 'docs/THIRD-PARTY.md'
        'docs/DEVELOPMENT.md' = 'docs/DEVELOPMENT.md'
        'docs/screens/home.png' = 'docs/screens/home.png'
        'docs/screens/home-en.png' = 'docs/screens/home-en.png'
        'docs/screens/routes.png' = 'docs/screens/routes.png'
    }
    if (Test-Path -LiteralPath $loader) { $files['WebView2Loader.dll'] = $loader }
    # Explorer caches taskbar icons by resource path and index. Keep a distinct
    # multi-resolution file for each choice, including the default after upgrades.
    $files['app-icons/connect/onyx.ico'] = 'crates/desktop/icons/icon.ico'
    foreach ($name in @('ruby','burgundy','garnet','ivory','sapphire','malachite','plum')) {
        $files["app-icons/connect/$name.ico"] = "crates/desktop/icons/variants/$name.ico"
    }
    foreach ($item in @('sing-box.exe','xray.exe','libcronet.dll','LICENSE','LICENSE-Xray')) {
        $files["runtime/$item"] = "runtime/$item"
    }
    foreach ($item in (Get-ChildItem -LiteralPath licenses -Filter '*.txt' -File)) {
        $files["licenses/$($item.Name)"] = $item.FullName
    }
    foreach ($entry in $files.GetEnumerator()) {
        $path = Join-Path $output $entry.Key
        New-Item -ItemType Directory -Force (Split-Path -Parent $path) | Out-Null
        Copy-Item -LiteralPath $entry.Value -Destination $path -Force
    }
    $checksums = foreach ($name in $files.Keys) {
        $digest = (Get-FileHash -LiteralPath (Join-Path $output $name)).Hash.ToLowerInvariant()
        "$digest  $name"
    }
    $checksums | Set-Content -Encoding ascii "$output/SHA256SUMS.txt"
    $qaDir = Join-Path $Project '.tools/package-doctor'
    & "$output/chumactl.exe" doctor --data-dir $qaDir
    if ($LASTEXITCODE) {throw 'Packaged client diagnostics failed'}
    if (!$SkipArchives) {
        $win = Join-Path $Project "dist/Chuma-$version-windows-x64.zip"
        $src = Join-Path $Project "dist/Chuma-$version-source.zip"
        New-ChumaZip -Directory $output -Names (@($files.Keys) + 'SHA256SUMS.txt') -Prefix 'Chuma' -Output $win
        $sources = @('Cargo.toml','Cargo.lock','.gitignore','package.json','package-lock.json','LICENSE','README.md','README.en.md')
        # Limit the allowlist to source files, bundled public artwork, licensed
        # type, test fixtures and notices. No compiled frontend or Tauri output.
        $roots = @('assets','docs','licenses','scripts','qa','crates')
        foreach ($file in (Get-ChildItem -LiteralPath $roots -File -Recurse)) {
            $rel = [IO.Path]::GetRelativePath($Project,$file.FullName).Replace('\','/')
            if ($rel -match '^(qa/artifacts|crates/desktop/gen|crates/ui/dist)/') {continue}
            if ($file.Extension -notin @('.rs','.toml','.css','.woff2','.ico','.svg','.png','.manifest','.html','.js','.mjs','.ps1','.nsh','.md','.txt','.json')) {continue}
            if ($rel -match '^qa/' -and $rel -notmatch '^qa/([\w-]+\.(mjs|ps1)|fixture\.json)$') {continue}
            if ($rel -like 'crates/ui/static/fonts/*' -and $file.Name -notmatch '^(manrope-.*\.woff2|allison-latin-400-normal\.woff2|type\.css|personal\.css)$') {continue}
            $sources += $rel
        }
        New-ChumaZip -Directory $Project -Names $sources -Prefix "Chuma-$version" -Output $src
        $win,$src | ForEach-Object {
            (Get-FileHash -LiteralPath $_).Hash.ToLowerInvariant() + '  ' + [IO.Path]::GetFileName($_)
        } | Set-Content -Encoding ascii 'dist/SHA256SUMS.txt'
        Write-Host "Created $win and $src"
    }
    Write-Host "Ready: $output/Chuma.exe"
} finally {
    $env:CARGO_NET_OFFLINE = $previousOffline
    Pop-Location
}
