#Requires -Version 7.2
# Run the UI suite on a Windows desktop and check the same shell windows OBS lists.
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or !(Get-Process -Name explorer -ErrorAction SilentlyContinue)) {
    throw 'Run this check in a Windows desktop session with Explorer.'
}
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class ChumaTestTabs {
    [DllImport("user32.dll")] public static extern IntPtr GetDesktopWindow();
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    public static extern IntPtr FindWindowExW(IntPtr parent, IntPtr prev, string cls, string title);
}
'@

function Get-ChumaTabWindows {
    # EnumWindows misses these cloaked proxies. FindWindowEx also sees them.
    $desktop = [ChumaTestTabs]::GetDesktopWindow()
    $seen = [Collections.Generic.HashSet[IntPtr]]::new()
    $hwnd = [IntPtr]::Zero
    while ($true) {
        $hwnd = [ChumaTestTabs]::FindWindowExW($desktop, $hwnd, 'Windows.Internal.Shell.TabProxyWindow', 'Chuma Connect')
        if ($hwnd -eq [IntPtr]::Zero -or !$seen.Add($hwnd)) { break }
        $hwnd
    }
}

Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $before = @(Get-ChumaTabWindows)
    npm.cmd test
    if ($LASTEXITCODE) { throw 'UI tests failed.' }
    # Allow asynchronous shell teardown. Ignore stale entries from previous runs.
    Start-Sleep -Milliseconds 1000
    $added = @(Get-ChumaTabWindows | Where-Object { $_ -notin $before })
    if ($added.Count) { throw "UI tests left $($added.Count) new Chuma Connect tab windows in Explorer." }
    Write-Output 'No new Chuma Connect tab windows left in Explorer.'
} finally {
    Pop-Location
}
