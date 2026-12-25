//! The encryption of the history and of what is exported.
//!
//! A random key encrypts the history. Windows protects the file with that key, so that only this
//! user can open it, and the password protects it too if there is one. Without a password, another
//! program of the same user could still do what Cesvy does to get the key.

use crate::config::MB_LIMITS;
use std::io::{Error, ErrorKind, Result};
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::*;
use windows::core::PCWSTR;

/// How every encrypted file starts. The older ones, which only Windows protected, do not have it.
const MARK: &[u8] = b"CSV1";
const NONCE: usize = 12;
const TAG: usize = 16;
/// A text comes in up to three formats. Only the 64-bit version can have made something larger,
/// which would not fit in the memory of the 32-bit one.
const MAX_BYTES: usize = 4 * (*MB_LIMITS.end() << 20);
pub const SALT: usize = 16;
/// Makes trying many passwords slow.
const ROUNDS: u64 = 600_000;
/// Programs that only ask Windows to open the file of the key do not get it.
const SECRET: &[u8] = b"Cesvy history key";

#[derive(Clone)]
pub struct Key([u8; 32]);

/// What the file of the key has.
pub enum StoredKey {
    Open(Key),
    /// Only the password opens it.
    Locked(Vec<u8>),
}

fn damaged() -> Error {
    ErrorKind::InvalidData.into()
}

pub fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG).ok()? };
    Ok(bytes)
}

/// `vec![0; size]` would close the program if there is not enough memory.
pub fn zeros(size: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(size)?;
    bytes.resize(size, 0);
    Ok(bytes)
}

impl Key {
    pub fn new() -> Result<Self> {
        random().map(Key)
    }

    pub fn from_password(password: &str, salt: &[u8]) -> Result<Self> {
        let mut key = [0; 32];
        let (password, salt) = (Some(password.as_bytes()), Some(salt));
        unsafe {
            let hash = BCRYPT_HMAC_SHA256_ALG_HANDLE;
            BCryptDeriveKeyPBKDF2(hash, password, salt, ROUNDS, &mut key, 0).ok()?;
        }
        Ok(Key(key))
    }

    /// The same name is needed to open it, so that no file can take the place of another.
    pub fn seal(&self, name: &str, bytes: &[u8]) -> Result<Vec<u8>> {
        let nonce = random::<NONCE>()?;
        let start = [MARK, &nonce].concat();
        let mut sealed = zeros(start.len() + TAG + bytes.len())?;
        sealed[..start.len()].copy_from_slice(&start);
        let (tag, output) = sealed[start.len()..].split_at_mut(TAG);
        self.cipher(name, nonce, tag, bytes, output, true)?;
        Ok(sealed)
    }

    pub fn open(&self, name: &str, sealed: &[u8]) -> Result<Vec<u8>> {
        if sealed.len() > MAX_BYTES {
            return Err(ErrorKind::FileTooLarge.into());
        }
        let rest = sealed.strip_prefix(MARK).ok_or_else(damaged)?;
        let (nonce, rest) = rest.split_first_chunk::<NONCE>().ok_or_else(damaged)?;
        let (tag, input) = rest.split_first_chunk::<TAG>().ok_or_else(damaged)?;
        let mut bytes = zeros(input.len())?;
        self.cipher(name, *nonce, &mut tag.clone(), input, &mut bytes, false)
            .map_err(|_| damaged())?;
        Ok(bytes)
    }

    /// AES-256-GCM, which writes the tag to encrypt and checks it to decrypt.
    fn cipher(
        &self,
        name: &str,
        mut nonce: [u8; NONCE],
        tag: &mut [u8],
        input: &[u8],
        output: &mut [u8],
        encrypt: bool,
    ) -> Result<()> {
        let mode = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
            cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
            dwInfoVersion: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
            pbNonce: nonce.as_mut_ptr(),
            cbNonce: NONCE as u32,
            pbAuthData: name.as_ptr() as *mut _,
            cbAuthData: name.len() as u32,
            pbTag: tag.as_mut_ptr(),
            cbTag: TAG as u32,
            ..Default::default()
        };
        let mut key = BCRYPT_KEY_HANDLE::default();
        unsafe {
            BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &mut key, None, &self.0, 0)
                .ok()?;
            let (input, output) = (Some(input), Some(output));
            let (mode, flags) = (Some((&raw const mode).cast()), BCRYPT_FLAGS(0));
            let result = if encrypt {
                BCryptEncrypt(key, input, mode, None, output, &mut 0, flags)
            } else {
                BCryptDecrypt(key, input, mode, None, output, &mut 0, flags)
            };
            let _ = BCryptDestroyKey(key);
            Ok(result.ok()?)
        }
    }

    /// What to write in the file of this key.
    pub fn store(&self, password: Option<&str>) -> Result<Vec<u8>> {
        let content = match password {
            None => self.0.to_vec(),
            Some(password) => {
                let salt = random::<SALT>()?;
                let sealed = Key::from_password(password, &salt)?.seal("key", &self.0)?;
                [&salt[..], &sealed].concat()
            }
        };
        windows_crypt(&content, SECRET, true)
    }
}

