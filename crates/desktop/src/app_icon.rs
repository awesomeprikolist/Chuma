use chuma_engine::{Diagnostic, Engine};
use chuma_model::{AppIcon, Severity};
use tauri::{AppHandle, Manager, image::Image};

pub const TRAY_ID: &str = "chuma";

fn warn(app: &AppHandle) {
    app.state::<Engine>().log(
        Severity::Warn,
        Diagnostic::format(|lang| {
            lang.text(
                "Не удалось обновить значок приложения.",
                "Could not update the app icon.",
            )
            .into()
        }),
    );
}

// On Windows Tauri sets ICON_SMALL only. Alt+Tab and window previews can
// also use ICON_BIG. The taskbar group has its own shell property.
fn set_window(app: &AppHandle, _choice: AppIcon, image: Image<'static>) -> tauri::Result<()> {
    let window = app
        .get_webview_window("main")
        .ok_or(tauri::Error::WindowNotFound)?;
    #[cfg(windows)]
    {
        let hwnd = window.hwnd()?;
        if crate::taskbar::apply(hwnd, &app.config().identifier, _choice).is_err() {
            warn(app);
        }
    }
    window.set_icon(image)?;
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            ICON_BIG, ICON_SMALL, SendMessageW, WM_GETICON, WM_SETICON,
        };
        let hwnd = window.hwnd()?.0;
        // SAFETY: this is our own live HWND. The small HICON is borrowed from
        // the window and stays owned by Tauri. Both slots change together.
        unsafe {
            let icon = SendMessageW(hwnd, WM_GETICON, ICON_SMALL as usize, 0);
            if icon != 0 {
                SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, icon);
            }
        }
    }
    Ok(())
}

// Called on the main thread at startup, before the tray is created, and after
// a preference change. Decode the same bundled preview for both surfaces.
pub fn install(app: &AppHandle) -> tauri::Result<Image<'static>> {
    let choice = app.state::<Engine>().settings().app_icon;
    let image = match app
        .asset_resolver()
        .get(choice.asset().into())
        .and_then(|asset| Image::from_bytes(asset.bytes()).ok())
    {
        Some(image) => image,
        None => {
            warn(app);
            Image::from_bytes(include_bytes!("../icons/icon.png"))?
        }
    };
    if set_window(app, choice, image.clone()).is_err() {
        warn(app);
    }
    Ok(image)
}

pub fn refresh(app: &AppHandle) {
    let handle = app.clone();
    if app
        .run_on_main_thread(move || {
            let result = install(&handle).and_then(|image| {
                if let Some(tray) = handle.tray_by_id(TRAY_ID) {
                    tray.set_icon(Some(image))?;
                }
                Ok(())
            });
            if result.is_err() {
                warn(&handle);
            }
        })
        .is_err()
    {
        warn(app);
    }
}
