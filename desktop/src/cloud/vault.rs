//! The sign-ins in the Credential Manager of Windows, where the old program has put that of Dropbox too: whoever was signed in there is it here.
//! A token that gives access for years is kept nowhere else, neither in a file nor in the log.
use orbit_core::partner::Kind;
use std::{ffi::c_void, ptr::null_mut};

/// The names are those of the old program and of the library it used for this (`keyring` 3): user, a dot, program.
fn name(cloud: Kind, key: &str) -> String {
    format!("{}.OrbitReader", user(cloud, key))
}

/// Each cloud has one sign-in for each app, that is for each key: a new one takes the place of the old one.
fn user(cloud: Kind, key: &str) -> String {
    let cloud = match cloud {
        Kind::Dropbox => "dropbox",
        Kind::Drive => "google",
    };
    format!("{cloud}-refresh-{}", key.trim())
}

/// `CREDENTIALW` of Windows.
#[repr(C)]
struct Credential {
    flags: u32,
    kind: u32,
    name: *mut u16,
    comment: *mut u16,
    written: [u32; 2],
    size: u32,
    secret: *mut u8,
    lasts: u32,
    attributes: u32,
    attribute: *mut c_void,
    alias: *mut u16,
    user: *mut u16,
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn CredReadW(name: *const u16, kind: u32, flags: u32, found: *mut *mut Credential) -> i32;
    fn CredWriteW(credential: *const Credential, flags: u32) -> i32;
    fn CredDeleteW(name: *const u16, kind: u32, flags: u32) -> i32;
    fn CredFree(credential: *mut c_void);
}

const GENERIC: u32 = 1;
const NOT_FOUND: i32 = 1168;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Why Windows did not do it; None when there was nothing under this name.
fn trouble() -> Option<String> {
    let error = std::io::Error::last_os_error();
    (error.raw_os_error() != Some(NOT_FOUND)).then(|| error.to_string())
}

/// None when nobody has signed in with this key.
pub fn read(cloud: Kind, key: &str) -> Result<Option<String>, String> {
    let (name, mut found) = (wide(&name(cloud, key)), null_mut::<Credential>());
    // SAFETY: the name ends with 0. What Windows gives belongs to us until it is freed, and is copied before; the secret is overwritten.
    unsafe {
        if CredReadW(name.as_ptr(), GENERIC, 0, &mut found) == 0 {
            return trouble().map_or(Ok(None), Err);
        }
        let secret = std::slice::from_raw_parts_mut((*found).secret, (*found).size as usize);
        let letters: Vec<u16> = secret.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
        secret.fill(0);
        CredFree(found.cast());
        String::from_utf16(&letters).map(|token| Some(token).filter(|token| !token.is_empty())).map_err(|error| error.to_string())
    }
}

pub fn write(cloud: Kind, key: &str, token: &str) -> Result<(), String> {
    const FOR_THIS_PERSON: u32 = 3;
    let (mut name, mut user, mut none) = (wide(&name(cloud, key)), wide(&user(cloud, key)), wide(""));
    let mut comment = wide("Orbit Reader");
    let mut secret: Vec<u8> = token.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let credential = Credential {
        flags: 0,
        kind: GENERIC,
        name: name.as_mut_ptr(),
        comment: comment.as_mut_ptr(),
        written: [0; 2],
        size: secret.len() as u32,
        secret: secret.as_mut_ptr(),
        lasts: FOR_THIS_PERSON,
        attributes: 0,
        attribute: null_mut(),
        alias: none.as_mut_ptr(),
        user: user.as_mut_ptr(),
    };
    // SAFETY: every text ends with 0 and lives until the call returns, which only reads them.
    let written = unsafe { CredWriteW(&credential, 0) } != 0;
    let trouble = if written { None } else { Some(std::io::Error::last_os_error().to_string()) };
    secret.fill(0);
    trouble.map_or(Ok(()), Err)
}

/// Forgets the sign-in with this key. One that is not there is forgotten already.
pub fn forget(cloud: Kind, key: &str) -> Result<(), String> {
    // SAFETY: the name ends with 0.
    if unsafe { CredDeleteW(wide(&name(cloud, key)).as_ptr(), GENERIC, 0) } != 0 { Ok(()) } else { trouble().map_or(Ok(()), Err) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_that_of_the_old_program() {
        assert_eq!(name(Kind::Dropbox, " abc "), "dropbox-refresh-abc.OrbitReader");
        assert_eq!(name(Kind::Drive, "1-a.apps"), "google-refresh-1-a.apps.OrbitReader");
    }

    /// Under a name of its own that is gone afterwards; the sign-in of the person who runs this is neither read nor changed.
    #[test]
    fn a_sign_in_comes_back_and_can_be_forgotten() {
        let key = format!("orbit-test-{}", std::process::id());
        let now = |cloud: Kind| read(cloud, &key);
        for (cloud, other) in [(Kind::Dropbox, Kind::Drive), (Kind::Drive, Kind::Dropbox)] {
            assert_eq!(now(cloud), Ok(None));
            write(cloud, &key, "sl.token-Ω").unwrap();
            assert_eq!(now(cloud), Ok(Some("sl.token-Ω".to_owned())));
            // As long as they get in Drive: 512 letters.
            write(cloud, &key, &"1/another".repeat(57)).unwrap();
            assert_eq!((now(cloud), now(other)), (Ok(Some("1/another".repeat(57))), Ok(None)));
            assert_eq!((forget(cloud, &key), forget(cloud, &key), now(cloud)), (Ok(()), Ok(()), Ok(None)));
        }
    }
}
