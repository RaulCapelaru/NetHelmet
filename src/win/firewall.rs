//! Windows Firewall through its official interface (INetFwPolicy2).
//! Rules are read from the registry, where Windows keeps their unique ids.
use super::{err, expand, registry::Key, system_tool};
use crate::core::{Desired, FwRule};
use crate::model::OrigPolicy;
use crate::regrule::{self, RegRule, GROUP};
use std::collections::BTreeSet;
use windows::core::BSTR;
use windows::Win32::Foundation::{VARIANT_BOOL, VARIANT_TRUE};
use windows::Win32::NetworkManagement::WindowsFirewall::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::Registry::KEY_READ;

pub const RULES: &str = r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules";
const PROFILES: [NET_FW_PROFILE_TYPE2; 3] = [NET_FW_PROFILE2_DOMAIN, NET_FW_PROFILE2_PRIVATE, NET_FW_PROFILE2_PUBLIC];

fn policy() -> Result<INetFwPolicy2, String> {
    super::com();
    unsafe { CoCreateInstance(&NetFwPolicy2, None, CLSCTX_ALL).map_err(|e| err("Windows Firewall is not available", e)) }
}

pub fn read_rules() -> Result<Vec<RegRule>, String> {
    let k = Key::open(RULES, KEY_READ).ok_or("cannot read firewall rules")?;
    Ok(k.strings()
        .iter()
        .filter_map(|(id, v)| regrule::parse(id, v))
        .map(|mut r| {
            r.app = expand(&r.app);
            r
        })
        .collect())
}

fn add(rules: &INetFwRules, w: &FwRule) -> windows::core::Result<()> {
    unsafe {
        let r: INetFwRule = CoCreateInstance(&NetFwRule, None, CLSCTX_ALL)?;
        r.SetName(&BSTR::from(w.name.as_str()))?;
        r.SetDescription(&BSTR::from("Created by NetHelmet. Change it in the NetHelmet app."))?;
        r.SetGrouping(&BSTR::from(GROUP))?;
        if !w.app.is_empty() {
            r.SetApplicationName(&BSTR::from(w.app.as_str()))?;
        }
        if !w.service.is_empty() {
            r.SetServiceName(&BSTR::from(w.service.as_str()))?;
        }
        if let Some(p) = w.proto {
            // The protocol must be set before the ports.
            r.SetProtocol(p as i32)?;
        }
        r.SetDirection(if w.inbound { NET_FW_RULE_DIR_IN } else { NET_FW_RULE_DIR_OUT })?;
        if !w.ports.is_empty() {
            let p = BSTR::from(w.ports.as_str());
            if w.inbound { r.SetLocalPorts(&p)? } else { r.SetRemotePorts(&p)? }
        }
        if !w.ips.is_empty() {
            r.SetRemoteAddresses(&BSTR::from(w.ips.as_str()))?;
        }
        r.SetAction(if w.allow { NET_FW_ACTION_ALLOW } else { NET_FW_ACTION_BLOCK })?;
        r.SetProfiles(NET_FW_PROFILE2_ALL.0)?;
        r.SetEnabled(VARIANT_TRUE)?;
        rules.Add(&r)
    }
}

fn read_defaults(p: &INetFwPolicy2) -> windows::core::Result<OrigPolicy> {
    let mut o = OrigPolicy::default();
    for (i, t) in PROFILES.into_iter().enumerate() {
        unsafe {
            o.out_block[i] = p.get_DefaultOutboundAction(t)? == NET_FW_ACTION_BLOCK;
            o.block_in[i] = p.get_BlockAllInboundTraffic(t)?.as_bool();
        }
    }
    Ok(o)
}

fn write_defaults(p: &INetFwPolicy2, o: &OrigPolicy) -> windows::core::Result<()> {
    if read_defaults(p)? == *o {
        return Ok(());
    }
    for (i, t) in PROFILES.into_iter().enumerate() {
        unsafe {
            p.put_DefaultOutboundAction(t, if o.out_block[i] { NET_FW_ACTION_BLOCK } else { NET_FW_ACTION_ALLOW })?;
            p.put_BlockAllInboundTraffic(t, VARIANT_BOOL::from(o.block_in[i]))?;
        }
    }
    Ok(())
}

pub fn apply(want: &Desired, orig: &mut Option<OrigPolicy>) -> Result<(), String> {
    let p = policy()?;
    let rules = unsafe { p.Rules() }.map_err(|e| err("rules", e))?;
    let have: BTreeSet<String> = read_rules()?.into_iter().filter(|r| r.ours() && r.active).map(|r| r.name).collect();

    // Blocks first, so no program slips through while rules are being replaced.
    let mut new: Vec<&FwRule> = want.rules.iter().filter(|w| !have.contains(&w.name)).collect();
    new.sort_by_key(|w| w.allow);
    for w in new {
        add(&rules, w).map_err(|e| err("cannot add a rule", e))?;
    }

    let touched = want.out_block || want.block_in;
    if touched && orig.is_none() {
        *orig = Some(read_defaults(&p).map_err(|e| err("settings", e))?);
    }
    if let Some(o) = *orig {
        let t = OrigPolicy { out_block: o.out_block.map(|b| b || want.out_block), block_in: o.block_in.map(|b| b || want.block_in) };
        write_defaults(&p, &t).map_err(|e| err("cannot change firewall settings", e))?;
        if !touched {
            *orig = None;
        }
    }

    let keep: BTreeSet<&str> = want.rules.iter().map(|w| w.name.as_str()).collect();
    for n in have.iter().filter(|n| !keep.contains(n.as_str())) {
        unsafe { rules.Remove(&BSTR::from(n.as_str())) }.map_err(|e| err("cannot remove a rule", e))?;
    }
    Ok(())
}

