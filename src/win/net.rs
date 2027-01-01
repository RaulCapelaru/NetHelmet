//! Active connections and the current network.
use crate::core::RawConn;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use windows::core::PWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Networking::NetworkListManager::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::Threading::*;

pub fn process_path(pid: u32) -> Option<String> {
    if pid <= 4 {
        return Some("System".into());
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut b = vec![0u16; 1024];
        let mut n = b.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(String::from_utf16_lossy(&b[..n as usize]))
    }
}

/// Table rows, copied into aligned memory.
fn table<T: Copy>(family: u32, class: TCP_TABLE_CLASS) -> Vec<T> {
    unsafe {
        let mut size = 0u32;
        GetExtendedTcpTable(None, &mut size, false, family, class, 0);
        for _ in 0..4 {
            let mut buf = vec![0u64; size as usize / 8 + 512];
            size = (buf.len() * 8) as u32;
            if GetExtendedTcpTable(Some(buf.as_mut_ptr() as *mut _), &mut size, false, family, class, 0) == 0 {
                let base = buf.as_ptr() as *const u8;
                let n = *(base as *const u32) as usize;
                let first = base.add(4) as *const T;
                let fit = (buf.len() * 8 - 4) / std::mem::size_of::<T>();
                return (0..n.min(fit)).map(|i| first.add(i).read_unaligned()).collect();
            }
        }
        vec![]
    }
}

pub fn connections() -> Vec<RawConn> {
    let port = |p: u32| u16::from_be(p as u16);
    let mut rows: Vec<(u32, u32, IpAddr, u16, u16)> = vec![];
    let mut listen: Vec<(u32, u16)> = vec![];
    for r in table::<MIB_TCPROW_OWNER_PID>(2, TCP_TABLE_OWNER_PID_ALL) {
        if r.dwState == 2 {
            listen.push((r.dwOwningPid, port(r.dwLocalPort)));
        } else {
            rows.push((r.dwOwningPid, r.dwState, Ipv4Addr::from(r.dwRemoteAddr.to_ne_bytes()).into(), port(r.dwRemotePort), port(r.dwLocalPort)));
        }
    }
    for r in table::<MIB_TCP6ROW_OWNER_PID>(23, TCP_TABLE_OWNER_PID_ALL) {
        if r.dwState == 2 {
            listen.push((r.dwOwningPid, port(r.dwLocalPort)));
        } else {
            rows.push((r.dwOwningPid, r.dwState, Ipv6Addr::from(r.ucRemoteAddr).into(), port(r.dwRemotePort), port(r.dwLocalPort)));
        }
    }
    let mut names: HashMap<u32, Option<String>> = HashMap::new();
    rows.into_iter()
        // 5 is an established connection.
        .filter(|r| r.1 == 5)
        .filter_map(|(pid, _, ip, port, local_port)| {
            let path = names.entry(pid).or_insert_with(|| process_path(pid)).clone()?;
            Some(RawConn { path, ip, port, local_port, inbound: listen.contains(&(pid, local_port)) })
        })
        .collect()
}

/// Id and name of the connected network. Windows tells two networks with the
/// same name apart, so a copycat Wi-Fi does not inherit a trusted profile.
pub fn current() -> Option<(String, String)> {
    super::com();
    unsafe {
        let m: INetworkListManager = CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL).ok()?;
        let e = m.GetNetworks(NLM_ENUM_NETWORK_CONNECTED).ok()?;
        let mut best: Option<(bool, String, String)> = None;
        loop {
            let mut one = [None];
            let mut got = 0u32;
            if e.Next(&mut one, Some(&mut got)).is_err() || got == 0 {
                break;
            }
            let Some(n) = one[0].take() else { break };
            let online = n.IsConnectedToInternet().is_ok_and(|b| b.as_bool());
            let (Ok(id), Ok(name)) = (n.GetNetworkId(), n.GetName()) else { continue };
            if best.as_ref().is_none_or(|b| online && !b.0) {
                best = Some((online, format!("{id:?}"), name.to_string()));
            }
        }
        best.map(|b| (b.1, b.2))
    }
}
