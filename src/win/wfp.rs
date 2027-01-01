//! Listens for connections Windows refused. Needs no driver and changes no setting.
use crate::core::Drop;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::{mpsc::Sender, OnceLock};
use windows::core::PCWSTR;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WindowsFilteringPlatform::*;
use windows::Win32::Storage::FileSystem::{GetLogicalDrives, QueryDosDeviceW};

static OUT: OnceLock<std::sync::Mutex<Sender<Drop>>> = OnceLock::new();

/// `\device\harddiskvolume3\x.exe` to `C:\x.exe`.
fn dos_path(dev: &str) -> Option<String> {
    let low = dev.to_lowercase();
    if !low.starts_with("\\device\\") {
        return Some(dev.into());
    }
    let drives = unsafe { GetLogicalDrives() };
    for i in (0..26).filter(|i| drives & (1 << i) != 0) {
        let letter = (b'A' + i as u8) as char;
        let mut b = [0u16; 512];
        let n = unsafe { QueryDosDeviceW(&super::wide(&format!("{letter}:")), Some(&mut b)) };
        if n == 0 {
            continue;
        }
        let t = String::from_utf16_lossy(&b).split('\0').next().unwrap_or("").to_lowercase();
        if let Some(rest) = low.strip_prefix(&t).filter(|r| r.starts_with('\\') && !t.is_empty()) {
            return Some(format!("{letter}:{}", &dev[dev.len() - rest.len()..]));
        }
    }
    None
}

unsafe extern "system" fn on_event(_: *mut core::ffi::c_void, ev: *const FWPM_NET_EVENT1) {
    let Some(ev) = (unsafe { ev.as_ref() }) else { return };
    if ev.r#type != FWPM_NET_EVENT_TYPE_CLASSIFY_DROP {
        return;
    }
    let h = &ev.header;
    let need = FWPM_NET_EVENT_FLAG_REMOTE_ADDR_SET | FWPM_NET_EVENT_FLAG_APP_ID_SET | FWPM_NET_EVENT_FLAG_IP_VERSION_SET;
    if h.flags & need != need || h.appId.data.is_null() {
        return;
    }
    let Some(d) = (unsafe { ev.Anonymous.classifyDrop.as_ref() }) else { return };
    if d.isLoopback.as_bool() {
        return;
    }
    let ip: IpAddr = if h.ipVersion == FWP_IP_VERSION_V4 {
        Ipv4Addr::from(unsafe { h.Anonymous2.remoteAddrV4 }).into()
    } else {
        Ipv6Addr::from(unsafe { h.Anonymous2.remoteAddrV6.byteArray16 }).into()
    };
    let w: Vec<u16> = unsafe { std::slice::from_raw_parts(h.appId.data, h.appId.size as usize) }.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    let Some(path) = dos_path(&String::from_utf16_lossy(&w)) else { return };
    // Both spellings of the direction are in use across Windows versions.
    let inbound = matches!(d.msFwpDirection, 0 | 0x3900);
    if let Some(Ok(tx)) = OUT.get().map(|m| m.lock()) {
        let _ = tx.send(Drop { path, ip, port: h.remotePort, inbound });
    }
}

pub fn listen(tx: Sender<Drop>) -> Result<(), String> {
    let _ = OUT.set(std::sync::Mutex::new(tx));
    unsafe {
        let session = FWPM_SESSION0 { flags: FWPM_SESSION_FLAG_DYNAMIC, ..Default::default() };
        let mut engine = HANDLE::default();
        // 10 is RPC_C_AUTHN_WINNT.
        let r = FwpmEngineOpen0(PCWSTR::null(), 10, None, Some(&session), &mut engine);
        if r != 0 {
            return Err(format!("filter engine {r:#x}"));
        }
        let sub = FWPM_NET_EVENT_SUBSCRIPTION0::default();
        let mut h = HANDLE::default();
        let r = FwpmNetEventSubscribe0(engine, &sub, Some(on_event), None, &mut h);
        if r != 0 {
            return Err(format!("filter events {r:#x}"));
        }
    }
    // Both handles stay open for the life of the service.
    Ok(())
}
