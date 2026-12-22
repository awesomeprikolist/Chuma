use super::{RouteApp, valid};
use crate::taskbar::{folder, read_path};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::ImageEncoder;
use std::{
    collections::BTreeMap,
    ffi::OsStr,
    os::windows::{ffi::OsStrExt, fs::MetadataExt},
    path::{Component, Path, PathBuf, Prefix},
    ptr::null_mut,
};
use windows::{
    Win32::{
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize, IPersistFile, STGM_READ,
        },
        UI::Shell::{
            FOLDERID_CommonPrograms, FOLDERID_Programs, IShellLinkW, SLGP_RAWPATH, ShellLink,
        },
    },
    core::{HSTRING, Interface},
};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    Graphics::Gdi::*,
    Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, GetDriveTypeW},
    System::{
        Environment::ExpandEnvironmentStringsW,
        Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
    },
    UI::WindowsAndMessaging::{DI_NORMAL, DestroyIcon, DrawIconEx, PrivateExtractIconsW},
};

struct Entry {
    name: String,
    label: String,
    path: Option<PathBuf>,
    running: bool,
}
type Entries = BTreeMap<String, Entry>;
#[derive(Default)]
pub(super) struct Catalog(Entries);

fn local(path: &Path) -> bool {
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    let Prefix::Disk(letter) = prefix.kind() else {
        return false;
    };
    let root = [letter as u16, 58, 92, 0];
    // DRIVE_FIXED. Do not fetch icons or follow shortcuts on network drives.
    path.is_absolute() && unsafe { GetDriveTypeW(root.as_ptr()) == 3 }
}

fn expand(path: &OsStr) -> Option<PathBuf> {
    let raw: Vec<u16> = path.encode_wide().chain([0]).collect();
    let mut buffer = vec![0; 32768];
    // SAFETY: null terminated input and length-bounded output.
    let len = unsafe {
        ExpandEnvironmentStringsW(raw.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32)
    } as usize;
    (1..=buffer.len())
        .contains(&len)
        .then(|| read_path(&buffer))
}

fn shortcut(path: &Path) -> Option<PathBuf> {
    // Only read the stored target. Never call Resolve, which may display UI,
    // start an installer or contact a remote location.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        file.Load(&HSTRING::from(path), STGM_READ).ok()?;
        let mut buffer = vec![0u16; 32768];
        link.GetPath(&mut buffer, null_mut(), SLGP_RAWPATH.0 as u32)
            .ok()?;
        expand(read_path(&buffer).as_os_str())
    }
}

impl Catalog {
    pub(super) fn running(&mut self, name: String, pid: u32) {
        let key = name.to_lowercase();
        if self.0.contains_key(&key) {
            return;
        }
        let mut buffer = vec![0u16; 32768];
        let mut size = buffer.len() as u32;
        // SAFETY: query only the image path. Access-denied processes remain
        // selectable by name, and handles never outlive this call.
        let path = unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                None
            } else {
                let ok = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut size);
                CloseHandle(process);
                (ok != 0).then(|| read_path(&buffer[..size as usize]))
            }
        };
        self.0.insert(
            key,
            Entry {
                name,
                label: String::new(),
                path,
                running: true,
            },
        );
    }

    fn installed(&mut self, path: PathBuf, label: &str) {
        let Some(name) = path
            .file_name()
            .and_then(OsStr::to_str)
            .filter(|n| valid(n))
        else {
            return;
        };
        let key = name.to_lowercase();
        if matches!(
            key.as_str(),
            "update.exe"
                | "setup.exe"
                | "uninstall.exe"
                | "msiexec.exe"
                | "rundll32.exe"
                | "cmd.exe"
                | "powershell.exe"
                | "explorer.exe"
                | "wscript.exe"
        ) || key.starts_with("unins0")
            || key.starts_with("uninstall")
            || !local(&path)
            || !path.is_file()
        {
            return;
        }
        let entry = self.0.entry(key).or_insert_with(|| Entry {
            name: name.to_owned(),
            label: String::new(),
            path: None,
            running: false,
        });
        if entry.label.is_empty() && label.len() <= 150 && !label.chars().any(char::is_control) {
            entry.label = label.to_owned();
        }
        entry.path.get_or_insert(path);
    }

    fn links(&mut self, root: &Path, depth: u8) {
        if depth == 0 || !local(root) {
            return;
        }
        let Ok(items) = std::fs::read_dir(root) else {
            return;
        };
        for item in items.flatten() {
            let Ok(meta) = item.metadata() else { continue };
            if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                continue;
            }
            let path = item.path();
            if meta.is_dir() {
                self.links(&path, depth - 1)
            } else if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
                && let Some(target) = shortcut(&path)
            {
                self.installed(
                    target,
                    path.file_stem().and_then(OsStr::to_str).unwrap_or_default(),
                );
            }
        }
    }

    fn registered(&mut self) {
        for hive in [
            windows_registry::CURRENT_USER,
            windows_registry::LOCAL_MACHINE,
        ] {
            for sub in [
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths",
                r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths",
            ] {
                let Ok(key) = hive.open(sub) else { continue };
                let Ok(names) = key.keys() else { continue };
                for name in names.filter(|s| valid(s)) {
                    if let Ok(value) = key.open(name).and_then(|k| k.get_string(""))
                        && let Some(path) = expand(OsStr::new(value.trim().trim_matches('"')))
                    {
                        self.installed(path, "");
                    }
                }
            }
        }
        // Telegram Desktop can be installed without creating any shortcuts.
        if let Some(dir) = std::env::var_os("APPDATA") {
            self.installed(
                PathBuf::from(dir).join(r"Telegram Desktop\Telegram.exe"),
                "Telegram",
            );
        }
    }
}

