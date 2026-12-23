# Chuma Connect

English · [Русский](README.md)

**[Download for Windows x64](https://github.com/awesomeprikolist/Chuma/releases/latest/download/Chuma-Connect-Setup.exe)** · [Releases](https://github.com/awesomeprikolist/Chuma/releases) · [Build guide in Russian](docs/DEVELOPMENT.md)

Chuma Connect is a Rust desktop client for sing-box and Xray. Bring your own subscription or server configuration, choose which apps and sites use the proxy, and check latency and traffic.

![Connection screen with sample servers](docs/screens/home-en.png)

## Choose a language

Click **EN** on the welcome screen or select **Настройки → Язык → English**. To switch back, choose **Settings → Language → Русский**. Chuma Connect saves your choice immediately and updates the interface and tray menu without interrupting the connection. Server names, subscription names and custom rules stay as you entered them.

Existing profiles from 0.1.3 keep Russian. A new profile uses the language selected in the installer. If that preference is unavailable, Chuma Connect uses English on English-language Windows and Russian otherwise.

## Connect

1. Close any running copy of Chuma Connect, including the tray app. Run `Chuma-Connect-Setup.exe` and open Chuma Connect from the Start menu. The installer includes both network cores. The Microsoft bootstrapper needs internet access if WebView2 is missing.
2. Copy your HTTPS subscription link or `vless://` URI and click **From clipboard**. Chuma Connect adds recognized servers immediately or shows a preview if any entries need your attention. You can also paste into **Subscription or server link** and click **Add**, or choose **From file**. The input shows the entire link, including any access token. Keep it out of screenshots.
3. Choose a server and connection mode, then click **Connect**. Disconnect before switching modes.

| Mode | When to use it |
| --- | --- |
| System proxy | The default for apps that follow the Windows proxy settings. Chuma Connect restores the previous settings on disconnect if it still controls them. |
| VPN · TUN | For apps that ignore the Windows proxy. Exit Chuma Connect completely and run it as administrator to use a virtual adapter. |

**Settings → Connection → Check TUN** checks privileges, port availability and the core configuration without creating an adapter. **Connected** means a test request through the selected server succeeded. Individual apps may take different routes.

Click **Paste** above the server list to add a subscription from the clipboard. In a narrow window, **Add** opens a menu with subscription, configuration, manual entry, file and QR code options. **Ctrl + I** opens the import dialog directly. Use **Sources** to manage subscriptions, refresh intervals and provider-reported quotas. Exported configurations and QR codes can contain credentials.

If you select another server while connected, **Current** marks the active connection and **Next** marks the server that will be selected after you disconnect. The number on **Test** counts checked servers. If none are checked, it counts every server matching the current filters, including those beyond the visible rows.

## Route traffic

In **Routes**, open the profile menu to choose **Direct**, **Via proxy** or **Bypass Russia**. Each mode keeps its own exceptions. Custom profiles appear with both directions in the same list.

**Bypass Russia** connects directly to local networks and Russian IPs and domains in four bundled rule sets. Other traffic uses the proxy. Your exceptions take priority. Switching to a different profile while connected requires **Apply and reconnect**.

| Default | Unmatched traffic | New exception |
| --- | --- | --- |
| Direct | Direct connection | Via proxy |
| Via proxy | Selected server | Direct |
| Bypass Russia | Selected server | Direct |

- **Apps** searches open windows, Start menu shortcuts and registered executables. Type part of a name and press Enter to add a unique match or Tab to complete its name. You can also choose an executable or enter process names. Rules match executable names, including other processes with the same name.
- **IP addresses** accepts IPv4, IPv6 and subnets such as `192.0.2.0/24`. Use **Add rule** for domains, ports and protocols.
- The first enabled match wins. To reach a local printer directly, turn on **Bypass proxy for LAN**.

Switching the default applies immediately to new connections in a saved profile. Existing connections keep their previous route. After editing rules, choose **Save** or **Apply and reconnect**. Reconnecting briefly interrupts the tunnel.

## App icon

Choose one of eight Chuma Connect logo colors in **Settings → General → App icon**. The window, tray and unpinned taskbar button update immediately. If Windows keeps the previous color on a pinned button, right-click it and choose **Unpin from taskbar**. The app remembers your choice across restarts and theme changes. The executable and installer use Onyx, light lettering on a black background. Chuma Connect preserves custom icons you set in a shortcut’s properties.

Switches and menus on all Settings tabs take effect immediately. Press Enter or leave the field to apply the port, MTU, DNS server or test URL. If a value is invalid, Chuma Connect explains the problem and restores the previous value.

Chuma Connect enables animations by default regardless of your Windows settings. To disable them, go to **Settings → General** and turn off **Smooth transitions** below the app icons. Chuma Connect saves your choice immediately. Keyboard shortcuts still take effect instantly.

## Get updates

Select **Check for updates** at the bottom of **Settings → General**. If a new version is available, Chuma Connect opens a dialog right away. The button stays in the same place. If you have unsaved changes, the dialog explains what to finish before installing.

Chuma Connect also checks GitHub at startup and every 30 minutes. Background prompts wait until you finish editing or importing.

- **Update now** downloads the installer, verifies its signature and version, and restarts Chuma Connect after installation. Profiles and preferences are preserved.
- **Disconnect and update** keeps the connection active until verification succeeds.
- **Later** hides the offer for this version until the next launch. To reopen it, choose **Update** in the same row at the bottom of **Settings → General**.

When upgrading from 0.1.3, use **Настройки → Основные → Проверить обновления → Обновить** once or download the installer directly. Only the setup executable is needed for manual installation. The app reads `latest.json` automatically. The installer has no Windows Authenticode certificate. Each release includes a SHA-256 checksum.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| Ctrl + I | Advanced import |
| Ctrl + V | Paste into a field or quickly import from the Connection screen |
| Ctrl + F | Find a server |
| Ctrl + U | Refresh sources |
| Ctrl + Enter | Connect or disconnect |
| Ctrl + , | Open Settings |
| Esc | Close a dialog or clear search |

## Backups and command line

Windows DPAPI protects the profile at `%LOCALAPPDATA%\Chuma\profiles.vault` for the current Windows user. Use **Settings → Advanced → Backup** to create a password-protected `.chuma` file before moving to another computer. Restoring a backup replaces the current profile after confirmation.

`chumactl.exe` uses the same profile. Quit the tray app first or pass a separate `--data-dir`. Use `./chumactl.exe language en` or `./chumactl.exe language ru` to change the saved language. Run `./chumactl.exe --help` for all commands.

[Compatibility notes in Russian](docs/COMPATIBILITY.md) · [Third-party notices](docs/THIRD-PARTY.md) · [License](LICENSE)
