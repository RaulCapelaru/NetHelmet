//! Everything that talks to Windows.
pub mod apps;
pub mod firewall;
pub mod net;
pub mod pipe;
pub mod registry;
pub mod service;
pub mod setup;
pub mod tray;
pub mod wfp;

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_MULTITHREADED};
use windows::Win32::UI::Shell::{SHGetKnownFolderPath, KF_FLAG_DEFAULT};

pub fn com() {
    // Returns an error when already initialised, which is fine.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

pub fn err(what: &str, e: impl std::fmt::Display) -> String {
    format!("{what}: {e}")
}

pub fn wide(s: &str) -> HSTRING {
    HSTRING::from(s)
}

pub fn known_folder(id: &windows::core::GUID) -> Result<std::path::PathBuf, String> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(|e| err("folder", e))?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0 as *const _));
        Ok(s.map_err(|e| err("folder", e))?.into())
    }
}

pub fn expand(s: &str) -> String {
    use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
    if !s.contains('%') {
        return s.into();
    }
    unsafe {
        let w = wide(s);
        let n = ExpandEnvironmentStringsW(&w, None);
        let mut b = vec![0u16; n as usize + 1];
        let n = ExpandEnvironmentStringsW(&w, Some(&mut b));
        if n == 0 { s.into() } else { String::from_utf16_lossy(&b[..n as usize - 1]) }
    }
}

/// A system tool by its full path, never looked up in the current folder.
pub fn system_tool(name: &str) -> std::path::PathBuf {
    use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
    let mut b = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(Some(&mut b)) } as usize;
    let mut p = std::path::PathBuf::from(String::from_utf16_lossy(&b[..n]));
    p.push(name);
    p
}

pub fn message(title: &str, text: &str, question: bool) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let style = if question { MB_YESNO | MB_ICONQUESTION } else { MB_OK | MB_ICONINFORMATION };
    unsafe { MessageBoxW(None, &wide(text), &wide(title), style | MB_SETFOREGROUND) == IDYES }
}

/// The wanted window size, made smaller when the desktop (without the taskbar) is small.
pub fn window_size(want: [f32; 2]) -> [f32; 2] {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::HiDpi::GetDpiForSystem;
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
    let mut r = RECT::default();
    let (ok, dpi) = unsafe { (SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_ok(), GetDpiForSystem()) };
    if !ok || dpi == 0 {
        return want;
    }
    let scale = dpi as f32 / 96.0;
    // Room for the title bar and some desktop around the window.
    let (w, h) = ((r.right - r.left) as f32 / scale, (r.bottom - r.top) as f32 / scale);
    [want[0].min(w * 0.92).max(1000.0), want[1].min(h * 0.88).max(600.0)]
}

pub fn elevated() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut t = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).is_err() {
            return false;
        }
        let (mut e, mut n) = (TOKEN_ELEVATION::default(), 0u32);
        let r = GetTokenInformation(t, TokenElevation, Some(&mut e as *mut _ as *mut _), std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut n);
        let _ = CloseHandle(t);
        r.is_ok() && e.TokenIsElevated != 0
    }
}

/// Runs this program again as administrator. Windows asks the user first.
/// Gives the exit code when asked to wait, and None when the user said no.
pub fn run_as_admin(args: &str, wait: bool) -> Option<u32> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let exe = wide(&std::env::current_exe().ok()?.to_string_lossy());
    let (verb, args) = (wide("runas"), wide(args));
    let mut i = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(exe.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&mut i).ok()?;
        let mut code = 0u32;
        if !i.hProcess.is_invalid() {
            if wait {
                WaitForSingleObject(i.hProcess, INFINITE);
                let _ = GetExitCodeProcess(i.hProcess, &mut code);
            }
            let _ = CloseHandle(i.hProcess);
        }
        Some(code)
    }
}

/// Brings an open NetHelmet window to the front.
pub fn show_open_window() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE};
    unsafe {
        let Ok(w) = FindWindowW(windows::core::w!("Window Class"), windows::core::w!("NetHelmet")) else { return false };
        if IsIconic(w).as_bool() {
            let _ = ShowWindow(w, SW_RESTORE);
        }
        SetForegroundWindow(w).as_bool()
    }
}

/// False when the user turned off animations in Windows.
pub fn animations() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
    let mut on = windows::core::BOOL(1);
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    on.as_bool()
}
