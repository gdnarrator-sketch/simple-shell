//! Small secrets kept where the system keeps passwords: Windows' credential vault, or the Mac's keychain.
/// Everything SimpleOS keeps there is under names that begin like this.
#[cfg(any(windows, target_os = "macos"))]
const NAME: &str = "SimpleShell";

#[cfg(windows)]
mod os {
    use super::NAME;
    use crate::win::shellio::hs;
    use windows::core::PWSTR;
    use windows::Win32::Security::Credentials::*;
    fn name(k: &str) -> windows::core::HSTRING {
        hs(&format!("{NAME}/{k}"))
    }
    pub fn put(k: &str, v: &[u8]) -> bool {
        let n = name(k);
        let mut user: Vec<u16> = "Simple Shell".encode_utf16().chain([0]).collect();
        let mut b = v.to_vec();
        let c = CREDENTIALW { Type: CRED_TYPE_GENERIC, TargetName: PWSTR(n.as_ptr() as *mut _), CredentialBlobSize: b.len() as u32, CredentialBlob: b.as_mut_ptr(), Persist: CRED_PERSIST_ENTERPRISE, UserName: PWSTR(user.as_mut_ptr()), ..Default::default() };
        // the kind that a Microsoft account may carry to the person's other PCs
        unsafe { CredWriteW(&c, 0) }.is_ok()
    }
    pub fn get(k: &str) -> Option<Vec<u8>> {
        let mut c = std::ptr::null_mut();
        unsafe {
            CredReadW(&name(k), CRED_TYPE_GENERIC, None, &mut c).ok()?;
            let v = std::slice::from_raw_parts((*c).CredentialBlob, (*c).CredentialBlobSize as usize).to_vec();
            CredFree(c as *const _);
            Some(v)
        }
    }
    pub fn drop(k: &str) {
        unsafe {
            let _ = CredDeleteW(&name(k), CRED_TYPE_GENERIC, None);
        }
    }
}
#[cfg(target_os = "macos")]
mod os {
    use super::NAME;
    use std::ffi::c_void;
    #[link(name = "Security", kind = "framework")]
    extern "C" {
        fn SecKeychainAddGenericPassword(k: *const c_void, sl: u32, s: *const u8, al: u32, a: *const u8, pl: u32, p: *const u8, i: *mut *const c_void) -> i32;
        fn SecKeychainFindGenericPassword(k: *const c_void, sl: u32, s: *const u8, al: u32, a: *const u8, pl: *mut u32, p: *mut *mut u8, i: *mut *const c_void) -> i32;
        fn SecKeychainItemDelete(i: *const c_void) -> i32;
        fn SecKeychainItemFreeContent(a: *const c_void, d: *mut u8) -> i32;
    }
    pub fn put(k: &str, v: &[u8]) -> bool {
        drop(k);
        unsafe { SecKeychainAddGenericPassword(std::ptr::null(), NAME.len() as u32, NAME.as_ptr(), k.len() as u32, k.as_ptr(), v.len() as u32, v.as_ptr(), std::ptr::null_mut()) == 0 }
    }
    pub fn get(k: &str) -> Option<Vec<u8>> {
        let (mut n, mut p) = (0u32, std::ptr::null_mut());
        unsafe {
            if SecKeychainFindGenericPassword(std::ptr::null(), NAME.len() as u32, NAME.as_ptr(), k.len() as u32, k.as_ptr(), &mut n, &mut p, std::ptr::null_mut()) != 0 {
                return None;
            }
            let v = std::slice::from_raw_parts(p, n as usize).to_vec();
            SecKeychainItemFreeContent(std::ptr::null(), p);
            Some(v)
        }
    }
    pub fn drop(k: &str) {
        let mut i = std::ptr::null();
        unsafe {
            if SecKeychainFindGenericPassword(std::ptr::null(), NAME.len() as u32, NAME.as_ptr(), k.len() as u32, k.as_ptr(), std::ptr::null_mut(), std::ptr::null_mut(), &mut i) == 0 {
                SecKeychainItemDelete(i);
            }
        }
    }
}
/// Off Windows and the Mac there is only a file, for trying things out.
#[cfg(not(any(windows, target_os = "macos")))]
mod os {
    fn file(k: &str) -> std::path::PathBuf {
        crate::config::dir().join(format!("vault-{k}"))
    }
    pub fn put(k: &str, v: &[u8]) -> bool {
        std::fs::write(file(k), v).is_ok()
    }
    pub fn get(k: &str) -> Option<Vec<u8>> {
        std::fs::read(file(k)).ok()
    }
    pub fn drop(k: &str) {
        let _ = std::fs::remove_file(file(k));
    }
}
pub use os::{drop, get, put};
/// The names in use, so uninstalling can take them along.
pub const KEYS: &[&str] = &["isender", "drive", "drive-key"];
pub fn forget() {
    for a in crate::config::Config::load().mail { drop(&format!("mail:{}", a.mail)) }
    for k in KEYS {
        drop(k)
    }
}
