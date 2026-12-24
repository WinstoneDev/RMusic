//! Windows Credential Manager storage for the Google OAuth refresh token (`D23`).
//!
//! Security invariants:
//! - Encrypted natively by Windows Credential Manager (never plaintext JSON on disk).
//! - Never exposed to JS, IPC, logs, diagnostics, or WebView.
//! - Deleted immediately on explicit user disconnect or upstream token revocation.

use crate::auth::{clear_bytes, clear_string};
use windows::{
    core::{HSTRING, PCWSTR, PWSTR},
    Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC,
    },
};

const TARGET_NAME: &str = "RMusic/google_oauth_refresh_v1";
const MAX_TOKEN_BYTES: usize = 4096;

pub(crate) fn save_refresh_token(token: &str) -> Result<(), ()> {
    let trimmed = token.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_TOKEN_BYTES {
        return Err(());
    }
    let target = HSTRING::from(TARGET_NAME);
    let user = HSTRING::from("rmusic-oauth");
    let mut blob = trimmed.as_bytes().to_vec();
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_ptr() as *mut u16),
        UserName: PWSTR(user.as_ptr() as *mut u16),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: `target`, `user`, and `blob` remain alive and valid for the duration of `CredWriteW`.
    let result = unsafe { CredWriteW(&cred, 0) };
    clear_bytes(&mut blob);
    result.map_err(|_| ())
}

pub(crate) fn load_refresh_token() -> Option<String> {
    let target = HSTRING::from(TARGET_NAME);
    let mut ptr: *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: `target` is NUL-terminated and live; `ptr` is freed via `CredFree` on success.
    unsafe {
        if CredReadW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None, &mut ptr).is_err()
            || ptr.is_null()
        {
            return None;
        }
        let cred = &*ptr;
        let out = if !cred.CredentialBlob.is_null()
            && cred.CredentialBlobSize > 0
            && (cred.CredentialBlobSize as usize) <= MAX_TOKEN_BYTES
        {
            let slice =
                std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize);
            std::str::from_utf8(slice).ok().map(str::to_owned)
        } else {
            None
        };
        CredFree(ptr.cast());
        out.filter(|s| {
            let ok = !s.trim().is_empty();
            if !ok {
                let mut copy = s.clone();
                clear_string(&mut copy);
            }
            ok
        })
    }
}

pub(crate) fn delete_refresh_token() -> Result<(), ()> {
    let target = HSTRING::from(TARGET_NAME);
    // SAFETY: `target` is NUL-terminated and live for the duration of `CredDeleteW`.
    unsafe {
        let _ = CredDeleteW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None);
    }
    Ok(())
}
