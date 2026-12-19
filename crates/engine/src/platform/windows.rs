use crate::{
    Result,
    vault::{protected_read, protected_write},
};
use serde::{Deserialize, Serialize};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::{
    mem::size_of,
    path::{Path, PathBuf},
    process::Child,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GlobalFree},
    Networking::WinInet::*,
    Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
    System::{
        JobObjects::*,
        Threading::{GetCurrentProcess, OpenProcessToken},
    },
};

pub struct Job {
    _job: OwnedHandle,
}
impl Job {
    /// Attach before sending the config. If Chuma disappears, Windows tears
    /// down the child and releases its sockets and tunnel adapter.
    pub fn attach(child: &Child) -> Result<Self> {
        // SAFETY: all handles are live during the calls. Only the newly
        // allocated job is transferred to OwnedHandle, exactly once.
        unsafe {
            let handle = CreateJobObjectW(null(), null());
            if handle.is_null() {
                return Err("Не удалось создать группу процессов Windows.".into());
            }
            let job = OwnedHandle::from_raw_handle(handle);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            ) == 0
                || AssignProcessToJobObject(handle, child.as_raw_handle()) == 0
            {
                return Err("Не удалось установить контроль завершения ядра Windows.".into());
            }
            Ok(Self { _job: job })
        }
    }
}

pub fn elevated() -> bool {
    // SAFETY: TOKEN_QUERY is sufficient for a fixed-size elevation query.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
struct Proxy {
    flags: u32,
    server: String,
    bypass: String,
}
impl Proxy {
    fn local(port: u16) -> Self {
        Self {
            flags: PROXY_TYPE_DIRECT | PROXY_TYPE_PROXY,
            server: format!("127.0.0.1:{port}"),
            bypass: "localhost;127.*;[::1];<local>".into(),
        }
    }
    fn read() -> Result<Self> {
        let mut opts = [INTERNET_PER_CONN_OPTIONW::default(); 3];
        opts[0].dwOption = INTERNET_PER_CONN_FLAGS_UI;
        opts[1].dwOption = INTERNET_PER_CONN_PROXY_SERVER;
        opts[2].dwOption = INTERNET_PER_CONN_PROXY_BYPASS;
        let mut list = make_list(&mut opts);
        let mut len = list.dwSize;
        // SAFETY: options and list live until all output fields have been copied.
        unsafe {
            if InternetQueryOptionW(
                null(),
                INTERNET_OPTION_PER_CONNECTION_OPTION,
                (&mut list as *mut INTERNET_PER_CONN_OPTION_LISTW).cast(),
                &mut len,
            ) == 0
            {
                return Err("Не удалось прочитать текущие настройки прокси Windows.".into());
            }
            Ok(Self {
                flags: opts[0].Value.dwValue,
                server: take_string(opts[1].Value.pszValue),
                bypass: take_string(opts[2].Value.pszValue),
            })
        }
    }
    fn apply(&self) -> Result<()> {
        let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let mut server = w(&self.server);
        let mut bypass = w(&self.bypass);
        let mut opts = [INTERNET_PER_CONN_OPTIONW::default(); 3];
        opts[0].dwOption = INTERNET_PER_CONN_FLAGS;
        opts[0].Value.dwValue = self.flags;
        opts[1].dwOption = INTERNET_PER_CONN_PROXY_SERVER;
        opts[1].Value.pszValue = server.as_mut_ptr();
        opts[2].dwOption = INTERNET_PER_CONN_PROXY_BYPASS;
        opts[2].Value.pszValue = bypass.as_mut_ptr();
        let list = make_list(&mut opts);
        // SAFETY: WinINet only borrows these NUL-terminated buffers until return.
        unsafe {
            if InternetSetOptionW(
                null(),
                INTERNET_OPTION_PER_CONNECTION_OPTION,
                (&list as *const INTERNET_PER_CONN_OPTION_LISTW).cast(),
                list.dwSize,
            ) == 0
            {
                return Err("Windows не удалось изменить системный прокси.".into());
            }
            InternetSetOptionW(null(), INTERNET_OPTION_SETTINGS_CHANGED, null(), 0);
            InternetSetOptionW(null(), INTERNET_OPTION_REFRESH, null(), 0);
        }
        Ok(())
    }
}

fn make_list(opts: &mut [INTERNET_PER_CONN_OPTIONW]) -> INTERNET_PER_CONN_OPTION_LISTW {
    INTERNET_PER_CONN_OPTION_LISTW {
        dwSize: size_of::<INTERNET_PER_CONN_OPTION_LISTW>() as u32,
        dwOptionCount: opts.len() as u32,
        pOptions: opts.as_mut_ptr(),
        ..Default::default()
    }
}

unsafe fn take_string(ptr: *mut u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    // SAFETY: WinINet returns a GlobalAlloc-allocated, terminated UTF-16 string
    // for the two string-valued options requested above.
    unsafe {
        let mut len = 0;
        while *ptr.add(len) != 0 {
            len += 1
        }
        let value = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
        GlobalFree(ptr.cast());
        value
    }
}

#[derive(Serialize, Deserialize)]
struct Changes {
    before: Proxy,
    applied: Proxy,
}
impl Changes {
    fn owns(&self, current: &Proxy) -> bool {
        // Do not undo changes made in Windows Settings or another client.
        current == &self.applied
    }
}
const JOURNAL: &str = "proxy-recovery.vault";
pub fn recover(folder: &Path) -> Result<bool> {
    let path = folder.join(JOURNAL);
    let Some(data) = protected_read(&path)? else {
        return Ok(false);
    };
    let saved: Changes = serde_json::from_slice(&data)
        .map_err(|_| "Повреждена запись о восстановлении прокси. Проверьте параметры Windows.")?;
    let restore = saved.owns(&Proxy::read()?);
    if restore {
        saved.before.apply()?;
    }
    std::fs::remove_file(path).map_err(|_| "Не удалось удалить запись о восстановлении прокси.")?;
    Ok(restore)
}

pub struct Lease {
    folder: PathBuf,
    active: bool,
}
impl Lease {
    pub fn acquire(folder: &Path, port: u16) -> Result<Self> {
        recover(folder)?;
        let changes = Changes {
            before: Proxy::read()?,
            applied: Proxy::local(port),
        };
        protected_write(
            &folder.join(JOURNAL),
            &serde_json::to_vec(&changes).map_err(|_| "Ошибка сохранения параметров прокси.")?,
        )?;
        let lease = Self {
            folder: folder.into(),
            active: true,
        };
        changes.applied.apply()?;
        if !changes.owns(&Proxy::read()?) {
            return Err("Windows не подтвердила параметры системного прокси. Проверьте системные настройки.".into());
        }
        Ok(lease)
    }
    pub fn restore(&mut self) -> Result<()> {
        if self.active {
            recover(&self.folder)?;
            self.active = false;
        }
        Ok(())
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_restore_our_own_proxy() {
        let saved = Changes {
            before: Proxy::local(2081),
            applied: Proxy::local(2080),
        };
        assert!(saved.owns(&Proxy::local(2080)));
        assert!(!saved.owns(&Proxy::local(2090)));
        let mut edited = Proxy::local(2080);
        edited.flags = PROXY_TYPE_DIRECT;
        assert!(!saved.owns(&edited));
    }
}
