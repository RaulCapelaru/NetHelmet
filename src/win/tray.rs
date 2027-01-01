//! The icon next to the clock. It runs as the signed-in user without
//! administrator rights, so it can only read the status. Changing the profile
//! starts NetHelmet as administrator, and Windows asks for permission.
use super::{pipe, run_as_admin, setup, wide};
use crate::explain::{self, Lang};
use crate::model::*;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("NetHelmet.Tray");
const ICON: u32 = WM_APP + 1;
const NEWS: u32 = WM_APP + 2;
/// NIN_SELECT chosen with the keyboard.
const KEY_SELECT: u32 = 0x401;
const OPEN: usize = 1;
const EXIT: usize = 2;
const PROFILES: [(Profile, &str); 5] = [(Profile::Home, "home"), (Profile::Public, "public"), (Profile::Gaming, "gaming"), (Profile::Streaming, "streaming"), (Profile::Lockdown, "lockdown")];

const QUIT_EVENT: PCWSTR = w!("Local\\NetHelmet.Quit");
static QUIT: AtomicBool = AtomicBool::new(false);

/// What was heard last. None means the service does not answer.
static NOW: Mutex<Option<Status>> = Mutex::new(None);
static REBORN: OnceLock<u32> = OnceLock::new();

pub fn profile_word(w: &str) -> Option<&'static str> {
    PROFILES.iter().find(|p| p.1 == w).map(|p| p.1)
}

/// Runs as administrator: asks the service to change the profile.
pub fn set_profile(word: &str) -> Result<(), String> {
    let p = PROFILES.iter().find(|p| p.1 == word).ok_or("unknown profile")?.0;
    match pipe::Client::connect().and_then(|mut c| c.ask(&Req::SetProfile(p))) {
        Ok(Resp::Err(e)) => Err(e),
        Ok(_) => Ok(()),
        Err(e) => Err(super::err("the NetHelmet service did not answer", e)),
    }
}

fn now() -> Option<Status> {
    NOW.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn put(to: &mut [u16], s: &str) {
    let mut v: Vec<u16> = s.encode_utf16().take(to.len() - 1).collect();
    v.push(0);
    to[..v.len()].copy_from_slice(&v);
}

fn data(h: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, ..Default::default() }
}

unsafe fn draw(h: HWND, add: bool) {
    if QUIT.load(Ordering::SeqCst) {
        return;
    }
    let s = now();
    let l = Lang(s.as_ref().is_some_and(|s| s.ro));
    let (id, tip) = match &s {
        None => (4usize, "NetHelmet: service not running / serviciul nu rulează".to_string()),
        Some(s) if !s.firewall_on => (3, l.t("NetHelmet: Windows Firewall is off", "NetHelmet: Windows Firewall este oprit").into()),
        Some(s) if s.pending > 0 => (3, format!("NetHelmet: {} {}", l.t("new rules to check:", "reguli noi de verificat:"), s.pending)),
        Some(s) => (2, format!("NetHelmet: {} {}", l.t("on, profile", "pornit, profil"), explain::profile(s.profile, l))),
    };
    unsafe {
        let mut d = data(h);
        d.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE | NIF_SHOWTIP;
        d.uCallbackMessage = ICON;
        let n = GetSystemMetrics(SM_CXSMICON);
        let inst = GetModuleHandleW(None).unwrap_or_default();
        // Shared icons are kept by Windows and need no cleanup.
        if let Ok(i) = LoadImageW(Some(inst.into()), PCWSTR(id as *const u16), IMAGE_ICON, n, n, LR_SHARED) {
            d.hIcon = HICON(i.0);
        }
        put(&mut d.szTip, &tip);
        if add || !Shell_NotifyIconW(NIM_MODIFY, &d).as_bool() {
            let _ = Shell_NotifyIconW(NIM_ADD, &d);
            let mut v = data(h);
            v.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &v);
        }
    }
}

unsafe fn tell(h: HWND, n: &Notice, ro: bool) {
    if QUIT.load(Ordering::SeqCst) {
        return;
    }
    let l = Lang(ro);
    let mut d = data(h);
    d.uFlags = NIF_INFO;
    d.dwInfoFlags = NIIF_WARNING | NIIF_RESPECT_QUIET_TIME;
    put(&mut d.szInfoTitle, l.t("New firewall rule", "Regulă nouă în firewall"));
    let s = if n.count > 1 {
        format!("{} {}", n.count, l.t("new rules were added. Click to check them.", "reguli noi adăugate. Apasă ca să le verifici."))
    } else {
        format!("{} {}", n.app, l.t("has a new rule. Click to keep it or undo it.", "are o regulă nouă. Apasă ca s-o păstrezi sau s-o anulezi."))
    };
    put(&mut d.szInfo, &s);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &d);
    }
}

