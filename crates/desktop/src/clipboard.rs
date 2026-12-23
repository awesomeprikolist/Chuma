//! Read plain text once per explicit Paste action. Avoid WebView permission
//! prompts and leave both clipboard contents and history untouched.
use crate::Result;
#[cfg(windows)]
use chuma_model::MAX_INPUT;

#[tauri::command]
pub async fn read_clipboard(window: tauri::WebviewWindow) -> Result<Option<String>> {
    // The WebView itself has keyboard focus while its parent is the active
    // top-level window. Check the latter directly when the user clicks Paste.
    #[cfg(windows)]
    let active = window.hwnd().is_ok_and(|hwnd| {
        // SAFETY: compare opaque handles without dereferencing either.
        !hwnd.0.is_null()
            && hwnd.0
                == unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() }
    });
    #[cfg(not(windows))]
    let active = window.is_focused().unwrap_or(false);
    if window.label() != "main" || !active {
        return Err("Для вставки вернитесь в окно Chuma Connect.".into());
    }
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(read_text)
            .await
            .map_err(|_| "Не удалось прочитать буфер обмена.")?
            .map(Some)
    }
    #[cfg(not(windows))]
    Ok(None)
}

#[cfg(windows)]
fn decode(data: &[u16]) -> Result<String> {
    let len = data
        .iter()
        .position(|c| *c == 0)
        .ok_or("В буфере обмена некорректный текст.")?;
    let text =
        String::from_utf16(&data[..len]).map_err(|_| "В буфере обмена некорректный текст.")?;
    if text.len() > MAX_INPUT {
        return Err("Размер подписки превышает 8 МБ.".into());
    }
    if text.trim().is_empty() {
        return Err("В буфере обмена нет текста.".into());
    }
    Ok(text)
}

#[cfg(windows)]
fn read_text() -> Result<String> {
    use windows_sys::Win32::System::{
        DataExchange::{
            CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
        },
        Memory::{GlobalLock, GlobalSize, GlobalUnlock},
        Ole::CF_UNICODETEXT,
    };
    struct Open;
    impl Drop for Open {
        fn drop(&mut self) {
            // SAFETY: this guard exists only after a successful OpenClipboard.
            unsafe {
                CloseClipboard();
            }
        }
    }
    // SAFETY: clipboard ownership stays with Windows. Read a bounded number
    // of UTF-16 units while locked, then release the memory before closing it.
    unsafe {
        let _open = (0..6)
            .find_map(|attempt| {
                if attempt != 0 {
                    std::thread::sleep(std::time::Duration::from_millis(20))
                }
                if OpenClipboard(std::ptr::null_mut()) != 0 {
                    Some(Open)
                } else {
                    None
                }
            })
            .ok_or("Буфер обмена занят. Повторите вставку.")?;
        let format = CF_UNICODETEXT as u32;
        if IsClipboardFormatAvailable(format) == 0 {
            return Err("В буфере обмена нет текста.".into());
        }
        let data = GetClipboardData(format);
        if data.is_null() {
            return Err("Не удалось прочитать буфер обмена.".into());
        }
        let size = GlobalSize(data) / std::mem::size_of::<u16>();
        if size == 0 {
            return Err("В буфере обмена нет текста.".into());
        }
        // Allocations may contain extra padding after the terminating NUL.
        let ptr = GlobalLock(data).cast::<u16>();
        if ptr.is_null() {
            return Err("Не удалось прочитать буфер обмена.".into());
        }
        let data_view = std::slice::from_raw_parts(ptr, size.min(MAX_INPUT + 1));
        let result = decode(data_view);
        GlobalUnlock(data);
        result
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    #[test]
    fn only_reads_text_before_the_first_nul() {
        let input = "vless://example#Мой сервер 🕊\r\n";
        let units = format!("{input}\0padding\0")
            .encode_utf16()
            .collect::<Vec<_>>();
        assert_eq!(decode(&units).unwrap(), input);
        assert!(decode(&[0]).is_err());
        assert!(decode(&[0xd800, 0]).is_err());
        assert!(decode(&[97]).is_err());
    }
}
