#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Native shell. The UI can request typed operations, never arbitrary file paths,
//! process execution or remote web access. All network I/O lives in the engine.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use chuma_engine::{Engine, Result};
use chuma_model::{MAX_BACKUP, Request, Severity};
use std::io::Write;
use tauri::{
    AppHandle, Manager, RunEvent, WindowEvent,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::ManagerExt;
mod applications;
mod clipboard;
mod releases;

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
            return Err("Дождитесь завершения обновления Chuma.".into());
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
        let response = result?;
        serde_json::to_string(&response).map_err(|_| "Ошибка чтения ответа.".into())
    })
    .await
    .map_err(|_| "Внутренняя ошибка рабочего потока.")?
}

#[tauri::command]
async fn save_backup(encoded: String) -> Result<bool> {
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
            .set_title("Сохранить резервную копию Chuma")
            .set_file_name("Chuma.chuma")
            .add_filter("Chuma", &["chuma"])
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

fn tray(app: &AppHandle) -> tauri::Result<()> {
    let item = |id: &str, title: &str| MenuItem::with_id(app, id, title, true, None::<&str>);
    let open = item("open", "Открыть Chuma")?;
    let start = item("connect", "Подключить выбранный сервер")?;
    let stop = item("disconnect", "Отключить")?;
    let update = item("refresh", "Обновить подписки")?;
    let quit = item("quit", "Выйти")?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &start, &stop, &update, &sep, &quit])?;
    TrayIconBuilder::new()
        .menu(&menu)
        .icon(tauri::image::Image::from_bytes(include_bytes!(
            "../icons/icon.png"
        ))?)
        .tooltip("Chuma")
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
    Ok(())
}

fn run() -> std::result::Result<(), Box<dyn std::error::Error>> {
    tauri::Builder::default()
        .manage(releases::Releases::default())
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .setup(|app| {
            let service = Engine::open_default().map_err(std::io::Error::other)?;
            app.manage(service.clone());
            let has_tray = tray(app.handle()).is_ok();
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
            if let WindowEvent::CloseRequested { api, .. } = event
                && let Some(service) = window.try_state::<Engine>()
                && service.settings().tray
                && window.hide().is_ok()
            {
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            exchange,
            save_backup,
            releases::check_app_update,
            releases::install_app_update,
            clipboard::read_clipboard,
            applications::route_apps
        ])
        .build(tauri::generate_context!())?
        .run(|app, event| {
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
        let text = format!("Не удалось открыть Chuma.\n{error}");
        #[cfg(debug_assertions)]
        eprintln!("{text}");
        rfd::MessageDialog::new()
            .set_title("Chuma")
            .set_level(rfd::MessageLevel::Error)
            .set_description(text)
            .show();
    }
}