impl StoredKey {
    pub fn read(file: &[u8]) -> Result<Self> {
        let content = windows_crypt(file, SECRET, false)?;
        Ok(match content.as_slice().try_into() {
            Ok(key) => StoredKey::Open(Key(key)),
            Err(_) => StoredKey::Locked(content),
        })
    }
}

pub fn unlock(locked: &[u8], password: &str) -> Result<Key> {
    let (salt, sealed) = locked.split_at_checked(SALT).ok_or_else(damaged)?;
    let key = Key::from_password(password, salt)?.open("key", sealed)?;
    key.as_slice().try_into().map(Key).map_err(|_| damaged())
}

/// Whether a file is from before Cesvy had a key.
pub fn is_old(file: &[u8]) -> bool {
    !file.starts_with(MARK)
}

pub fn open_old(file: &[u8]) -> Result<Vec<u8>> {
    windows_crypt(file, &[], false)
}

/// The encryption of Windows, which depends on the user.
fn windows_crypt(bytes: &[u8], secret: &[u8], protect: bool) -> Result<Vec<u8>> {
    let blob = |bytes: &[u8]| CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut _,
    };
    let (input, secret) = (blob(bytes), blob(secret));
    let secret = (secret.cbData > 0).then_some(&raw const secret);
    let mut output = CRYPT_INTEGER_BLOB::default();
    let flags = CRYPTPROTECT_UI_FORBIDDEN;
    unsafe {
        if protect {
            CryptProtectData(&input, PCWSTR::null(), secret, None, None, flags, &mut output)
        } else {
            CryptUnprotectData(&input, None, secret, None, None, flags, &mut output)
        }
        .map_err(|e| Error::new(ErrorKind::InvalidData, e))?;
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(output.pbData.cast())));
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_same_key_and_name_open_it() {
        let key = Key::new().unwrap();
        for content in [&b""[..], b"text", &[7; 100_000]] {
            let sealed = key.seal("a", content).unwrap();
            assert_eq!(key.open("a", &sealed).unwrap(), content);
            assert!(key.open("b", &sealed).is_err());
            assert!(Key::new().unwrap().open("a", &sealed).is_err());
            for place in [0, 5, 20, sealed.len() - 1] {
                let mut changed = sealed.clone();
                changed[place] ^= 1;
                assert!(key.open("a", &changed).is_err());
            }
            assert!(key.open("a", &sealed[..sealed.len() - 1]).is_err());
        }
    }

    #[test]
    fn a_known_answer_of_pbkdf2() {
        // From another implementation: hashlib.pbkdf2_hmac('sha256', b'password', b'salt', 600000)
        let key = Key::from_password("password", b"salt").unwrap();
        let hex: String = key.0.iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(hex, "669cfe52482116fda1aa2cbe409b2f56c8e4563752b7a28f6eaab614ee005178");
    }

    #[test]
    fn the_password_locks_the_key() {
        let key = Key::new().unwrap();
        let open = key.store(None).unwrap();
        assert!(windows_crypt(&open, &[], false).is_err(), "Windows alone does not open it");
        assert!(matches!(StoredKey::read(&open), Ok(StoredKey::Open(same)) if same.0 == key.0));

        let file = key.store(Some("çé 😀 long")).unwrap();
        let Ok(StoredKey::Locked(locked)) = StoredKey::read(&file) else {
            panic!("it opened without the password");
        };
        assert_eq!(unlock(&locked, "çé 😀 long").unwrap().0, key.0);
        assert!(unlock(&locked, "").is_err() && unlock(&locked, "other").is_err());
    }
}
