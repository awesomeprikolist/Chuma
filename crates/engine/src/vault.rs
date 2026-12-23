//! Atomic per-user storage and portable, password-protected backups.
use crate::Result;
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use chuma_model::{MAX_BACKUP, MAX_BOOK};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;
use zeroize::Zeroizing;

#[cfg(windows)]
fn user_protect(input: &[u8], protect: bool) -> Result<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
    let src = CRYPT_INTEGER_BLOB {
        cbData: input
            .len()
            .try_into()
            .map_err(|_| "Слишком большой файл.")?,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut dst = CRYPT_INTEGER_BLOB::default();
    // SAFETY: DPAPI reads exactly src.cbData bytes and allocates an output blob
    // owned by us. Copy before releasing that allocation with LocalFree.
    unsafe {
        let ok = if protect {
            CryptProtectData(
                &src,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut dst,
            )
        } else {
            CryptUnprotectData(
                &src,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut dst,
            )
        };
        if ok == 0 || dst.pbData.is_null() {
            return Err("Windows не удалось открыть или защитить данные DPAPI. Проверьте учётную запись Windows.".into());
        }
        let buf = std::slice::from_raw_parts_mut(dst.pbData, dst.cbData as usize);
        let result = buf.to_vec();
        if !protect {
            zeroize::Zeroize::zeroize(buf)
        }
        LocalFree(dst.pbData.cast());
        Ok(result)
    }
}

#[cfg(not(windows))]
fn user_protect(input: &[u8], _protect: bool) -> Result<Vec<u8>> {
    Ok(input.to_vec())
}

pub fn data_folder() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("CHUMA_DATA_DIR") {
        let path = PathBuf::from(dir);
        if !path.is_absolute() {
            return Err("Путь CHUMA_DATA_DIR должен быть абсолютным.".into());
        }
        return Ok(path);
    }
    directories::BaseDirs::new()
        .map(|d| d.data_local_dir().join("Chuma"))
        .ok_or_else(|| "Не удалось определить каталог данных пользователя.".into())
}

pub struct Vault {
    folder: PathBuf,
    _lock: File,
}
impl Vault {
    pub fn open(folder: &Path) -> Result<Self> {
        if !folder.exists() {
            let mut dir = std::fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                dir.mode(0o700);
            }
            dir.recursive(true)
                .create(folder)
                .map_err(|_| "Не удалось создать каталог Chuma Connect.")?;
        }
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(folder.join("instance.lock"))
            .map_err(|_| "Нет доступа к каталогу Chuma Connect.")?;
        lock.try_lock().map_err(|_|"Chuma Connect уже использует эти данные. Закройте второй экземпляр приложения или chumactl.")?;
        Ok(Self {
            folder: folder.into(),
            _lock: lock,
        })
    }
    pub fn storage() -> &'static str {
        if cfg!(windows) {
            "DPAPI · Windows"
        } else {
            "Файл 0600"
        }
    }
    pub fn folder(&self) -> &Path {
        &self.folder
    }
    pub fn save(&self, bytes: &[u8]) -> Result<()> {
        if bytes.len() > MAX_BOOK {
            return Err("Объём сохранённых профилей превысил 32 МБ.".into());
        }
        protected_write(&self.folder.join("profiles.vault"), bytes)
    }
    pub fn load(&self) -> Result<Option<Zeroizing<Vec<u8>>>> {
        protected_read(&self.folder.join("profiles.vault"))
    }
}
pub(crate) fn protected_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let sealed = Zeroizing::new(user_protect(bytes, true)?);
    let mut f = NamedTempFile::new_in(path.parent().ok_or("Некорректный путь.")?)
        .map_err(|_| "Невозможно создать временный файл.")?;
    f.write_all(&sealed)
        .and_then(|_| f.as_file().sync_all())
        .map_err(|_| "Ошибка сохранения. Проверьте свободное место.")?;
    f.persist(path)
        .map_err(|_| "Не удалось заменить файл данных. Предыдущая версия сохранена.")?;
    Ok(())
}
pub(crate) fn protected_read(path: &Path) -> Result<Option<Zeroizing<Vec<u8>>>> {
    let f = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("Не удалось прочитать файл данных.".into()),
    };
    let mut bytes = Zeroizing::new(Vec::new());
    let limit = MAX_BOOK + 65536;
    f.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Ошибка чтения хранилища.")?;
    if bytes.is_empty() || bytes.len() > limit {
        return Err("Размер хранилища некорректен. Файл оставлен без изменений.".into());
    }
    Ok(Some(Zeroizing::new(user_protect(&bytes, false)?)))
}

