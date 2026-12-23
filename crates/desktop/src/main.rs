#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Native shell. The UI can request typed operations, never arbitrary file paths,
//! process execution or remote web access. All network I/O lives in the engine.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use chuma_engine::Engine;
use chuma_model::{Language, MAX_BACKUP, Request, Severity};
use std::io::Write;
use tauri::{
    AppHandle, Manager, RunEvent, WindowEvent,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::ManagerExt;
mod app_icon;
mod applications;
mod clipboard;
mod releases;
#[cfg(windows)]
mod taskbar;

type Result<T> = std::result::Result<T, String>;

#[tauri::command]
fn ui_language(service: tauri::State<'_, Engine>) -> &'static str {
    service.settings().language.code()
}

#[cfg(any(windows, test))]
fn first_run_language(installer: Option<&str>, system: u16) -> Language {
    // NSIS stores the chosen language as a decimal Windows LANGID.
    // The low ten bits identify the primary language across regions.
    match installer {
        Some("1033") => Language::English,
        Some("1049") => Language::Russian,
        _ if system & 0x03ff == 0x09 => Language::English,
        _ => Language::Russian,
    }
}

fn initial_language() -> Language {
    #[cfg(windows)]
    {
        // This read-only preference applies only before the first profile is saved.
        let installer = windows_registry::CURRENT_USER
            .open(r"Software\awesomeprikolist\Chuma")
            .and_then(|key| key.get_string("Installer Language"))
            .ok();
        // SAFETY: this Windows function takes no arguments and returns a LANGID.
        let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
        first_run_language(installer.as_deref(), id)
    }
    #[cfg(not(windows))]
    Language::Russian
}

#[tauri::command]
async fn exchange(
    app: AppHandle,
    service: tauri::State<'_, Engine>,
    payload: String,
) -> Result<String> {
    if payload.len() > MAX_BACKUP * 2 {
        return Err("Слишком большой запрос.".into());
    }
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let request: Request =
            serde_json::from_str(&payload).map_err(|_| "Неизвестный запрос к клиенту.")?;
        if app.state::<releases::Releases>().installing()
            && !matches!(request, Request::Poll { .. } | Request::Disconnect)
        {
            return Err("Дождитесь завершения обновления Chuma Connect.".into());
        }
        let mut rollback = None;
        if let Request::Configure(settings) = &request {
            let previous = service.settings().autostart;
            if settings.autostart != previous {
                let manager = app.autolaunch();
                if settings.autostart {
                    manager.enable()
                } else {
                    manager.disable()
                }
                .map_err(|_| "Не удалось изменить автозапуск.")?;
                rollback = Some(previous)
            }
        }
        let affects_shell = matches!(
            request,
            Request::SetLanguage(_)
                | Request::SetAppIcon(_)
                | Request::Configure(_)
                | Request::Restore { .. }
        );
        let before = affects_shell.then(|| service.settings());
        let result = service.handle(request);
        if result.is_err()
            && let Some(enabled) = rollback
        {
            let manager = app.autolaunch();
            let _ = if enabled {
                manager.enable()
            } else {
                manager.disable()
            };
        }
        let response =
            result.map_err(|error| error.translated(service.settings().language).to_owned())?;
        if let Some(before) = before {
            let current = service.settings();
            if before.language != current.language
                && let Some(items) = app.try_state::<TrayItems>()
            {
                items.localize(current.language);
            }
            if before.app_icon != current.app_icon {
                app_icon::refresh(&app);
            }
        }
        serde_json::to_string(&response).map_err(|_| "Ошибка чтения ответа.".into())
    })
    .await
    .map_err(|_| "Внутренняя ошибка рабочего потока.")?
}

#[tauri::command]
async fn save_backup(encoded: String, service: tauri::State<'_, Engine>) -> Result<bool> {
    let language = service.settings().language;
    if encoded.len() > MAX_BACKUP.div_ceil(3) * 4 {
        return Err("Превышен размер файла.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let content = STANDARD
            .decode(encoded)
            .map_err(|_| "Некорректный архив.")?;
        if !content.starts_with(b"CHUMA001") {
            return Err("Неверный формат резервной копии.".into());
        }
        let Some(mut path) = rfd::FileDialog::new()
            .set_title(language.text(
                "Сохранить резервную копию Chuma Connect",
                "Save Chuma Connect backup",
            ))
            .set_file_name("Chuma Connect.chuma")
            .add_filter("Chuma Connect", &["chuma"])
            .save_file()
        else {
            return Ok(false);
        };
        if path.extension().is_none() {
            path.set_extension("chuma");
        }
        if path
            .extension()
            .and_then(|s| s.to_str())
            .is_none_or(|s| !s.eq_ignore_ascii_case("chuma"))
        {
            return Err("Для резервной копии выберите расширение .chuma.".into());
        }
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|_| "Выберите новое имя файла и папку с правом записи.".to_string())?;
        file.write_all(&content)
            .and_then(|_| file.sync_all())
            .map_err(|_| "Не удалось записать резервную копию.")?;
        Ok(true)
    })
    .await
    .map_err(|_| "Не удалось сохранить копию.")?
}

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn tray_labels(language: Language) -> [&'static str; 5] {
    [
        language.text("Открыть Chuma Connect", "Open Chuma Connect"),
        language.text("Подключить выбранный сервер", "Connect to selected server"),
        language.text("Отключить", "Disconnect"),
        language.text("Обновить подписки", "Refresh subscriptions"),
        language.text("Выйти", "Quit"),
    ]
}

