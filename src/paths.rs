//! Working with Windows paths as text, so the logic can be tested anywhere.

pub fn file_name(p: &str) -> &str {
    p.rsplit(['\\', '/']).next().unwrap_or(p)
}

pub fn stem(p: &str) -> &str {
    let f = file_name(p);
    match f.len().checked_sub(4) {
        Some(n) if f.is_char_boundary(n) && f[n..].eq_ignore_ascii_case(".exe") => &f[..n],
        _ => f,
    }
}

pub fn parent(p: &str) -> &str {
    p.rfind(['\\', '/']).map_or("", |i| &p[..i])
}

/// True for folder names such as `app-1.0.9163` or `Vendor.App_2.3.0.0_x64__abc`.
fn versioned(seg: &str) -> bool {
    let b = seg.as_bytes();
    b.windows(3).any(|w| w[0].is_ascii_digit() && w[1] == b'.' && w[2].is_ascii_digit())
}

/// Identity of a program that survives updates: version folders become `*`.
pub fn key(path: &str) -> String {
    let p = path.replace('/', "\\").to_lowercase();
    let n = p.matches('\\').count();
    p.split('\\')
        .enumerate()
        .map(|(i, s)| {
            if i == n || !versioned(s) {
                return s.to_string();
            }
            // Keep the product name so two packaged apps never share a key.
            let cut = s.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
            format!("{}*{}", &s[..cut], if s.contains("__") { &s[s.rfind("__").unwrap()..] } else { "" })
        })
        .collect::<Vec<_>>()
        .join("\\")
}

/// Programs that belong to Windows itself and must not be cut off by accident.
pub fn is_windows(path: &str) -> bool {
    let p = path.to_lowercase();
    p.get(1..).is_some_and(|r| r.starts_with(":\\windows\\")) || !p.contains('\\')
}

/// Blocking these breaks name lookup, sign-in or the whole network.
pub fn is_critical(path: &str) -> bool {
    is_windows(path)
        && matches!(
            stem(path).to_lowercase().as_str(),
            "svchost" | "lsass" | "services" | "system" | "wininit" | "winlogon" | "csrss" | "smss" | "dwm" | "explorer"
        )
}

/// A folder that belongs to one app, where helper programs can be looked up.
pub fn app_folder(path: &str) -> Option<&str> {
    let dir = parent(path);
    let low = dir.to_lowercase();
    let depth = low.matches('\\').count();
    let own = low.contains(":\\program files") && depth >= 2
        || low.contains("\\appdata\\local\\") && low.split("\\appdata\\local\\").nth(1).is_some_and(|r| !r.is_empty() && !r.starts_with("temp"))
        || low.contains("\\appdata\\roaming\\") && low.split("\\appdata\\roaming\\").nth(1).is_some_and(|r| !r.is_empty())
        || low.contains("\\steamapps\\common\\");
    (own && !is_windows(path) && !low.ends_with("\\common files")).then_some(dir)
}

pub fn hash(s: &str) -> u64 {
    // FNV-1a: stable between versions, unlike the standard hasher.
    s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_keep_the_same_key() {
        let a = key(r"C:\Users\A\AppData\Local\Discord\app-1.0.9163\Discord.exe");
        assert_eq!(a, key(r"c:\users\a\appdata\local\discord\app-1.0.9200\discord.exe"));
        assert_ne!(a, key(r"C:\Users\A\AppData\Local\Discord\Discord.exe"));
        let w = key(r"C:\Program Files\WindowsApps\SpotifyAB.SpotifyMusic_1.2.3.0_x64__zpdnekdrzrea0\Spotify.exe");
        assert!(w.contains("spotifyab.spotifymusic_*__zpdnekdrzrea0"), "{w}");
    }

    #[test]
    fn windows_programs_are_recognised() {
        assert!(is_critical(r"C:\Windows\System32\svchost.exe"));
        assert!(is_windows(r"D:\WINDOWS\System32\curl.exe") && !is_critical(r"C:\Windows\System32\curl.exe"));
        assert!(!is_critical(r"C:\Program Files\X\svchost.exe"));
        assert!(!is_windows(r"C:\WindowsTools\a.exe"));
        assert!(is_critical("System"));
    }

    #[test]
    fn helper_folder_is_never_a_shared_one() {
        assert_eq!(app_folder(r"C:\Program Files (x86)\Steam\steam.exe"), Some(r"C:\Program Files (x86)\Steam"));
        for p in [r"C:\Users\A\Downloads\x.exe", r"C:\x.exe", r"C:\Program Files\x.exe", r"C:\Windows\System32\curl.exe", r"C:\Users\A\AppData\Local\Temp\x.exe", r"C:\Users\A\AppData\Local\x.exe"] {
            assert_eq!(app_folder(p), None, "{p}");
        }
    }

    #[test]
    fn stems() {
        assert_eq!(stem(r"C:\a\Discord.EXE"), "Discord");
        assert_eq!(stem("System"), "System");
        assert_eq!(stem("é"), "é");
    }
}
