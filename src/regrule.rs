//! Parser for the rule strings Windows Firewall keeps in the registry, such as
//! `v2.32|Action=Allow|Active=TRUE|Dir=In|App=C:\x.exe|Name=X|`.
use crate::paths;

pub const GROUP: &str = "NetHelmet";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RegRule {
    pub id: String,
    pub name: String,
    pub app: String,
    pub allow: bool,
    pub active: bool,
    pub inbound: bool,
    pub ports: String,
    /// Rule that applies to one Store app only. Windows adds these by itself.
    pub packaged: bool,
    /// Limited to some ports or addresses.
    pub partial: bool,
    pub group: String,
    pub print: u64,
}

impl RegRule {
    pub fn ours(&self) -> bool {
        self.group == GROUP && self.name.starts_with(GROUP)
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse(id: &str, s: &str) -> Option<RegRule> {
    let mut it = s.split('|');
    if !it.next()?.starts_with('v') {
        return None;
    }
    let mut r = RegRule { id: id.into(), print: paths::hash(s), ..Default::default() };
    let mut ports: Vec<&str> = vec![];
    let mut seen_action = false;
    for part in it {
        let Some((k, v)) = part.split_once('=') else { continue };
        match k {
            "Action" => {
                seen_action = true;
                r.allow = v.eq_ignore_ascii_case("allow");
            }
            "Active" => r.active = v.eq_ignore_ascii_case("true"),
            "Dir" => r.inbound = v.eq_ignore_ascii_case("in"),
            "App" => r.app = v.into(),
            "Name" => r.name = v.into(),
            "EmbedCtxt" => r.group = v.into(),
            "LPort" | "LPort2_10" | "LPort2_20" => ports.push(v),
            "RPort" | "RPort2_10" | "RPort2_20" if ports.is_empty() => ports.push(v),
            "AppPkgId" | "PFN" => r.packaged = true,
            "RA4" | "RA6" | "RA42" | "RA62" | "LA4" | "LA6" => r.partial = true,
            _ => {}
        }
    }
    r.ports = ports.join(", ");
    r.partial |= !r.ports.is_empty();
    seen_action.then_some(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_a_real_rule() {
        let r = parse(
            "TCP Query User{1}C:\\x.exe",
            r"v2.32|Action=Allow|Active=TRUE|Dir=In|Protocol=6|Profile=Private|LPort=80|LPort=443|App=C:\Program Files\X\x.exe|Name=X=Y|Desc=x|EmbedCtxt=Grp|",
        )
        .unwrap();
        assert!(r.allow && r.active && r.inbound && !r.packaged && !r.ours());
        assert_eq!((r.name.as_str(), r.ports.as_str(), r.app.as_str()), ("X=Y", "80, 443", r"C:\Program Files\X\x.exe"));
        assert!(parse("x", "garbage").is_none() && parse("x", "v2.0|Dir=In|").is_none());
    }
    #[test]
    fn group_alone_does_not_hide_a_rule() {
        // Another program can set the group text; both marks are needed and core checks the name too.
        let r = parse("a", "v2.32|Action=Allow|Active=TRUE|Dir=In|Name=Evil|EmbedCtxt=NetHelmet|").unwrap();
        assert!(!r.ours());
    }
}
