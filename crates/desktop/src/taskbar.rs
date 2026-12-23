//! Let Windows track the live WM_SETICON handles. A window-level
//! RelaunchIconResource makes Explorer keep the first image instead.
//! Shortcuts still need a file when the app is closed.
use chuma_model::AppIcon;
use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        Storage::EnhancedStorage::PKEY_AppUserModel_ID,
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile,
                STGM_READWRITE, StructuredStorage::PROPVARIANT,
            },
            Variant::VT_LPWSTR,
        },
        UI::Shell::{
            FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_UserPinned, IShellLinkW,
            KF_FLAG_DONT_VERIFY,
            PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow},
            SHCNE_UPDATEITEM, SHCNF_FLUSHNOWAIT, SHCNF_PATHW, SHChangeNotify, SHGetKnownFolderPath,
            SHStrDupW, SLGP_RAWPATH, SetCurrentProcessExplicitAppUserModelID, ShellLink,
        },
        UI::WindowsAndMessaging::{ICON_BIG, ICON_SMALL, SendMessageW, WM_GETICON, WM_SETICON},
    },
    core::{GUID, HSTRING, Interface, PCWSTR, Result},
};

#[cfg(test)]
mod tests;

const CHOICES: [AppIcon; 8] = [
    AppIcon::Ruby,
    AppIcon::Burgundy,
    AppIcon::Garnet,
    AppIcon::Ivory,
    AppIcon::Onyx,
    AppIcon::Sapphire,
    AppIcon::Malachite,
    AppIcon::Plum,
];

// Use a new resource path for the compact Connect artwork. An upgrade
// must not reuse Explorer’s cached pre-Connect frames for the same color.
fn icon_file(exe: &Path, choice: AppIcon) -> PathBuf {
    let name = Path::new(choice.asset()).file_name().expect("bundled icon");
    exe.with_file_name("app-icons")
        .join("connect")
        .join(name)
        .with_extension("ico")
}

// Use the very same AppUserModelID as the NSIS shortcut, even when launched
// directly or by the updater. Never change identity when changing colors.
pub fn identify(id: &str) {
    // SAFETY: the string stays alive for the call, before any window is created.
    let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(id)) };
}

fn property(text: HSTRING) -> Result<PROPVARIANT> {
    let mut value = PROPVARIANT::default();
    // SAFETY: SHStrDupW allocates a null-terminated COM string. The owned
    // PROPVARIANT releases it via PropVariantClear after SetValue copies it.
    unsafe {
        let inner = &mut *value.Anonymous.Anonymous;
        inner.Anonymous.pwszVal = SHStrDupW(&text)?;
        inner.vt = VT_LPWSTR;
    }
    Ok(value)
}

fn set_window_icon(hwnd: HWND, id: &str) -> Result<()> {
    let app_id = property(HSTRING::from(id))?;
    // SAFETY: Tauri has just set ICON_SMALL on this live HWND on the UI
    // thread. Borrow its HICON for Alt+Tab and taskbar thumbnails as well.
    unsafe {
        let icon = SendMessageW(hwnd, WM_GETICON, Some(WPARAM(ICON_SMALL as usize)), None);
        if icon.0 != 0 {
            SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(icon.0)),
            );
        }
        let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd)?;
        store.SetValue(&PKEY_AppUserModel_ID, &app_id)
    }
}

pub fn clear(hwnd: HWND) {
    let empty = PROPVARIANT::default();
    // SAFETY: remove only our properties before destroying the window. Hiding
    // it in the tray is not destruction and must keep the selection intact.
    unsafe {
        if let Ok(store) = SHGetPropertyStoreForWindow::<IPropertyStore>(hwnd) {
            let _ = store.SetValue(&PKEY_AppUserModel_ID, &empty);
        }
    }
}

