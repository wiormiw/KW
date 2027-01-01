//! The key of the AI provider. It lives in the password store of the system (KWallet, GNOME Keyring, Android Keystore, iOS Keychain).
//! Without such a store it stays in memory until KW closes. It is never written to a file or to the notes database.

use keyring_core::{Entry, Error};
use std::sync::{Mutex, PoisonError};

static SESSION: Mutex<Option<String>> = Mutex::new(None);

fn entry() -> Result<Entry, Error> {
    if keyring_core::get_default_store().is_none() {
        #[cfg(target_os = "linux")]
        keyring_core::set_default_store(zbus_secret_service_keyring_store::Store::new()?);
        #[cfg(target_os = "android")]
        keyring_core::set_default_store(android_native_keyring_store::Store::new()?);
        #[cfg(target_os = "ios")]
        keyring_core::set_default_store(apple_native_keyring_store::protected::Store::new()?);
    }
    Entry::new("KW", "ai-provider")
}

fn session() -> std::sync::MutexGuard<'static, Option<String>> {
    SESSION.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Returns false when the key is only kept until KW closes.
pub fn set(key: &str) -> bool {
    *session() = Some(key.to_owned()).filter(|k| !k.is_empty());
    let done = entry().and_then(|e| if key.is_empty() { e.delete_credential() } else { e.set_password(key) });
    match done {
        Ok(()) => true,
        Err(Error::NoEntry) => key.is_empty(),
        Err(e) => {
            eprintln!("KW cannot use the password store: {e}");
            false
        }
    }
}

pub fn get() -> Option<String> {
    let known = session().clone();
    known.or_else(|| entry().and_then(|e| e.get_password()).ok())
}