/// Waiting for the permission prompt must not freeze the icon.
fn launch(args: &'static str) {
    static LAST: AtomicI64 = AtomicI64::new(0);
    // A double click must not ask for permission twice.
    let t = chrono::Utc::now().timestamp_millis();
    if t - LAST.swap(t, Ordering::SeqCst) < 1500 {
        return;
    }
    std::thread::spawn(move || {
        super::com();
        run_as_admin(args, false);
    });
}

/// Closes the icon and tells an open window to close. The window runs as
/// administrator and ignores messages from here, so it watches an event.
unsafe fn quit(h: HWND) {
    QUIT.store(true, Ordering::SeqCst);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data(h));
        if let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, QUIT_EVENT) {
            let _ = SetEvent(e);
            let _ = CloseHandle(e);
        }
    }
    let id = h.0 as isize;
    std::thread::spawn(move || {
        // Long enough for the window to notice.
        std::thread::sleep(Duration::from_secs(3));
        let _ = unsafe { PostMessageW(Some(HWND(id as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    });
}

/// True after the user picked Quit in the menu.
pub fn quit_asked() -> bool {
    unsafe {
        let Ok(e) = OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, QUIT_EVENT) else { return false };
        let r = WaitForSingleObject(e, 0) == WAIT_OBJECT_0;
        let _ = CloseHandle(e);
        r
    }
}

pub fn is_open() -> bool {
    unsafe { FindWindowW(CLASS, None) }.is_ok()
}

unsafe fn menu(h: HWND) {
    let s = now();
    let l = Lang(s.as_ref().is_some_and(|s| s.ro));
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return };
        let add = |flags: MENU_ITEM_FLAGS, id: usize, t: &str| {
            let _ = AppendMenuW(m, flags, id, &wide(t));
        };
        add(MF_STRING, OPEN, l.t("Open NetHelmet", "Deschide NetHelmet"));
        let _ = SetMenuDefaultItem(m, OPEN as u32, 0);
        add(MF_SEPARATOR, 0, "");
        for (i, (p, _)) in PROFILES.iter().enumerate() {
            let on = s.as_ref().is_some_and(|s| s.profile == *p);
            let f = MF_STRING | if on { MF_CHECKED } else { MF_UNCHECKED } | if s.is_none() { MF_GRAYED } else { MF_ENABLED };
            add(f, 10 + i, explain::profile(*p, l));
        }
        add(MF_SEPARATOR, 0, "");
        add(MF_STRING, EXIT, l.t("Quit (protection stays on)", "Ieșire (protecția rămâne pornită)"));
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        // Without this the menu would stay open after a click elsewhere.
        let _ = SetForegroundWindow(h);
        let pick = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, at.x, at.y, None, h, None).0 as usize;
        let _ = PostMessageW(Some(h), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(m);
        match pick {
            OPEN => launch(""),
            EXIT => quit(h),
            10..=14 if s.is_some_and(|s| s.profile != PROFILES[pick - 10].0) => launch(match pick {
                10 => "--profile home",
                11 => "--profile public",
                12 => "--profile gaming",
                13 => "--profile streaming",
                _ => "--profile lockdown",
            }),
            _ => {}
        }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            ICON => match (lp.0 as u32) & 0xffff {
                NIN_SELECT | KEY_SELECT => launch(""),
                WM_CONTEXTMENU => menu(h),
                NIN_BALLOONUSERCLICK => launch("--page guard"),
                _ => {}
            },
            NEWS => {
                draw(h, false);
                if wp.0 == 1 {
                    if let Some((n, ro)) = now().and_then(|s| s.notice.map(|n| (n, s.ro))) {
                        tell(h, &n, ro);
                    }
                }
            }
            WM_CLOSE => {
                let _ = DestroyWindow(h);
            }
            WM_DESTROY => {
                let _ = Shell_NotifyIconW(NIM_DELETE, &data(h));
                PostQuitMessage(0);
            }
            // The taskbar was restarted and forgot every icon.
            _ if REBORN.get() == Some(&m) => draw(h, true),
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        LRESULT(0)
    }
}