pub(super) fn list() -> Vec<RouteApp> {
    let mut catalog = Catalog::default();
    super::running(&mut catalog);
    // Shell links require a COM apartment on the blocking worker thread.
    if unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok() {
        for id in [FOLDERID_Programs, FOLDERID_CommonPrograms] {
            if let Ok(root) = folder(&id) {
                catalog.links(&root, 8)
            }
        }
        unsafe { CoUninitialize() }
    }
    catalog.registered();
    let mut entries: Vec<_> = catalog.0.into_values().collect();
    entries.sort_by_key(|e| !e.running);
    entries
        .into_iter()
        .map(|e| RouteApp {
            icon: e.path.as_deref().and_then(icon),
            name: e.name,
            label: e.label,
        })
        .collect()
}

// Render only a small local icon into a top-down DIB. The WebView receives
// PNG bytes, never a path, executable contents or a filesystem capability.
pub(super) fn icon(path: &Path) -> Option<String> {
    if !local(path) {
        return None;
    }
    const N: i32 = 32;
    let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut pixels = [0u8; (N * N * 4) as usize];
    let mut handle = null_mut();
    let mut ok = false;
    // SAFETY: one icon, one 32-bit bitmap, a matching buffer and owned DC.
    // Restore the previous bitmap before releasing each GDI resource.
    unsafe {
        if PrivateExtractIconsW(path.as_ptr(), 0, N, N, &mut handle, null_mut(), 1, 0) != 1
            || handle.is_null()
        {
            return None;
        }
        let dc = CreateCompatibleDC(null_mut());
        if !dc.is_null() {
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: N,
                    biHeight: -N,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = null_mut();
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if !bmp.is_null() {
                let old = SelectObject(dc, bmp);
                if !old.is_null() && !bits.is_null() {
                    bits.cast::<u8>().write_bytes(0, pixels.len());
                    ok = DrawIconEx(dc, 0, 0, handle, N, N, 0, null_mut(), DI_NORMAL) != 0;
                    GdiFlush();
                    pixels
                        .as_mut_ptr()
                        .copy_from_nonoverlapping(bits.cast::<u8>(), pixels.len());
                    SelectObject(dc, old);
                }
                DeleteObject(bmp);
            }
            DeleteDC(dc);
        }
        DestroyIcon(handle);
    }
    if !ok || !pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 0) {
        return None;
    }
    for p in pixels.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        let alpha = p[3] as u32;
        if alpha > 0 && alpha < 255 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255) / alpha).min(255) as u8;
            }
        }
    }
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(&pixels, N as u32, N as u32, image::ExtendedColorType::Rgba8)
        .ok()?;
    Some(format!("data:image/png;base64,{}", STANDARD.encode(png)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closed_program_from_shortcut_has_a_local_png_and_no_path_in_ipc() {
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("Telegram.exe");
        // A copy of the test executable is never launched.
        std::fs::copy(std::env::current_exe().unwrap(), &target).unwrap();
        let path = temp.path().join("Telegram Desktop.lnk");
        let mut catalog = Catalog::default();
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
            {
                let link: IShellLinkW =
                    CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                link.SetPath(&HSTRING::from(target.as_path())).unwrap();
                let file: IPersistFile = link.cast().unwrap();
                file.Save(&HSTRING::from(path.as_path()), true).unwrap();
            }
            catalog.links(temp.path(), 3);
            CoUninitialize();
        }
        let entry = &catalog.0["telegram.exe"];
        assert!(!entry.running);
        assert_eq!(entry.name, "Telegram.exe");
        assert_eq!(entry.label, "Telegram Desktop");
        let icon = icon(entry.path.as_deref().unwrap()).expect("executable icon");
        assert!(icon.starts_with("data:image/png;base64,iVBOR"));
        let app = RouteApp {
            name: entry.name.clone(),
            label: entry.label.clone(),
            icon: Some(icon),
        };
        let json = serde_json::to_value(app).unwrap();
        assert_eq!(json.as_object().unwrap().len(), 3);
        assert!(json.get("path").is_none());
    }
}
