//! OS boundaries used by the process manager. The ordinary proxy mode has
//! no dependency on OS-wide proxy settings.
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(not(windows))]
pub use portable::*;
#[cfg(not(windows))]
mod portable {
    use crate::Result;
    use std::{path::Path, process::Child};
    pub struct Job;
    impl Job {
        pub fn attach(_: &Child) -> Result<Self> {
            Ok(Self)
        }
    }
    pub fn elevated() -> bool {
        #[cfg(unix)]
        // SAFETY: geteuid has no arguments or preconditions.
        unsafe {
            libc::geteuid() == 0
        }
        #[cfg(not(unix))]
        false
    }
    pub struct Lease;
    impl Lease {
        pub fn acquire(_: &Path, _: u16) -> Result<Self> {
            Err("Системный прокси доступен в версии для Windows.".into())
        }
        pub fn restore(&mut self) -> Result<()> {
            Ok(())
        }
    }
    pub fn recover(_: &Path) -> Result<bool> {
        Ok(false)
    }
}