fn watch(h: isize) {
    let post = |m: u32, w: usize| unsafe {
        let _ = PostMessageW(Some(HWND(h as *mut _)), m, WPARAM(w), LPARAM(0));
    };
    let started = chrono::Utc::now().timestamp();
    let (mut seen, mut misses, mut last) = (started - 30, 0u32, None);
    loop {
        let s = pipe::status().ok();
        match &s {
            Some(s) => {
                misses = 0;
                // Turned off in Settings, or replaced by a newer version.
                if !s.tray || s.version != VERSION {
                    return post(WM_CLOSE, 0);
                }
            }
            None => {
                misses += 1;
                if misses > 5 && setup::status() == setup::Status::NotInstalled {
                    return post(WM_CLOSE, 0);
                }
            }
        }
        // One missed answer is not a stopped service.
        if (s.is_some() || misses >= 3) && s != last {
            let news = s.as_ref().and_then(|s| s.notice.as_ref()).is_some_and(|n| n.at > seen);
            if let Some(n) = s.as_ref().and_then(|s| s.notice.as_ref()) {
                seen = seen.max(n.at);
            }
            *NOW.lock().unwrap_or_else(|e| e.into_inner()) = s.clone();
            last = s;
            post(NEWS, news as usize);
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

pub fn run() {
    unsafe {
        // One icon per user. A new version waits for the old one to leave.
        let Ok(one) = CreateMutexW(None, false, w!("Local\\NetHelmet.Tray")) else { return };
        let r = WaitForSingleObject(one, 10_000);
        if r != WAIT_OBJECT_0 && r != WAIT_ABANDONED {
            return;
        }
        *NOW.lock().unwrap_or_else(|e| e.into_inner()) = pipe::status().ok();
        // Kept open until the icon is gone.
        let _quit = CreateEventW(None, true, false, QUIT_EVENT);
        let inst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&c);
        let _ = REBORN.set(RegisterWindowMessageW(w!("TaskbarCreated")));
        let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), CLASS, w!("NetHelmet icon"), WINDOW_STYLE(0), 0, 0, 0, 0, None, None, Some(inst), None) else { return };
        draw(h, true);
        let id = h.0 as isize;
        std::thread::spawn(move || watch(id));
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

/// Asks an open icon to leave, before an update or removal.
pub fn close() {
    unsafe {
        for _ in 0..20 {
            let Ok(h) = FindWindowW(CLASS, None) else { return };
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
            std::thread::sleep(Duration::from_millis(150));
        }
    }
}

/// Called by the service: starts the icon for everyone signed in now, with
/// their own rights and not those of the service.
pub fn start_for_users() {
    use windows::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
    use windows::Win32::System::RemoteDesktop::*;
    let Ok(exe) = setup::installed_exe() else { return };
    unsafe {
        let (mut list, mut n) = (std::ptr::null_mut(), 0u32);
        if WTSEnumerateSessionsW(None, 0, 1, &mut list, &mut n).is_err() {
            return;
        }
        for s in std::slice::from_raw_parts(list, n as usize).iter().filter(|s| s.State == WTSActive) {
            let mut token = HANDLE::default();
            if WTSQueryUserToken(s.SessionId, &mut token).is_err() {
                continue;
            }
            let mut env = std::ptr::null_mut();
            let _ = CreateEnvironmentBlock(&mut env, Some(token), false);
            let app: HSTRING = wide(&exe.to_string_lossy());
            let mut line: Vec<u16> = format!("\"{}\" --tray", exe.display()).encode_utf16().chain([0]).collect();
            let mut desk: Vec<u16> = "winsta0\\default".encode_utf16().chain([0]).collect();
            let si = STARTUPINFOW { cb: std::mem::size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(desk.as_mut_ptr()), ..Default::default() };
            let mut pi = PROCESS_INFORMATION::default();
            if CreateProcessAsUserW(Some(token), &app, Some(PWSTR(line.as_mut_ptr())), None, None, false, CREATE_UNICODE_ENVIRONMENT, (!env.is_null()).then_some(env as *const _), None, &si, &mut pi).is_ok() {
                let _ = CloseHandle(pi.hProcess);
                let _ = CloseHandle(pi.hThread);
            }
            if !env.is_null() {
                let _ = DestroyEnvironmentBlock(env);
            }
            let _ = CloseHandle(token);
        }
        WTSFreeMemory(list as *mut _);
    }
}
