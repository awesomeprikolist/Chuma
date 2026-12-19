#Requires -Version 7.2
[CmdletBinding()]
param(
    [string]$PriestacyZip,
    [switch]$WithoutPersonalFont,
    [switch]$AssetsOnly
)

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/env.ps1"
Push-Location $Project
try {
    if (!$AssetsOnly) {
        cargo build --locked --release --target wasm32-unknown-unknown -p chuma-ui
        if ($LASTEXITCODE) {throw 'WebAssembly build failed'}
        wasm-bindgen --target web --out-dir crates/ui/dist --no-typescript target/wasm32-unknown-unknown/release/chuma_ui.wasm
        if ($LASTEXITCODE) {throw 'Use wasm-bindgen-cli 0.2.130'}
    }
    $out = Join-Path $Project 'crates/ui/dist'
    New-Item -ItemType Directory -Force $out | Out-Null
    Copy-Item -Path 'crates/ui/static/*' -Destination $out -Recurse -Force
    $font = Join-Path $Project '.tools/type/Priestacy.otf'
    $expectedFont = '3C30C5AB529AA7E075CEBFA6EF31158FA996D26BA7D7DD0B912F5EE4DDC2DC84'
    if ($PriestacyZip -and !$WithoutPersonalFont) {
        $zip = [IO.Compression.ZipFile]::OpenRead((Get-Item -LiteralPath $PriestacyZip).FullName)
        try {
            $entry = $zip.GetEntry('Priestacy.otf')
            if (!$entry -or $entry.Length -gt 2MB) {throw 'Priestacy.otf is not in the archive'}
            $stream = $entry.Open()
            try { $actualFont = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream)) }
            finally { $stream.Dispose() }
            if ($actualFont -ne $expectedFont) {throw 'Unexpected font in the archive. Local cache left unchanged.'}
            New-Item -ItemType Directory -Force (Split-Path -Parent $font) | Out-Null
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$font,$true)
        } finally {$zip.Dispose()}
    }
    if (!$WithoutPersonalFont -and (Test-Path -LiteralPath $font)) {
        if ((Get-FileHash -LiteralPath $font).Hash -ne $expectedFont) {
            throw 'Unexpected font. Use the original Priestacy.otf archive or -WithoutPersonalFont.'
        }
        # The private typeface is embedded only in the generated, personal CSS.
        # Overwriting it from static/ on every build also clears any prior embedding.
        $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($font))
        $css = (Get-Content -Raw 'crates/ui/static/fonts/personal.css').Replace("local('Priestacy'), local('Priestacy Regular')", "url('data:font/otf;base64,$data') format('opentype')")
        [IO.File]::WriteAllText("$out/fonts/personal.css", $css)
        Write-Host 'Priestacy loaded from the supplied archive for personal use.'
    }
} finally {Pop-Location}
