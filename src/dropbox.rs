//! Dropbox on Windows: the shared client from the core plus what belongs to
//! this platform - the refresh token in Windows Credential Manager and the
//! system browser for signing in.
pub use orbit_core::dropbox::*;

fn credential(key: &str) -> Result<keyring::Entry, String> {
    if key.trim().is_empty() {
        return Err("Введите App Key Dropbox".into());
    }
    keyring::Entry::new("OrbitReader", &format!("dropbox-refresh-{}", key.trim()))
        .map_err(|e| e.to_string())
}

/// Opens the Dropbox approval page and returns the verifier for `finish_login`.
pub fn begin_login(key: &str) -> Result<String, String> {
    credential(key)?;
    let login = orbit_core::dropbox::begin_login(key)?;
    webbrowser::open(&login.url).map_err(|e| e.to_string())?;
    Ok(login.verifier)
}

pub fn finish_login(key: &str, verifier: &str, code: &str) -> Result<(), String> {
    let entry = credential(key)?;
    let refresh = orbit_core::dropbox::finish_login(key, verifier, code)?;
    entry.set_password(&refresh).map_err(|e| e.to_string())
}

pub fn disconnect(key: &str) -> Result<(), String> {
    match credential(key)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

/// Connects with the token saved by `finish_login`.
pub fn connect(config: &Config) -> Result<Dropbox, String> {
    // A local test server accepts any token; the real one stays untouched.
    if orbit_core::dropbox::test_base(config)?.is_some() {
        return Dropbox::connect(config, "test-token");
    }
    let refresh = credential(&config.app_key)?
        .get_password()
        .map_err(|_| "Сначала подключите Dropbox в настройках")?;
    Dropbox::connect(config, &refresh)
}