struct TrayItems([MenuItem<tauri::Wry>; 5]);

impl TrayItems {
    fn localize(&self, language: Language) {
        for (item, caption) in self.0.iter().zip(tray_labels(language)) {
            let _ = item.set_text(caption);
        }
    }
}

fn tray(app: &AppHandle, image: tauri::image::Image<'static>) -> tauri::Result<()> {
    let item = |id: &str, title: &str| MenuItem::with_id(app, id, title, true, None::<&str>);
    let titles = tray_labels(app.state::<Engine>().settings().language);
    let open = item("open", titles[0])?;
    let start = item("connect", titles[1])?;
    let stop = item("disconnect", titles[2])?;
    let update = item("refresh", titles[3])?;
    let quit = item("quit", titles[4])?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &start, &stop, &update, &sep, &quit])?;
    TrayIconBuilder::with_id(app_icon::TRAY_ID)
        .menu(&menu)
        .icon(image)
        .tooltip("Chuma Connect")
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|icon, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                show(icon.app_handle())
            }
        })
        .on_menu_event(|app, event| {
            let service = app.state::<Engine>().inner().clone();
            let action = event.id.as_ref().to_string();
            if app.state::<releases::Releases>().installing()
                && matches!(action.as_str(), "connect" | "refresh")
            {
                show(app);
                return;
            }
            match action.as_str() {
                "open" => show(app),
                "quit" => {
                    service.shutdown();
                    app.exit(0);
                }
                _ => {
                    let handle = app.clone();
                    std::thread::spawn(move || {
                        let result = match action.as_str() {
                            "connect" => service.connect_selected(),
                            "disconnect" => service.handle(Request::Disconnect),
                            "refresh" => service.handle(Request::Update { source: None }),
                            _ => return,
                        };
                        if let Err(e) = result {
                            service.log(Severity::Warn, e);
                            show(&handle);
                        }
                    });
                }
            }
        })
        .build(app)?;
    app.manage(TrayItems([open, start, stop, update, quit]));
    Ok(())
}

fn run() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let context = tauri::generate_context!();
    #[cfg(windows)]
    taskbar::identify(&context.config().identifier);
    tauri::Builder::default()
        .manage(releases::Releases::default())
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name("Chuma")
                .build(),
        )
        .setup(|app| {
            let language = initial_language();
            let service = Engine::open_default_with_language(language)
                .map_err(|error| std::io::Error::other(error.translated(language).to_owned()))?;
            app.manage(service.clone());
            let has_tray = app_icon::install(app.handle())
                .and_then(|image| tray(app.handle(), image))
                .is_ok();
            // Let Explorer see the saved icon on the very first taskbar button.
            app.get_webview_window("main")
                .ok_or(tauri::Error::WindowNotFound)?
                .show()?;
            service.desktop(has_tray, app.autolaunch().is_enabled().ok());
            if !has_tray {
                service.log(
                    Severity::Warn,
                    "Значок в области уведомлений недоступен. Закрытие окна завершит работу.",
                );
            }
            service.start_worker();
            if service.settings().auto_connect && service.snapshot().selected.is_some() {
                std::thread::spawn(move || {
                    if let Err(e) = service.connect_selected() {
                        service.log(Severity::Warn, e)
                    }
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if let Some(service) = window.try_state::<Engine>()
                    && service.settings().tray
                    && window.hide().is_ok()
                {
                    api.prevent_close();
                    return;
                }
                #[cfg(windows)]
                if let Ok(hwnd) = window.hwnd() {
                    taskbar::clear(hwnd);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            exchange,
            ui_language,
            save_backup,
            releases::check_app_update,
            releases::install_app_update,
            clipboard::read_clipboard,
            applications::route_apps
        ])
        .build(context)?
        .run(|app, event| {
            #[cfg(windows)]
            if matches!(event, RunEvent::ExitRequested { .. })
                && let Some(window) = app.get_webview_window("main")
                && let Ok(hwnd) = window.hwnd()
            {
                taskbar::clear(hwnd);
            }
            if matches!(event, RunEvent::ExitRequested { .. } | RunEvent::Exit)
                && let Some(engine) = app.try_state::<Engine>()
            {
                engine.shutdown();
            }
        });
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        let text = match initial_language() {
            Language::Russian => format!("Не удалось открыть Chuma Connect.\n{error}"),
            Language::English => format!("Couldn’t open Chuma Connect.\n{error}"),
        };
        #[cfg(debug_assertions)]
        eprintln!("{text}");
        rfd::MessageDialog::new()
            .set_title("Chuma Connect")
            .set_level(rfd::MessageLevel::Error)
            .set_description(text)
            .show();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_run_respects_the_installer_then_windows() {
        assert_eq!(first_run_language(Some("1033"), 1049), Language::English);
        assert_eq!(first_run_language(Some("1049"), 1033), Language::Russian);
        assert_eq!(first_run_language(None, 2057), Language::English);
        assert_eq!(first_run_language(Some("unknown"), 1049), Language::Russian);
    }

    #[test]
    fn tray_actions_keep_the_same_order_in_both_languages() {
        assert_eq!(
            tray_labels(Language::English),
            [
                "Open Chuma Connect",
                "Connect to selected server",
                "Disconnect",
                "Refresh subscriptions",
                "Quit"
            ]
        );
        assert_eq!(
            tray_labels(Language::Russian),
            [
                "Открыть Chuma Connect",
                "Подключить выбранный сервер",
                "Отключить",
                "Обновить подписки",
                "Выйти"
            ]
        );
    }
}
