//! Installs, updates and removes NetHelmet. The program is its own installer.
use super::{registry, service::*, *};
use crate::model::VERSION;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_ALL};
use windows::Win32::UI::Shell::*;
use windows_service::service::*;
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\NetHelmet";

pub fn install_dir() -> Result<PathBuf, String> {
    Ok(known_folder(&FOLDERID_ProgramFiles)?.join("NetHelmet"))
}

pub fn installed_exe() -> Result<PathBuf, String> {
    Ok(install_dir()?.join("NetHelmet.exe"))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    NotInstalled,
    /// Another version is installed.
    Other(String),
    Stopped,
    Running,
}

pub fn running_installed() -> bool {
    let (Ok(a), Ok(b)) = (std::env::current_exe(), installed_exe()) else { return false };
    a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
}

pub fn status() -> Status {
    let Ok(m) = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT) else { return Status::NotInstalled };
    let Ok(s) = m.open_service(SERVICE, ServiceAccess::QUERY_STATUS) else { return Status::NotInstalled };
    let v = registry::Key::open(UNINSTALL, windows::Win32::System::Registry::KEY_READ).and_then(|k| k.string("DisplayVersion")).unwrap_or_default();
    if v != VERSION && !running_installed() {
        return Status::Other(v);
    }
    match s.query_status() {
        Ok(q) if q.current_state == ServiceState::Running => Status::Running,
        _ => Status::Stopped,
    }
}

fn wait(s: &windows_service::service::Service, want: ServiceState) -> Result<(), String> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(25) {
        if s.query_status().is_ok_and(|q| q.current_state == want) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err("the service did not answer in time".into())
}

pub fn start() -> Result<(), String> {
    let m = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT).map_err(|e| err("services", e))?;
    let s = m.open_service(SERVICE, ServiceAccess::QUERY_STATUS | ServiceAccess::START).map_err(|e| err("service", e))?;
    if s.query_status().is_ok_and(|q| q.current_state == ServiceState::Running) {
        return Ok(());
    }
    s.start::<&str>(&[]).map_err(|e| err("cannot start the service", e))?;
    wait(&s, ServiceState::Running)
}

fn stop(m: &ServiceManager) -> Result<(), String> {
    let Ok(s) = m.open_service(SERVICE, ServiceAccess::QUERY_STATUS | ServiceAccess::STOP) else { return Ok(()) };
    if s.query_status().is_ok_and(|q| q.current_state != ServiceState::Stopped) {
        let _ = s.stop();
        wait(&s, ServiceState::Stopped)?;
    }
    Ok(())
}

fn shortcut(at: &Path, exe: &Path, icon: &Path) -> windows::core::Result<()> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_ALL)?;
        l.SetPath(&wide(&exe.to_string_lossy()))?;
        l.SetWorkingDirectory(&wide(&exe.parent().unwrap_or(exe).to_string_lossy()))?;
        l.SetIconLocation(&wide(&icon.to_string_lossy()), 0)?;
        l.SetDescription(&wide("A clear interface for Windows Firewall"))?;
        l.cast::<IPersistFile>()?.Save(&wide(&at.to_string_lossy()), true)
    }
}

/// Asks Explorer to read the icon of this file again.
pub fn refresh_icon(p: &Path) {
    let w = wide(&p.to_string_lossy());
    unsafe {
        let mut i = SHFILEINFOW::default();
        if SHGetFileInfoW(&w, Default::default(), Some(&mut i), std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX) != 0 {
            SHUpdateImageW(&w, 0, 0, i.iIcon);
        }
        SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW | SHCNF_FLUSHNOWAIT, Some(w.as_ptr().cast()), None);
    }
}

fn links() -> Vec<PathBuf> {
    [FOLDERID_CommonPrograms, FOLDERID_PublicDesktop].iter().filter_map(|f| known_folder(f).ok()).map(|d| d.join("NetHelmet.lnk")).collect()
}

/// Starts the icon with Windows, for every user.
pub fn tray_at_sign_in(on: bool) {
    if !on {
        registry::delete_value(RUN, "NetHelmet");
    } else if let (Some(k), Ok(exe)) = (registry::Key::create(RUN), installed_exe()) {
        k.set_string("NetHelmet", &format!("\"{}\" --tray", exe.display()));
    }
}