pub(super) fn folder(id: &GUID) -> Result<PathBuf> {
    // SAFETY: copy the known-folder path before releasing the COM allocation.
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None)?;
        let owned = OsString::from_wide(path.as_wide());
        CoTaskMemFree(Some(path.0.cast()));
        Ok(owned.into())
    }
}

fn notify(path: &Path) {
    let path = HSTRING::from(path);
    // SAFETY: this is a single Unicode path, not a global cache invalidation.
    unsafe {
        SHChangeNotify(
            SHCNE_UPDATEITEM,
            SHCNF_PATHW | SHCNF_FLUSHNOWAIT,
            Some(path.as_ptr().cast()),
            None,
        );
    }
}

pub(super) fn read_path(buffer: &[u16]) -> PathBuf {
    let end = buffer.iter().position(|&n| n == 0).unwrap_or(buffer.len());
    OsString::from_wide(&buffer[..end]).into()
}

fn bundled_icon(path: &Path, exe: &Path) -> bool {
    CHOICES.iter().any(|&item| {
        let icon = icon_file(exe, item);
        let previous = exe
            .with_file_name("app-icons")
            .join(icon.file_name().unwrap());
        same_path(path, &icon) || same_path(path, &previous)
    })
}

fn same_path(left: &Path, right: &Path) -> bool {
    left.as_os_str().eq_ignore_ascii_case(right.as_os_str())
}

// Only change the icon of an existing Chuma shortcut to this installation.
// Never create a pin, resolve a link, or replace a user's custom icon.
fn sync_link(path: &Path, exe: &Path, id: &str, icon: &Path) -> Result<bool> {
    if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Ok(false);
    }
    // SAFETY: the UI thread has a COM apartment. ShellLink owns its data.
    // The UTF-16 buffers are supplied with their lengths by windows-rs.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file: IPersistFile = link.cast()?;
        file.Load(&HSTRING::from(path), STGM_READWRITE)?;
        let mut buffer = vec![0u16; 32768];
        link.GetPath(&mut buffer, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
        if !same_path(&read_path(&buffer), exe) {
            return Ok(false);
        }
        let props: IPropertyStore = link.cast()?;
        if props.GetValue(&PKEY_AppUserModel_ID)?.to_string() != id {
            return Ok(false);
        }
        let mut index = 0;
        buffer[0] = 0;
        link.GetIconLocation(&mut buffer, &mut index)?;
        let old = read_path(&buffer);
        if index != 0 || same_path(&old, icon) {
            return Ok(false);
        }
        if !old.as_os_str().is_empty() && !same_path(&old, exe) && !bundled_icon(&old, exe) {
            return Ok(false);
        }
        link.SetIconLocation(&HSTRING::from(icon), 0)?;
        file.Save(PCWSTR::null(), true)?;
    }
    notify(path);
    Ok(true)
}

pub fn apply(
    hwnd: HWND,
    id: &str,
    choice: AppIcon,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    set_window_icon(hwnd, id)?;
    let exe = std::env::current_exe()?;
    let icon = icon_file(&exe, choice);
    // A standalone cargo run has no installer resources or shortcuts.
    #[cfg(debug_assertions)]
    if !icon.is_file() {
        return Ok(());
    }
    icon.metadata()?;
    for (dir, relative) in [
        (&FOLDERID_Programs, "Chuma Connect.lnk"),
        (&FOLDERID_Desktop, "Chuma Connect.lnk"),
        (&FOLDERID_UserPinned, r"TaskBar\Chuma Connect.lnk"),
        // Existing pins and portable shortcuts may still use the original name.
        (&FOLDERID_Programs, "Chuma.lnk"),
        (&FOLDERID_Desktop, "Chuma.lnk"),
        (&FOLDERID_UserPinned, r"TaskBar\Chuma.lnk"),
    ] {
        if let Ok(dir) = folder(dir) {
            // A missing or read-only shortcut must not prevent a window update.
            let _ = sync_link(&dir.join(relative), &exe, id, &icon);
        }
    }
    notify(&icon);
    Ok(())
}