// Version 1: magic, 16-byte salt, 24-byte XChaCha nonce, authenticated ciphertext.
const MAGIC: &[u8; 8] = b"CHUMA001";
const HEADER: usize = 8 + 16 + 24;

fn secret(password: &str, salt: &[u8]) -> Result<XChaCha20Poly1305> {
    if password.chars().count() < 10 || password.len() > 1024 {
        return Err("Пароль должен содержать не менее 10 символов и занимать до 1024 байт.".into());
    }
    let mut key = Zeroizing::new([0u8; 32]);
    let params = Params::new(65536, 3, 1, Some(32)).map_err(|_| "Ошибка параметров Argon2id.")?;
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut key[..])
        .map_err(|_| "Ошибка получения ключа.")?;
    Ok(XChaCha20Poly1305::new((&*key).into()))
}
pub fn backup(bytes: &[u8], password: &str) -> Result<Vec<u8>> {
    if bytes.len() > MAX_BOOK {
        return Err("Слишком большой архив.".into());
    }
    let mut head = [0u8; HEADER];
    head[..8].copy_from_slice(MAGIC);
    getrandom::fill(&mut head[8..]).map_err(|_| "Генератор случайных чисел недоступен.")?;
    let nonce = XNonce::from_slice(&head[24..]);
    let ciphertext = secret(password, &head[8..24])?
        .encrypt(
            nonce,
            Payload {
                msg: bytes,
                aad: &head,
            },
        )
        .map_err(|_| "Не удалось защитить резервную копию.")?;
    Ok([&head[..], &ciphertext].concat())
}
pub fn restore(bytes: &[u8], password: &str) -> Result<Zeroizing<Vec<u8>>> {
    if bytes.len() < HEADER + 16 || bytes.len() > MAX_BACKUP || !bytes.starts_with(MAGIC) {
        return Err("Это не резервная копия Chuma Connect версии 1.".into());
    }
    let nonce = XNonce::from_slice(&bytes[24..HEADER]);
    secret(password, &bytes[8..24])?
        .decrypt(
            nonce,
            Payload {
                msg: &bytes[HEADER..],
                aad: &bytes[..HEADER],
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| "Неверный пароль или файл повреждён.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exclusive_atomic_storage() {
        let dir = tempfile::tempdir().unwrap();
        let db = Vault::open(dir.path()).unwrap();
        assert!(Vault::open(dir.path()).is_err());
        assert!(db.load().unwrap().is_none());
        db.save(b"old").unwrap();
        db.save(b"new-secret").unwrap();
        assert_eq!(&**db.load().unwrap().unwrap(), b"new-secret");
        #[cfg(windows)]
        assert_ne!(
            std::fs::read(dir.path().join("profiles.vault")).unwrap(),
            b"new-secret"
        );
        drop(db);
        assert!(Vault::open(dir.path()).is_ok());
    }
    #[test]
    fn portable_backup_requires_original_password_and_integrity() {
        let mut bytes = backup(b"test archive", "sample password").unwrap();
        assert_eq!(
            &**restore(&bytes, "sample password").unwrap(),
            b"test archive"
        );
        assert!(restore(&bytes, "different password").is_err());
        *bytes.last_mut().unwrap() ^= 1;
        assert!(restore(&bytes, "sample password").is_err());
        assert!(restore(&bytes[..6], "sample password").is_err());
    }
}
