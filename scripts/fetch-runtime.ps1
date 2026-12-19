#Requires -Version 7.2
<#
  Rebuild the isolated third-party networking component used by Chuma for
  Windows x64. No global installation, registry changes, or system proxy changes.
  The source, compiler, archives and outputs are pinned. A new component
  requires updating the hashes in this script AND in crates/engine/src/runtime.rs.
#>
[CmdletBinding()]
param([switch]$Offline, [switch]$Rebuild)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$base = Split-Path -Parent $PSScriptRoot
$cache = Join-Path $base '.tools'
$runtime = Join-Path $base 'runtime'
$singHash = 'e1cf3c1d5bb05f6e750dc1308420f857c0df2a862d43cd4f21100b4d835f576d'
$cronetHash = '855f9f3e493cbdc35a6f0a977b5aeeb06043e49b9a01b50dc819bd0dcceedd85'
$xrayHash = '1ca7a2cf61ba2c5d20b21a80d405b57933939751081cb289f07bd8ddf7cc3185'

function Test-ChumaHash([string]$File, [string]$Digest) {
    (Test-Path -LiteralPath $File -PathType Leaf) -and (Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash -eq $Digest
}
function Get-ChumaArchive([string]$File, [string]$Url, [string]$Digest) {
    if (Test-ChumaHash $File $Digest) {return}
    if ($Offline) {throw "Required verified archive missing or invalid at $File"}
    Write-Host "Downloading $Url"
    $part = "$File.$([guid]::NewGuid().ToString('N')).part"
    Invoke-WebRequest -Uri $Url -OutFile $part -TimeoutSec 360 -MaximumRetryCount 2
    if (!(Test-ChumaHash $part $Digest)) {throw "SHA256 mismatch for $Url. Download left unused at $part"}
    Move-Item -LiteralPath $part -Destination $File -Force
}
function Copy-ChumaVerified([string]$Source, [string]$Name, [string]$Digest) {
    if (!(Test-ChumaHash $Source $Digest)) {throw "Unexpected checksum for $Name. File has not been installed."}
    Copy-Item -LiteralPath $Source -Destination (Join-Path $runtime $Name) -Force
}
if (!$IsWindows -or [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'This script packages Windows x64 only.'
}
New-Item -ItemType Directory -Force -Path $cache,$runtime | Out-Null
if (!$Rebuild -and (Test-ChumaHash "$runtime/sing-box.exe" $singHash) -and
    (Test-ChumaHash "$runtime/libcronet.dll" $cronetHash) -and (Test-ChumaHash "$runtime/xray.exe" $xrayHash) -and
    (Test-Path -LiteralPath "$runtime/LICENSE") -and (Test-Path -LiteralPath "$runtime/LICENSE-Xray")) {
    Write-Host 'All runtime components verified.'
    return
}

Get-ChumaArchive "$cache/extended.zip" 'https://codeload.github.com/throneproj/sing-box/zip/fa289a3b5448' '31c34de67ad287280416947d3240784a47bf248c7eb904b1182646c59247ed93'
Get-ChumaArchive "$cache/go1.27.5.windows-amd64.zip" 'https://go.dev/dl/go1.27.5.windows-amd64.zip' 'd32fac0b088b92c35df5c230fd5e8a71f3b68c5196c5c53dd349cbcb989e1847'
Get-ChumaArchive "$cache/xray.zip" 'https://github.com/XTLS/Xray-core/releases/download/v26.11.9/Xray-windows-64.zip' '1262522266337b824f07beb8e1375786b437683b3890105469088f8e17e0a69d'

$work = Join-Path $cache "net-build-$([guid]::NewGuid().ToString('N').Substring(0,8))"
New-Item -ItemType Directory -Force -Path $work,"$work/src","$cache/go-tmp" | Out-Null
[IO.Compression.ZipFile]::ExtractToDirectory("$cache/go1.27.5.windows-amd64.zip", $work)
tar.exe -xf "$cache/extended.zip" -C "$work/src" --strip-components=1
if ($LASTEXITCODE) {throw 'Failed to extract core source'}
tar.exe -xf "$cache/xray.zip" -C "$work" xray.exe LICENSE
if ($LASTEXITCODE) {throw 'Failed to extract Xray'}

# Use a private Go cache. Go validates dependencies against upstream go.sum.
# Keep the environment changes inside this process invocation.
$compiler = New-Object System.Diagnostics.ProcessStartInfo
$compiler.FileName = "$work/go/bin/go.exe"
$compiler.WorkingDirectory = "$work/src"
$compiler.UseShellExecute = $false
$compiler.CreateNoWindow = $true
$vars = @{
    GOPATH="$cache/go-project"; GOMODCACHE="$cache/go-project/pkg/mod"; GOCACHE="$cache/go-build"
    GOENV='off'; GOTELEMETRY='off'; GOTELEMETRYDIR="$cache/go-telemetry"
    CGO_ENABLED='0'; GOTOOLCHAIN='local'; GOMAXPROCS='8'; GOFLAGS=''; GOWORK='off'
    GOROOT="$work/go"; GOOS='windows'; GOARCH='amd64'; GOAMD64='v1'; GOTMPDIR="$cache/go-tmp"
}
if ($Offline) {$vars.GOPROXY='off'}
foreach ($key in $vars.Keys) {$compiler.Environment[$key]=$vars[$key]}
$tags = 'with_quic,with_wireguard,with_utls,with_clash_api,with_purego,with_naive_outbound,with_openvpn,with_openconnect,with_ikev2,badlinkname,tfogo_checklinkname0'
$ld = '-X github.com/sagernet/sing-box/constant.Version=1.15-throne.fa289a3b5448 -checklinkname=0 -s -w -buildid='
foreach ($arg in @('build','-mod=readonly','-buildvcs=false','-trimpath','-ldflags',$ld,'-tags',$tags,'-o',"$work/sing-box.exe",'./cmd/sing-box')) {
    $compiler.ArgumentList.Add($arg)
}
Write-Host 'Compiling the pinned networking core...'
$child = [Diagnostics.Process]::Start($compiler)
$child.WaitForExit()
if ($child.ExitCode) {throw "Go build failed with code $($child.ExitCode)"}
$cronet = "$cache/go-project/pkg/mod/github.com/sagernet/cronet-go/lib/windows_amd64@v0.0.0-20261213052827-e565c81beeef/libcronet.dll"
Copy-ChumaVerified "$work/sing-box.exe" 'sing-box.exe' $singHash
Copy-ChumaVerified $cronet 'libcronet.dll' $cronetHash
Copy-ChumaVerified "$work/xray.exe" 'xray.exe' $xrayHash
Copy-Item -LiteralPath "$work/src/LICENSE" -Destination "$runtime/LICENSE" -Force
Copy-Item -LiteralPath "$work/LICENSE" -Destination "$runtime/LICENSE-Xray" -Force
Write-Host "All runtime components verified at $runtime"
