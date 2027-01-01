//! Program names, icons, helper programs and installed games.
use super::{registry::Key, wide};
use crate::paths;
use std::path::Path;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Registry::KEY_READ;
use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

/// Name and publisher written in the program file.
pub fn describe(path: &str) -> (String, String) {
    unsafe {
        let w = wide(path);
        let n = GetFileVersionInfoSizeW(&w, None);
        if n == 0 {
            return Default::default();
        }
        let mut b = vec![0u8; n as usize];
        if GetFileVersionInfoW(&w, None, n, b.as_mut_ptr() as *mut _).is_err() {
            return Default::default();
        }
        let get = |q: &str| -> Option<(*const u8, usize)> {
            let (mut p, mut l) = (std::ptr::null_mut(), 0u32);
            (VerQueryValueW(b.as_ptr() as *const _, &wide(q), &mut p, &mut l).as_bool() && !p.is_null() && l > 0).then_some((p as *const u8, l as usize))
        };
        let Some((p, l)) = get(r"\VarFileInfo\Translation").filter(|t| t.1 >= 4) else { return Default::default() };
        let t = std::slice::from_raw_parts(p, l);
        let lang = format!("{:04x}{:04x}", u16::from_le_bytes([t[0], t[1]]), u16::from_le_bytes([t[2], t[3]]));
        let text = |f: &str| {
            get(&format!(r"\StringFileInfo\{lang}\{f}"))
                .map(|(p, l)| {
                    let s: Vec<u16> = (0..l).map(|i| (p as *const u16).add(i).read_unaligned()).take_while(|c| *c != 0).collect();
                    String::from_utf16_lossy(&s).trim().to_string()
                })
                .unwrap_or_default()
        };
        let mut name = text("FileDescription");
        if name.is_empty() || name.chars().count() > 48 {
            name = text("ProductName");
        }
        (name.chars().take(60).collect(), text("CompanyName").chars().take(60).collect())
    }
}

fn walk(dir: &Path, depth: u32, out: &mut Vec<String>, max: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        if out.len() >= max {
            return;
        }
        let Ok(t) = e.file_type() else { continue };
        let p = e.path();
        if t.is_dir() && depth > 0 {
            walk(&p, depth - 1, out, max);
        } else if t.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) {
            let s = p.to_string_lossy().into_owned();
            let n = paths::stem(&s).to_lowercase();
            if !["unins", "redist", "vc_red", "dxsetup", "crashpad", "crashreport", "crashhandler", "setup", "dotnet"].iter().any(|x| n.contains(x)) {
                out.push(s);
            }
        }
    }
}

pub fn helpers(path: &str) -> Vec<String> {
    let mut v = vec![];
    if let Some(d) = paths::app_folder(path) {
        walk(Path::new(d), 3, &mut v, 60);
        // Games inside Steam's own folder are found separately.
        v.retain(|p| !p.to_lowercase().contains("\\steamapps\\"));
    }
    v
}

/// Programs of games installed with Steam and Epic Games.
pub fn games() -> Vec<String> {
    let mut v = vec![];
    if let Some(root) = Key::open(r"SOFTWARE\WOW6432Node\Valve\Steam", KEY_READ).and_then(|k| k.string("InstallPath")) {
        let mut libs = vec![root.clone()];
        if let Ok(t) = std::fs::read_to_string(Path::new(&root).join(r"steamapps\libraryfolders.vdf")) {
            libs.extend(vdf_paths(&t));
        }
        libs.sort_by_key(|l| l.to_lowercase());
        libs.dedup_by_key(|l| l.to_lowercase());
        for l in libs {
            walk(&Path::new(&l).join(r"steamapps\common"), 5, &mut v, 450);
        }
    }
    if let Ok(pd) = super::known_folder(&windows::Win32::UI::Shell::FOLDERID_ProgramData) {
        for e in std::fs::read_dir(pd.join(r"Epic\EpicGamesLauncher\Data\Manifests")).into_iter().flatten().flatten() {
            let Ok(t) = std::fs::read_to_string(e.path()) else { continue };
            let Ok(j) = serde_json::from_str::<serde_json::Value>(&t) else { continue };
            if let Some(d) = j["InstallLocation"].as_str().filter(|d| d.len() > 3) {
                walk(Path::new(d), 5, &mut v, 600);
            }
        }
    }
    v
}

fn vdf_paths(t: &str) -> Vec<String> {
    t.lines()
        .filter_map(|l| {
            let mut q = l.split('"').skip(1).step_by(2);
            (q.next()? == "path").then(|| q.next().map(|p| p.replace("\\\\", "\\")))?
        })
        .collect()
}

/// The icon of a program as 32 by 32 RGBA pixels.
pub fn icon(path: &str) -> Option<(usize, Vec<u8>)> {
    unsafe {
        let mut fi = SHFILEINFOW::default();
        if SHGetFileInfoW(&wide(path), FILE_FLAGS_AND_ATTRIBUTES(0), Some(&mut fi), std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON) == 0 || fi.hIcon.is_invalid() {
            return None;
        }
        let mut ii = ICONINFO::default();
        let ok = GetIconInfo(fi.hIcon, &mut ii);
        let _ = DestroyIcon(fi.hIcon);
        ok.ok()?;
        let mut bm = BITMAP::default();
        GetObjectW(ii.hbmColor.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _));
        let n = bm.bmWidth;
        let mut px = vec![];
        if n > 0 && n <= 256 && n == bm.bmHeight {
            px = vec![0u8; (n * n * 4) as usize];
            let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: n, biHeight: -n, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let dc = GetDC(None);
            let got = GetDIBits(dc, ii.hbmColor, 0, n as u32, Some(px.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
            ReleaseDC(None, dc);
            if got == 0 {
                px.clear();
            }
        }
        let _ = DeleteObject(ii.hbmColor.into());
        let _ = DeleteObject(ii.hbmMask.into());
        if px.is_empty() {
            return None;
        }
        let opaque = px.chunks_exact(4).all(|c| c[3] == 0);
        for c in px.chunks_exact_mut(4) {
            c.swap(0, 2);
            if opaque {
                c[3] = 255;
            }
        }
        Some((n as usize, px))
    }
}
