//! Nettoyage du Gestionnaire d'identification Windows (D25).
//!
//! RMusic n'enregistre plus aucune autorisation. Ce module efface seulement
//! celle qu'une version antérieure de RMusic avait pu y laisser.

use windows::{
    core::{HSTRING, PCWSTR},
    Win32::Security::Credentials::{CredDeleteW, CRED_TYPE_GENERIC},
};

const TARGET_NAME: &str = "RMusic/google_oauth_refresh_v1";

pub(crate) fn forget_google_authorization() {
    let target = HSTRING::from(TARGET_NAME);
    // SAFETY: `target` is NUL-terminated and live for the duration of `CredDeleteW`.
    // Une entrée absente est le cas normal.
    unsafe {
        let _ = CredDeleteW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None);
    }
}
