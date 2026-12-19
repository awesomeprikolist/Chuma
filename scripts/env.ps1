$Project = Split-Path -Parent $PSScriptRoot
$LocalTools = Join-Path $Project '.tools'
if (Test-Path -LiteralPath "$LocalTools/rust/bin/rustc.exe") {
    $env:PATH = "$LocalTools/rust/bin;$LocalTools/gcc/bin;$LocalTools/wasm;$env:PATH"
    $env:CARGO_HOME = "$LocalTools/cargo"
    $env:CARGO_HTTP_MULTIPLEXING = "false"
}
