//! Small, read-mostly registry helpers.
use super::wide;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
use windows::Win32::System::Registry::*;

pub struct Key(pub HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

impl Key {
    pub fn open(path: &str, rights: REG_SAM_FLAGS) -> Option<Key> {
        let mut k = HKEY::default();
        let r = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, &wide(path), None, rights, &mut k) };
        (r == ERROR_SUCCESS).then_some(Key(k))
    }

    pub fn create(path: &str) -> Option<Key> {
        let mut k = HKEY::default();
        let r = unsafe { RegCreateKeyExW(HKEY_LOCAL_MACHINE, &wide(path), None, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut k, None) };
        (r == ERROR_SUCCESS).then_some(Key(k))
    }

    pub fn strings(&self) -> Vec<(String, String)> {
        let mut out = vec![];
        let mut name = vec![0u16; 16384];
        let mut data = vec![0u8; 65536];
        for i in 0.. {
            let (mut nl, mut dl, mut ty) = (name.len() as u32, data.len() as u32, 0u32);
            let r = unsafe { RegEnumValueW(self.0, i, Some(windows::core::PWSTR(name.as_mut_ptr())), &mut nl, None, Some(&mut ty), Some(data.as_mut_ptr()), Some(&mut dl)) };
            if r == ERROR_NO_MORE_ITEMS {
                break;
            }
            if r != ERROR_SUCCESS {
                if i > 100_000 {
                    break;
                }
                continue;
            }
            if ty == REG_SZ.0 {
                out.push((String::from_utf16_lossy(&name[..nl as usize]), text(&data[..dl as usize])));
            }
        }
        out
    }

    pub fn string(&self, name: &str) -> Option<String> {
        let mut n = 0u32;
        let w = wide(name);
        unsafe {
            if RegQueryValueExW(self.0, &w, None, None, None, Some(&mut n)) != ERROR_SUCCESS {
                return None;
            }
            let mut b = vec![0u8; n as usize];
            if RegQueryValueExW(self.0, &w, None, None, Some(b.as_mut_ptr()), Some(&mut n)) != ERROR_SUCCESS {
                return None;
            }
            b.truncate(n as usize);
            Some(text(&b))
        }
    }

    pub fn dword(&self, name: &str) -> Option<u32> {
        let (mut v, mut n) = ([0u8; 4], 4u32);
        let r = unsafe { RegQueryValueExW(self.0, &wide(name), None, None, Some(v.as_mut_ptr()), Some(&mut n)) };
        (r == ERROR_SUCCESS && n == 4).then(|| u32::from_le_bytes(v))
    }

    pub fn set_string(&self, name: &str, v: &str) {
        let b: Vec<u8> = v.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        unsafe {
            let _ = RegSetValueExW(self.0, &wide(name), None, REG_SZ, Some(&b));
        }
    }

    pub fn set_dword(&self, name: &str, v: u32) {
        unsafe {
            let _ = RegSetValueExW(self.0, &wide(name), None, REG_DWORD, Some(&v.to_le_bytes()));
        }
    }
}

fn text(b: &[u8]) -> String {
    let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    String::from_utf16_lossy(&w)
}

pub fn delete_value(path: &str, name: &str) {
    if let Some(k) = Key::open(path, KEY_SET_VALUE) {
        unsafe {
            let _ = RegDeleteValueW(k.0, &wide(name));
        }
    }
}

pub fn delete_tree(path: &str) {
    unsafe {
        let _ = RegDeleteTreeW(HKEY_LOCAL_MACHINE, &wide(path));
    }
}
