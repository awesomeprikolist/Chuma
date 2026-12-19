// The only hand-written JavaScript is the WebView2/Tauri boundary.
// The UI, state transitions and requests live in Rust.
import init from './chuma_ui.js';

const tauri = window.__TAURI__;
window.chumaInvoke = (payload) => tauri.core.invoke('exchange', { payload });
window.chumaCheckUpdate = () => tauri.core.invoke('check_app_update');
window.chumaInstallUpdate = async (version, report) => {
  const progress = new tauri.core.Channel();
  progress.onmessage = report;
  try { await tauri.core.invoke('install_app_update', { version, progress }); }
  finally { progress.onmessage = () => {}; }
};
window.chumaClipboard = async () => (await tauri.core.invoke('read_clipboard')) ?? navigator.clipboard.readText();
window.chumaBackup = (encoded) => tauri.core.invoke('save_backup', { encoded });
window.chumaRouteApps = (browse) => tauri.core.invoke('route_apps', { browse });
window.chumaWindow = (operation) => {
  const view = tauri?.window.getCurrentWindow();
  if (view && ['minimize','toggleMaximize','close','startDragging'].includes(operation)) {
    view[operation]().catch(() => {});
  }
};
init().catch(() => {
  document.getElementById('root').textContent =
    'Не удалось запустить интерфейс Chuma. Проверьте целостность сборки и версию WebView2.';
});
