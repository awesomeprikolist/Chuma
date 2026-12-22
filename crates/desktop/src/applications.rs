//! Enumerate only on request. Paths stay native. No window titles, arguments
//! or shortcut resolution, and no programs are started by the picker.
use crate::Result;
use chuma_model::RouteApp;

#[cfg(windows)]
mod catalog;

fn valid(name: &str) -> bool {
    name.len() <= 1024
        && name.to_ascii_lowercase().ends_with(".exe")
        && name.len() > 4
        && !name.contains([',', ';', '/', '\\'])
        && !name.chars().any(char::is_control)
}
fn browse_files(language: chuma_model::Language) -> Result<Vec<RouteApp>> {
    let Some(files) = rfd::FileDialog::new()
        .set_title(language.text(
            "Выберите приложения для правила",
            "Choose apps for this rule",
        ))
        .add_filter(
            language.text("Приложения Windows", "Windows apps"),
            &["exe"],
        )
        .pick_files()
    else {
        return Ok(vec![]);
    };
    let mut names = vec![];
    for path in files {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| valid(n))
            .ok_or("Выберите файлы .exe без запятых и точек с запятой в имени.")?;
        names.push(RouteApp {
            name: name.to_owned(),
            label: String::new(),
            #[cfg(windows)]
            icon: catalog::icon(&path),
            #[cfg(not(windows))]
            icon: None,
        })
    }
    Ok(names)
}

#[cfg(windows)]
fn running(catalog: &mut catalog::Catalog) {
    use std::collections::HashSet;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE, LPARAM},
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
        UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsWindowVisible},
    };

    unsafe extern "system" fn collect_window(hwnd: HWND, state: LPARAM) -> i32 {
        // SAFETY: EnumWindows runs synchronously. Its context remains live
        // and exclusively borrowed until the enumerator returns.
        unsafe {
            if IsWindowVisible(hwnd) != 0 {
                let mut id = 0;
                GetWindowThreadProcessId(hwnd, &mut id);
                if id != 0 {
                    (*(state as *mut HashSet<u32>)).insert(id);
                }
            }
        }
        1
    }
    let mut visible = HashSet::<u32>::new();

    // SAFETY: read-only process snapshot, sized output structure and synchronous
    // callbacks. All access to the snapshot ends before CloseHandle.
    unsafe {
        EnumWindows(
            Some(collect_window),
            (&mut visible as *mut HashSet<u32>) as LPARAM,
        );
        let handle = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if handle == INVALID_HANDLE_VALUE {
            return;
        }
        let mut row = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut next = Process32FirstW(handle, &mut row);
        while next != 0 {
            if visible.contains(&row.th32ProcessID) {
                let end = row
                    .szExeFile
                    .iter()
                    .position(|v| *v == 0)
                    .unwrap_or(row.szExeFile.len());
                let name = String::from_utf16_lossy(&row.szExeFile[..end]);
                if valid(&name) {
                    catalog.running(name, row.th32ProcessID);
                }
            }
            next = Process32NextW(handle, &mut row);
        }
        CloseHandle(handle);
    }
}

#[tauri::command]
pub async fn route_apps(
    browse: bool,
    service: tauri::State<'_, chuma_engine::Engine>,
) -> Result<Vec<RouteApp>> {
    let language = service.settings().language;
    tauri::async_runtime::spawn_blocking(move || {
        if browse {
            browse_files(language)
        } else {
            #[cfg(windows)]
            {
                Ok(catalog::list())
            }
            #[cfg(not(windows))]
            {
                Ok(Vec::new())
            }
        }
    })
    .await
    .map_err(|_| "Не удалось открыть список программ.")?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_executable_basenames_are_accepted() {
        assert!(valid("Мой браузер.EXE"));
        for invalid in [
            ".exe",
            "file.txt",
            r"C:\app.exe",
            "a,b.exe",
            "a;b.exe",
            "one\ntwo.exe",
        ] {
            assert!(!valid(invalid))
        }
    }
}