pub fn install(desktop: bool) -> Result<(), String> {
    com();
    let dir = install_dir()?;
    let exe = dir.join("NetHelmet.exe");
    let me = std::env::current_exe().map_err(|e| err("program", e))?;
    let m = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE).map_err(|e| err("administrator rights are needed", e))?;
    stop(&m)?;
    tray::close();
    std::fs::create_dir_all(dir.join("data")).map_err(|e| err("folder", e))?;
    if !running_installed() {
        // A program in use can be renamed but not replaced.
        let old = dir.join("NetHelmet.old.exe");
        let _ = std::fs::remove_file(&old);
        if exe.exists() {
            std::fs::rename(&exe, &old).map_err(|e| err("cannot replace the program", e))?;
        }
        std::fs::copy(&me, &exe).map_err(|e| err("cannot copy the program", e))?;
        let _ = std::fs::remove_file(&old);
    }
    let info = ServiceInfo {
        name: SERVICE.into(),
        display_name: "NetHelmet Firewall Service".into(),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: exe.clone(),
        launch_arguments: vec![OsString::from("--service")],
        dependencies: vec![ServiceDependency::Service("mpssvc".into()), ServiceDependency::Service("BFE".into())],
        account_name: None,
        account_password: None,
    };
    let rights = ServiceAccess::CHANGE_CONFIG | ServiceAccess::START | ServiceAccess::QUERY_STATUS;
    let s = match m.open_service(SERVICE, rights) {
        Ok(s) => {
            s.change_config(&info).map_err(|e| err("service", e))?;
            s
        }
        Err(_) => m.create_service(&info, rights).map_err(|e| err("cannot create the service", e))?,
    };
    let _ = s.set_description("Applies NetHelmet rules, schedules and temporary access, and watches for new firewall rules.");
    let again = ServiceAction { action_type: ServiceActionType::Restart, delay: Duration::from_secs(5) };
    let _ = s.update_failure_actions(ServiceFailureActions { reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(86400)), reboot_msg: None, command: None, actions: Some(vec![again.clone(), again.clone(), again]) });

    // Windows remembers icons by file path, so each version brings its icon under a new name.
    let icon = dir.join(format!("NetHelmet-{VERSION}.ico"));
    for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        if f.path() != icon && f.path().extension().is_some_and(|e| e == "ico") {
            let _ = std::fs::remove_file(f.path());
        }
    }
    std::fs::write(&icon, include_bytes!("../../assets/nethelmet.ico")).map_err(|e| err("cannot copy the icon", e))?;
    let l = links();
    for (i, p) in l.iter().enumerate() {
        if i == 0 || desktop {
            shortcut(p, &exe, &icon).map_err(|e| err("shortcut", e))?;
        }
    }
    if let Some(k) = registry::Key::create(UNINSTALL) {
        let e = exe.to_string_lossy();
        k.set_string("DisplayName", "NetHelmet");
        k.set_string("DisplayVersion", VERSION);
        k.set_string("Publisher", "Raul");
        k.set_string("DisplayIcon", &icon.to_string_lossy());
        k.set_string("InstallLocation", &dir.to_string_lossy());
        k.set_string("UninstallString", &format!("\"{e}\" --uninstall"));
        k.set_string("QuietUninstallString", &format!("\"{e}\" --uninstall --quiet"));
        k.set_dword("NoModify", 1);
        k.set_dword("NoRepair", 1);
        k.set_dword("EstimatedSize", (std::fs::metadata(&exe).map(|m| m.len()).unwrap_or(0) / 1024) as u32);
    }
    refresh_icon(&exe);
    refresh_icon(&me);
    for p in &l {
        refresh_icon(p);
    }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new(system_tool("ie4uinit.exe")).arg("-show").creation_flags(0x0800_0000).spawn();
    start()
}

/// Gives the firewall back exactly as it was, then removes the program.
pub fn uninstall() -> Result<(), String> {
    com();
    let m = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT).map_err(|e| err("administrator rights are needed", e))?;
    stop(&m)?;
    firewall::clean(load_state().0.orig)?;
    if let Ok(s) = m.open_service(SERVICE, ServiceAccess::DELETE) {
        let _ = s.delete();
    }
    for l in links() {
        let _ = std::fs::remove_file(l);
    }
    tray_at_sign_in(false);
    tray::close();
    registry::delete_tree(UNINSTALL);
    let dir = install_dir()?;
    let _ = std::fs::remove_dir_all(dir.join("data"));
    if running_installed() {
        // The running file cannot delete itself; a hidden command does it a moment later.
        use std::os::windows::process::CommandExt;
        let ping = system_tool("ping.exe");
        let _ = std::process::Command::new(system_tool("cmd.exe"))
            .raw_arg(format!("/d /c \"\"{}\" -n 4 127.0.0.1 >nul & rmdir /s /q \"{}\"\"", ping.display(), dir.display()))
            .current_dir(system_tool(""))
            .creation_flags(0x0800_0000)
            .spawn();
    } else {
        let _ = std::fs::remove_dir_all(&dir);
    }
    Ok(())
}

pub fn launch_installed() -> Result<(), String> {
    std::process::Command::new(installed_exe()?).arg("--new").spawn().map(|_| ()).map_err(|e| err("cannot open NetHelmet", e))
}
