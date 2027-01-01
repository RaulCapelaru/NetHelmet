//! The background service.
use super::*;
use crate::core::{Core, Desired, Drop, Platform, RawConn};
use crate::model::*;
use crate::regrule::RegRule;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use windows_service::service::*;
use windows_service::service_control_handler::{self, ServiceControlHandlerResult};

pub const SERVICE: &str = "NetHelmet";

/// Saved data lives next to the program, where only administrators can write.
pub fn data_dir() -> Result<PathBuf, String> {
    Ok(setup::install_dir()?.join("data"))
}

pub struct Real {
    changed: Arc<AtomicBool>,
    drops: mpsc::Receiver<Drop>,
    net: Option<(String, String)>,
    net_at: i64,
}

impl Platform for Real {
    fn now(&self) -> i64 {
        chrono::Utc::now().timestamp()
    }
    fn local(&self) -> (u8, u16) {
        crate::local_now()
    }
    fn apply(&mut self, want: &Desired, orig: &mut Option<OrigPolicy>) -> Result<(), String> {
        firewall::apply(want, orig)
    }
    fn rules(&mut self) -> Result<Vec<RegRule>, String> {
        firewall::read_rules()
    }
    fn rules_changed(&mut self) -> bool {
        self.changed.swap(false, Ordering::SeqCst)
    }
    fn conns(&mut self) -> Vec<RawConn> {
        net::connections()
    }
    fn drops(&mut self) -> Vec<Drop> {
        self.drops.try_iter().take(2000).collect()
    }
    fn network(&mut self) -> Option<(String, String)> {
        let now = self.now();
        if now - self.net_at >= 6 {
            self.net_at = now;
            self.net = net::current();
        }
        self.net.clone()
    }
    fn firewall_on(&mut self) -> bool {
        firewall::is_on().unwrap_or(true)
    }
    fn turn_on(&mut self) -> Result<(), String> {
        firewall::turn_on()
    }
    fn describe(&mut self, path: &str) -> (String, String) {
        apps::describe(path)
    }
    fn title(&mut self, name: &str) -> String {
        if !name.starts_with('@') {
            return name.into();
        }
        let mut b = [0u16; 512];
        match unsafe { windows::Win32::UI::Shell::SHLoadIndirectString(&wide(name), &mut b, None) } {
            Ok(()) => String::from_utf16_lossy(&b).split('\0').next().unwrap_or(name).to_string(),
            Err(_) => name.into(),
        }
    }
    fn exists(&self, path: &str) -> bool {
        std::path::Path::new(path).is_file()
    }
    fn helpers(&mut self, path: &str) -> Vec<String> {
        apps::helpers(path)
    }
    fn games(&mut self) -> Vec<String> {
        apps::games()
    }
    fn remove_rule(&mut self, id: &str) -> Result<(), String> {
        firewall::remove_rule(id)
    }
    fn disable_rule(&mut self, id: &str) -> Result<(), String> {
        firewall::disable_rule(id)
    }
    fn remote_desktop(&mut self) -> bool {
        firewall::remote_desktop()
    }
    fn notify(&mut self, title: &str, text: &str) {
        use windows::Win32::System::RemoteDesktop::*;
        use windows::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MESSAGEBOX_RESULT};
        unsafe {
            let s = WTSGetActiveConsoleSessionId();
            if s == u32::MAX {
                return;
            }
            let (t, x) = (wide(title), wide(text));
            let mut r = MESSAGEBOX_RESULT::default();
            let _ = WTSSendMessageW(None, s, PCWSTR(t.as_ptr()), t.len() as u32 * 2, PCWSTR(x.as_ptr()), x.len() as u32 * 2, MB_OK | MB_ICONINFORMATION, 120, &mut r, false);
        }
    }
    fn tray(&mut self, on: bool) {
        setup::tray_at_sign_in(on);
        if on {
            tray::start_for_users();
        }
    }
    fn save(&mut self, state: &State, events: &VecDeque<Event>) -> Result<(), String> {
        let d = data_dir()?;
        std::fs::create_dir_all(&d).map_err(|e| err("save", e))?;
        for (name, body) in [("state.json", serde_json::to_vec(state)), ("timeline.json", serde_json::to_vec(events))] {
            let tmp = d.join(format!("{name}.new"));
            std::fs::write(&tmp, body.map_err(|e| err("save", e))?).map_err(|e| err("save", e))?;
            std::fs::rename(&tmp, d.join(name)).map_err(|e| err("save", e))?;
        }
        Ok(())
    }
}