pub fn is_on() -> Result<bool, String> {
    let p = policy()?;
    unsafe {
        let now = p.CurrentProfileTypes().map_err(|e| err("profile", e))?;
        for t in PROFILES {
            if now & t.0 != 0 && !p.get_FirewallEnabled(t).map_err(|e| err("state", e))?.as_bool() {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

pub fn turn_on() -> Result<(), String> {
    let p = policy()?;
    for t in PROFILES {
        unsafe { p.put_FirewallEnabled(t, VARIANT_TRUE) }.map_err(|e| err("cannot turn on the firewall", e))?;
    }
    Ok(())
}

/// Rule names are not unique in Windows, ids are. Only PowerShell works by id.
fn by_id(id: &str, command: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    // The id is passed as data, never as part of the command text.
    let script = format!("$ErrorActionPreference='Stop'; $n=[System.Management.Automation.WildcardPattern]::Escape($env:NETHELMET_RULE); {command}");
    let out = std::process::Command::new(system_tool(r"WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .env("NETHELMET_RULE", id)
        .env_remove("PSModulePath")
        .creation_flags(0x0800_0000)
        .output()
        .map_err(|e| err("PowerShell", e))?;
    if out.status.success() {
        Ok(())
    } else {
        let t = String::from_utf8_lossy(&out.stderr);
        Err(t.lines().next().unwrap_or("the rule could not be changed").trim().to_string())
    }
}

pub fn remove_rule(id: &str) -> Result<(), String> {
    by_id(id, "Remove-NetFirewallRule -Name $n")
}

pub fn disable_rule(id: &str) -> Result<(), String> {
    by_id(id, "Set-NetFirewallRule -Name $n -Enabled False")
}

/// Removes every trace of NetHelmet from the firewall.
pub fn clean(orig: Option<OrigPolicy>) -> Result<(), String> {
    let mut o = orig;
    apply(&Desired::default(), &mut o)
}

/// Wakes up when any firewall rule is added, changed or removed.
pub fn watch(flag: std::sync::Arc<std::sync::atomic::AtomicBool>) {
    use windows::Win32::System::Registry::*;
    std::thread::spawn(move || loop {
        if let Some(k) = Key::open(RULES, KEY_NOTIFY) {
            while unsafe { RegNotifyChangeKeyValue(k.0, false, REG_NOTIFY_CHANGE_LAST_SET, None, false) }.is_ok() {
                flag.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        }
        std::thread::sleep(std::time::Duration::from_secs(30));
    });
}

pub fn remote_desktop() -> bool {
    Key::open(r"SYSTEM\CurrentControlSet\Control\Terminal Server", KEY_READ).and_then(|k| k.dword("fDenyTSConnections")) == Some(0)
}

/// These change the real firewall for a moment, so they run only when asked:
/// `cargo test -- --ignored --test-threads 1` in an administrator terminal.
#[cfg(test)]
mod tests {
    use super::*;

    fn rule(name: &str, allow: bool) -> FwRule {
        FwRule { name: format!("NetHelmet test {name}"), app: r"C:\Program Files\NetHelmet test\none.exe".into(), service: String::new(), allow, inbound: true, proto: Some(6), ports: "45001,45010-45020".into(), ips: "192.0.2.0/24,2001:db8::/32".into() }
    }

    #[test]
    #[ignore]
    fn rules_are_added_and_removed() {
        let before = read_rules().unwrap().len();
        let mut want = Desired::default();
        want.rules.insert(rule("a", false));
        want.rules.insert(rule("b", true));
        let mut orig = None;
        apply(&want, &mut orig).unwrap();
        let mine: Vec<_> = read_rules().unwrap().into_iter().filter(|r| r.ours()).collect();
        assert!(mine.iter().any(|r| r.name == "NetHelmet test a" && !r.allow && r.inbound && r.active));
        let id = mine.iter().find(|r| r.name == "NetHelmet test b").unwrap().id.clone();
        disable_rule(&id).unwrap();
        assert!(read_rules().unwrap().iter().any(|r| r.id == id && !r.active));
        remove_rule(&id).unwrap();
        assert!(!read_rules().unwrap().iter().any(|r| r.id == id));
        clean(orig).unwrap();
        assert_eq!(read_rules().unwrap().len(), before);
    }

    #[test]
    #[ignore]
    fn settings_come_back() {
        let p = policy().unwrap();
        let before = read_defaults(&p).unwrap();
        let mut orig = None;
        apply(&Desired { block_in: true, ..Default::default() }, &mut orig).unwrap();
        assert_eq!(read_defaults(&p).unwrap().block_in, [true; 3]);
        apply(&Desired::default(), &mut orig).unwrap();
        assert_eq!(read_defaults(&p).unwrap(), before);
        assert!(orig.is_none());
    }
}
