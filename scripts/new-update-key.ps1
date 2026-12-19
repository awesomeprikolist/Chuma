#Requires -Version 7.2
# Creates a new updater identity for a fork, never during a normal build.
# The secret never becomes an argument, a tracked file or console output.
[CmdletBinding()]
param([string]$Directory = (Join-Path $HOME '.tauri/Chuma'))
$ErrorActionPreference='Stop'
if(!$IsWindows){throw 'Use Windows for the DPAPI key store.'}
$tool = Join-Path (Split-Path -Parent $PSScriptRoot) 'node_modules/.bin/tauri.cmd'
if (!(Test-Path -LiteralPath $tool)){throw 'Install the pinned npm dependencies first.'}
New-Item -ItemType Directory -Force -Path $Directory | Out-Null
$path = Join-Path $Directory 'updater.key.dpapi'
$pub = Join-Path $Directory 'updater.pub'
if((Test-Path -LiteralPath $path) -or (Test-Path -LiteralPath $pub)){throw 'A key already exists. Never rotate it during a build.'}
try {
    $out = @(& $tool signer generate --ci 2>$null)
    if($LASTEXITCODE){throw 'Tauri key generation failed.'}
    $keys = @($out | ForEach-Object {$_.Trim()} | Where-Object {$_ -cmatch '^[A-Za-z0-9+/]{76,}={0,2}$'})
    if($keys.Count -ne 2 -or $keys[0].Length -le $keys[1].Length){throw 'Unexpected signer output.'}
    $plain = [Text.Encoding]::UTF8.GetBytes($keys[0])
    $protected = [Security.Cryptography.ProtectedData]::Protect($plain,$null,[Security.Cryptography.DataProtectionScope]::CurrentUser)
    $stream=[IO.File]::Open($path,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
    try {$stream.Write($protected)} finally {$stream.Dispose()}
    [IO.File]::WriteAllText($pub,$keys[1],[Text.UTF8Encoding]::new($false))
    Write-Output "Public key saved to $pub"
    Write-Output "Private key protected with Windows DPAPI for this user in $path"
} finally {
    if($plain){[Array]::Clear($plain,0,$plain.Length)}
    $out=$keys=$plain=$null
}