pub fn load_state() -> (State, VecDeque<Event>) {
    let read = |n: &str| data_dir().ok().and_then(|d| std::fs::read(d.join(n)).ok());
    let st = match read("state.json") {
        Some(b) => serde_json::from_slice(&b).unwrap_or_else(|_| {
            // Keep a damaged file for inspection instead of writing over it.
            if let Ok(d) = data_dir() {
                let _ = std::fs::copy(d.join("state.json"), d.join("state.damaged.json"));
            }
            State::default()
        }),
        None => State::default(),
    };
    let ev = read("timeline.json").and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    (st, ev)
}

fn log(text: &str) {
    if let Ok(d) = data_dir() {
        let _ = std::fs::create_dir_all(&d);
        let p = d.join("service.log");
        if std::fs::metadata(&p).is_ok_and(|m| m.len() > 512 * 1024) {
            let _ = std::fs::remove_file(&p);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            use std::io::Write;
            let _ = writeln!(f, "{} {text}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
        }
    }
}

windows_service::define_windows_service!(ffi_main, service_main);

pub fn run() -> Result<(), String> {
    windows_service::service_dispatcher::start(SERVICE, ffi_main).map_err(|e| err("service", e))
}

fn service_main(_: Vec<std::ffi::OsString>) {
    std::panic::set_hook(Box::new(|i| log(&format!("panic: {i}"))));
    let (stop, stopped) = mpsc::channel::<()>();
    let stop = Mutex::new(stop);
    let status = service_control_handler::register(SERVICE, move |c| match c {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            let _ = stop.lock().map(|s| s.send(()));
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    });
    let Ok(status) = status else { return };
    let set = |s: ServiceState| {
        let accept = if s == ServiceState::Running { ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN } else { ServiceControlAccept::empty() };
        let _ = status.set_service_status(ServiceStatus { service_type: ServiceType::OWN_PROCESS, current_state: s, controls_accepted: accept, exit_code: ServiceExitCode::Win32(0), checkpoint: 0, wait_hint: Duration::from_secs(if s == ServiceState::StartPending { 20 } else { 0 }), process_id: None });
    };
    set(ServiceState::StartPending);
    log(&format!("start {VERSION}"));
    com();

    let changed = Arc::new(AtomicBool::new(true));
    firewall::watch(changed.clone());
    let (tx, rx) = mpsc::channel();
    if let Err(e) = wfp::listen(tx) {
        log(&e);
    }
    let (st, ev) = load_state();
    let core = Arc::new(Mutex::new(Core::new(Real { changed, drops: rx, net: None, net_at: 0 }, st, ev)));
    // A copy, so the icon never waits for the firewall.
    let status = Arc::new(Mutex::new(core.lock().unwrap_or_else(|e| e.into_inner()).status()));
    let shown = status.clone();
    std::thread::spawn(move || {
        if let Err(e) = pipe::publish(move || shown.lock().unwrap_or_else(|e| e.into_inner()).clone()) {
            log(&e);
        }
    });
    let (c, fresh) = (core.clone(), status.clone());
    std::thread::spawn(move || {
        let r = pipe::serve(move |req| {
            let mut c = c.lock().unwrap_or_else(|e| e.into_inner());
            let resp = c.handle(req);
            *fresh.lock().unwrap_or_else(|e| e.into_inner()) = c.status();
            if let Resp::Err(e) = &resp {
                log(&format!("refused: {e}"));
            }
            resp
        });
        if let Err(e) = r {
            log(&e);
        }
    });
    set(ServiceState::Running);
    {
        let mut c = core.lock().unwrap_or_else(|e| e.into_inner());
        let on = c.st.tray;
        c.p.tray(on);
    }
    let mut last = None;
    loop {
        {
            let mut c = core.lock().unwrap_or_else(|e| e.into_inner());
            c.tick();
            *status.lock().unwrap_or_else(|e| e.into_inner()) = c.status();
            let p = c.snapshot().problem;
            if p != last {
                log(p.as_deref().unwrap_or("recovered"));
                last = p;
            }
        }
        if !matches!(stopped.recv_timeout(Duration::from_secs(2)), Err(mpsc::RecvTimeoutError::Timeout)) {
            break;
        }
    }
    core.lock().unwrap_or_else(|e| e.into_inner()).save();
    log("stop");
    set(ServiceState::Stopped);
    std::process::exit(0);
}
