//! System vault for API keys. One entry holds the whole `credentials.env` text,
//! so macOS asks for access once.
use super::{Secrets, write_private};
use crate::{Result, invalid};
use std::{
    path::Path,
    sync::{Mutex, PoisonError},
};

pub(super) trait Vault {
    fn get(&self) -> Result<Option<String>>;
    fn set(&self, value: &str) -> Result<()>;
}

/// Reading the vault is slow and may prompt; the interface asks on every redraw.
static CACHE: Mutex<Option<String>> = Mutex::new(None);

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(super) fn system(home: &Path) -> Option<&'static dyn Vault> {
    let installed = dirs::data_dir().map(|p| p.join("Prospect Intelligence"));
    (!cfg!(test) && installed.as_deref() == Some(home)).then_some(&System as &dyn Vault)
}
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(super) fn system(_home: &Path) -> Option<&'static dyn Vault> {
    None
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
struct System;
#[cfg(any(target_os = "macos", target_os = "windows"))]
impl System {
    fn entry() -> Result<keyring::Entry> {
        keyring::Entry::new("Prospect Intelligence", "credentials").map_err(unavailable)
    }
}
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn unavailable(_: keyring::Error) -> crate::Error {
    invalid(
        "No pude abrir el almacén de claves del sistema. Permite el acceso cuando lo pida y vuelve a intentar.",
    )
}
#[cfg(any(target_os = "macos", target_os = "windows"))]
impl Vault for System {
    fn get(&self) -> Result<Option<String>> {
        let mut cache = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
        if cache.is_none() {
            *cache = match Self::entry()?.get_password() {
                Ok(value) => Some(value),
                Err(keyring::Error::NoEntry) => return Ok(None),
                Err(e) => return Err(unavailable(e)),
            };
        }
        Ok(cache.clone())
    }
    fn set(&self, value: &str) -> Result<()> {
        let entry = Self::entry()?;
        let mut cache = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
        *cache = None;
        entry.set_password(value).map_err(unavailable)?;
        if entry.get_password().map_err(unavailable)? != value {
            return Err(invalid("El almacén de claves no guardó el valor"));
        }
        *cache = Some(value.to_owned());
        Ok(())
    }
}

pub(super) fn read_file(file: &Path) -> Result<String> {
    Ok(if file.exists() {
        std::fs::read_to_string(file)?
    } else {
        String::new()
    })
}

/// A text file left by an older version (or placed by hand) wins and is moved in.
pub(super) fn load(store: &dyn Vault, file: &Path) -> Result<Secrets> {
    let mut text = store.get()?.unwrap_or_default();
    if file.exists() {
        text.push('\n');
        text.push_str(&read_file(file)?);
        let merged = Secrets::parse(&text);
        save(store, file, &merged.to_env())?;
        return Ok(merged);
    }
    Ok(Secrets::parse(&text))
}

/// The plain file is removed only after the vault accepted the value.
pub(super) fn save(store: &dyn Vault, file: &Path, value: &str) -> Result<()> {
    store.set(value)?;
    if file.exists() {
        write_private(file, b"")?;
        std::fs::remove_file(file)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        value: Mutex<Option<String>>,
        fail: bool,
    }
    impl Vault for Fake {
        fn get(&self) -> Result<Option<String>> {
            Ok(self.value.lock().unwrap().clone())
        }
        fn set(&self, value: &str) -> Result<()> {
            if self.fail {
                return Err(invalid("sin acceso"));
            }
            *self.value.lock().unwrap() = Some(value.to_owned());
            Ok(())
        }
    }

    #[test]
    fn plain_file_moves_into_the_vault_and_disappears() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("credentials.env");
        let store = Fake::default();
        store
            .set("DENUE_TOKEN=viejo\nBANXICO_TOKEN=banco\n")
            .unwrap();
        std::fs::write(&file, "DENUE_TOKEN=nuevo\n").unwrap();
        let secrets = load(&store, &file).unwrap();
        assert_eq!(
            (secrets.denue.as_str(), secrets.banxico.as_str()),
            ("nuevo", "banco")
        );
        assert!(!file.exists());
        assert_eq!(load(&store, &file).unwrap().denue, "nuevo");
    }

    #[test]
    fn plain_file_stays_when_the_vault_refuses() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("credentials.env");
        std::fs::write(&file, "DENUE_TOKEN=unico\n").unwrap();
        let store = Fake {
            fail: true,
            ..Default::default()
        };
        assert!(load(&store, &file).is_err());
        assert!(file.exists());
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[test]
    #[ignore = "escribe en el almacén real del sistema"]
    fn system_vault_roundtrip() {
        let entry = keyring::Entry::new("Prospect Intelligence Test", "roundtrip").unwrap();
        entry.set_password("valor-de-prueba").unwrap();
        assert_eq!(entry.get_password().unwrap(), "valor-de-prueba");
        entry.delete_credential().unwrap();
    }
}
