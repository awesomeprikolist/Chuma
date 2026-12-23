use super::*;
use windows::{
    Win32::{
        Storage::EnhancedStorage::PKEY_AppUserModel_RelaunchIconResource,
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize, STGM_READ},
        UI::{
            Shell::ExtractIconExW,
            WindowsAndMessaging::{
                CreateWindowExW, DestroyIcon, DestroyWindow, HICON, WINDOW_EX_STYLE, WINDOW_STYLE,
            },
        },
    },
    core::w,
};

const ID: &str = "app.chuma.icon-test";

struct Apartment;
impl Apartment {
    fn new() -> Self {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
        Self
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

fn source(choice: AppIcon) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("icons");
    match choice {
        AppIcon::Onyx => root.join("icon.ico"),
        _ => root
            .join("variants")
            .join(Path::new(choice.asset()).file_name().unwrap())
            .with_extension("ico"),
    }
}

#[test]
fn taskbar_follows_the_live_icon_on_one_hidden_window() {
    let _com = Apartment::new();
    // Test only a hidden window owned by this test thread. No live client,
    // shell shortcuts, user profile or network are needed.
    unsafe {
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("Chuma test"),
            WINDOW_STYLE::default(),
            0,
            0,
            1,
            1,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).unwrap();
        for choice in CHOICES.into_iter().chain([AppIcon::Onyx]) {
            let icon = source(choice);
            let mut large = HICON::default();
            let mut small = HICON::default();
            let count = ExtractIconExW(
                &HSTRING::from(icon.as_path()),
                0,
                Some(&mut large),
                Some(&mut small),
                1,
            );
            assert!(
                count == 1 || count == 2,
                "{choice:?} returned {count} icons"
            );
            // Tauri updates the small handle. The large one should follow
            // on this HWND without any fixed shell resource taking priority.
            let set = |slot: u32, icon: HICON| {
                SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(slot as usize)),
                    Some(LPARAM(icon.0 as isize)),
                );
            };
            set(ICON_SMALL, small);
            set(ICON_BIG, large);
            set_window_icon(hwnd, ID).unwrap();
            for slot in [ICON_SMALL, ICON_BIG] {
                assert_eq!(
                    SendMessageW(hwnd, WM_GETICON, Some(WPARAM(slot as usize)), None).0,
                    small.0 as isize
                );
            }
            assert_eq!(
                store.GetValue(&PKEY_AppUserModel_ID).unwrap().to_string(),
                ID
            );
            let actual = store
                .GetValue(&PKEY_AppUserModel_RelaunchIconResource)
                .unwrap();
            assert!(actual.to_string().is_empty());
            set(ICON_BIG, HICON::default());
            set(ICON_SMALL, HICON::default());
            DestroyIcon(large).unwrap();
            DestroyIcon(small).unwrap();
        }
        clear(hwnd);
        for key in [PKEY_AppUserModel_ID, PKEY_AppUserModel_RelaunchIconResource] {
            assert!(store.GetValue(&key).unwrap().to_string().is_empty());
        }
        drop(store);
        DestroyWindow(hwnd).unwrap();
    }
}

#[test]
fn upgrade_old_shortcut_and_preserve_unrelated_or_customized_links() {
    let _com = Apartment::new();
    let temp = tempfile::tempdir().unwrap();
    let exe = std::env::current_exe().unwrap();
    let path = temp.path().join("Ярлык Chuma.lnk");
    assert!(!sync_link(&path, &exe, ID, &source(AppIcon::Ruby)).unwrap());
    assert!(!path.exists());
    // Start with the implicit executable icon used before 0.1.6.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
        link.SetPath(&HSTRING::from(exe.as_path())).unwrap();
        link.SetArguments(w!("--preserve")).unwrap();
        let props: IPropertyStore = link.cast().unwrap();
        props
            .SetValue(&PKEY_AppUserModel_ID, &property(HSTRING::from(ID)).unwrap())
            .unwrap();
        props.Commit().unwrap();
        let file: IPersistFile = link.cast().unwrap();
        file.Save(&HSTRING::from(path.as_path()), true).unwrap();
    }
    let ruby = icon_file(&exe, AppIcon::Ruby);
    assert!(!sync_link(&path, &exe, "other.app", &ruby).unwrap());
    assert!(!sync_link(&path, &temp.path().join("Other.exe"), ID, &ruby).unwrap());
    // The pinned shortcut may still reference the old file for this color.
    let old_ruby = exe.with_file_name("app-icons").join("ruby.ico");
    assert!(sync_link(&path, &exe, ID, &old_ruby).unwrap());
    assert_ne!(ruby, old_ruby);
    for choice in CHOICES {
        let icon = icon_file(&exe, choice);
        assert!(sync_link(&path, &exe, ID, &icon).unwrap(), "{choice:?}");
        assert!(!sync_link(&path, &exe, ID, &icon).unwrap());
        unsafe {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            let file: IPersistFile = link.cast().unwrap();
            file.Load(&HSTRING::from(path.as_path()), STGM_READ)
                .unwrap();
            let mut buffer = vec![0u16; 32768];
            let mut index = -1;
            link.GetIconLocation(&mut buffer, &mut index).unwrap();
            assert_eq!(index, 0);
            assert!(same_path(&read_path(&buffer), &icon));
            link.GetArguments(&mut buffer).unwrap();
            assert_eq!(read_path(&buffer), Path::new("--preserve"));
        }
    }
    let custom = temp.path().join("Мой значок.ico");
    assert!(sync_link(&path, &exe, ID, &custom).unwrap());
    assert!(!sync_link(&path, &exe, ID, &ruby).unwrap());
}
