//! Windows auto-start management via HKCU\Software\Microsoft\Windows\CurrentVersion\Run.

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::ptr;

    use crate::win32::wide;

    type HKEY = *mut c_void;
    const HKEY_CURRENT_USER: HKEY = 0x8000_0001usize as HKEY;
    const KEY_QUERY_VALUE: u32 = 0x0001;
    const KEY_SET_VALUE: u32 = 0x0002;
    const REG_SZ: u32 = 1;
    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const VALUE_NAME: &str = "DockTip";

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(hkey: HKEY, subkey: *const u16, opts: u32, sam: u32, out: *mut HKEY) -> i32;
        fn RegQueryValueExW(
            hkey: HKEY,
            name: *const u16,
            reserved: *const u32,
            kind: *mut u32,
            data: *mut u8,
            len: *mut u32,
        ) -> i32;
        fn RegSetValueExW(
            hkey: HKEY,
            name: *const u16,
            reserved: u32,
            kind: u32,
            data: *const u8,
            len: u32,
        ) -> i32;
        fn RegDeleteValueW(hkey: HKEY, name: *const u16) -> i32;
        fn RegCloseKey(hkey: HKEY) -> i32;
    }

    pub fn is_enabled() -> bool {
        unsafe {
            let mut key: HKEY = ptr::null_mut();
            let sub = wide(RUN_KEY);
            if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_QUERY_VALUE, &mut key) != 0 {
                return false;
            }
            let name = wide(VALUE_NAME);
            let mut kind = 0u32;
            let mut len = 0u32;
            let ok = RegQueryValueExW(key, name.as_ptr(), ptr::null(), &mut kind, ptr::null_mut(), &mut len) == 0
                && kind == REG_SZ
                && len > 2;
            RegCloseKey(key);
            ok
        }
    }

    pub fn set_enabled(enable: bool) -> bool {
        unsafe {
            let mut key: HKEY = ptr::null_mut();
            let sub = wide(RUN_KEY);
            if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_SET_VALUE, &mut key) != 0 {
                return false;
            }
            let name = wide(VALUE_NAME);
            let ok = if enable {
                let exe = std::env::current_exe()
                    .ok()
                    .and_then(|p| p.to_str().map(|s| format!("\"{s}\"")))
                    .unwrap_or_default();
                if exe.is_empty() {
                    false
                } else {
                    let val = wide(&exe);
                    let bytes = (val.len() * 2) as u32;
                    RegSetValueExW(key, name.as_ptr(), 0, REG_SZ, val.as_ptr() as *const u8, bytes) == 0
                }
            } else {
                let rc = RegDeleteValueW(key, name.as_ptr());
                rc == 0 || rc == 2 // ERROR_FILE_NOT_FOUND
            };
            RegCloseKey(key);
            ok
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn is_enabled() -> bool {
        false
    }
    pub fn set_enabled(_enable: bool) -> bool {
        true
    }
}

pub fn is_enabled() -> bool {
    imp::is_enabled()
}

pub fn set_enabled(enable: bool) -> bool {
    imp::set_enabled(enable)
}
