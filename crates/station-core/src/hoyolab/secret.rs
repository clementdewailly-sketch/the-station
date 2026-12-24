//! Chiffrement de la session par Windows (DPAPI) : le fichier ne s'ouvre
//! qu'avec ce compte Windows, sur ce PC. Ailleurs, rien n'est jamais gardé.

pub use os::{open, seal};

#[cfg(windows)]
mod os {
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    const EMPTY: CRYPT_INTEGER_BLOB = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };

    fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr().cast_mut() }
    }

    /// Copie puis libère ce que Windows a rendu.
    ///
    /// # Safety
    /// `out` vient d'un appel réussi à l'une des deux fonctions ci-dessous.
    unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        unsafe {
            let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            LocalFree(out.pbData.cast());
            bytes
        }
    }

    pub fn seal(plain: &[u8]) -> Option<Vec<u8>> {
        let mut out = EMPTY;
        // SAFETY : l'entrée est seulement lue ; `out` est rempli en cas de succès.
        unsafe {
            let ok = CryptProtectData(&blob(plain), null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out);
            (ok != 0).then(|| take(out))
        }
    }

    pub fn open(sealed: &[u8]) -> Option<Vec<u8>> {
        let mut out = EMPTY;
        // SAFETY : comme ci-dessus.
        unsafe {
            let ok = CryptUnprotectData(&blob(sealed), null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out);
            (ok != 0).then(|| take(out))
        }
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn round_trip() {
            let sealed = super::seal(b"essai").unwrap();
            assert!(!sealed.windows(5).any(|w| w == b"essai"));
            assert_eq!(super::open(&sealed).unwrap(), b"essai");
            assert!(super::open(b"autre chose").is_none());
        }
    }
}

#[cfg(not(windows))]
mod os {
    pub fn seal(_: &[u8]) -> Option<Vec<u8>> {
        None
    }

    pub fn open(_: &[u8]) -> Option<Vec<u8>> {
        None
    }
}
