//! Checks the rules a user types before they reach the firewall.
use crate::model::*;
use crate::paths;
use std::net::IpAddr;

/// "80, 443, 5000-5010" in the form Windows wants, or None when it is wrong.
pub fn ports(s: &str) -> Option<String> {
    let mut out = vec![];
    for p in s.split([',', ';', ' ']).map(str::trim).filter(|p| !p.is_empty()) {
        let n = |t: &str| t.parse::<u16>().ok().filter(|n| *n > 0);
        out.push(match p.split_once('-') {
            Some((a, b)) => {
                let (a, b) = (n(a)?, n(b)?);
                if a > b {
                    return None;
                }
                format!("{a}-{b}")
            }
            None => n(p)?.to_string(),
        });
    }
    (out.len() <= 50).then(|| out.join(","))
}

fn address(s: &str) -> Option<String> {
    if s.eq_ignore_ascii_case("localsubnet") {
        return Some("LocalSubnet".into());
    }
    if let Some((a, n)) = s.split_once('/') {
        let (a, n) = (a.parse::<IpAddr>().ok()?, n.parse::<u8>().ok()?);
        return (n > 0 && n <= if a.is_ipv4() { 32 } else { 128 }).then(|| format!("{a}/{n}"));
    }
    if let Some((a, b)) = s.split_once('-') {
        let (a, b) = (a.parse::<IpAddr>().ok()?, b.parse::<IpAddr>().ok()?);
        return (a.is_ipv4() == b.is_ipv4() && a <= b).then(|| format!("{a}-{b}"));
    }
    s.parse::<IpAddr>().ok().map(|a| a.to_string())
}

pub fn addresses(s: &str) -> Option<String> {
    let v: Option<Vec<String>> = s.split([',', ';', ' ']).map(str::trim).filter(|p| !p.is_empty()).map(address).collect();
    v.filter(|v| v.len() <= 100).map(|v| v.join(","))
}

/// The rule as it will be stored, or the reason it cannot be used.
pub fn clean(mut c: Custom) -> Result<Custom, String> {
    c.name = c.name.chars().filter(|x| !x.is_control() && *x != '|').take(60).collect::<String>().trim().into();
    c.ports = ports(&c.ports).ok_or("bad ports")?;
    c.ips = addresses(&c.ips).ok_or("bad address")?;
    if c.proto == Proto::Any && !c.ports.is_empty() {
        c.proto = Proto::Both;
    }
    if !c.app.is_empty() {
        let p = &c.app;
        if p.get(1..3) != Some(":\\") || !p.to_lowercase().ends_with(".exe") || p.contains(['|', '"', '*', '?']) {
            return Err("not a program file".into());
        }
        if !c.allow && paths::is_critical(p) && c.ports.is_empty() && c.ips.is_empty() {
            return Err("critical".into());
        }
    }
    if c.app.is_empty() && c.ports.is_empty() && c.ips.is_empty() {
        // One careless click must not open or close everything.
        return Err("rule too wide".into());
    }
    if c.name.is_empty() {
        c.name = if !c.app.is_empty() { paths::stem(&c.app).into() } else if !c.ports.is_empty() { format!("Port {}", c.ports) } else { c.ips.chars().take(40).collect() };
    }
    Ok(c)
}

/// True when the rule would stop Windows from finding websites or the network.
pub fn breaks_network(c: &Custom) -> bool {
    let hit = |want: u16| {
        ports(&c.ports).is_some_and(|p| {
            p.split(',').any(|p| match p.split_once('-') {
                Some((a, b)) => a.parse::<u16>().is_ok_and(|a| a <= want) && b.parse::<u16>().is_ok_and(|b| b >= want),
                None => p.parse() == Ok(want),
            })
        })
    };
    !c.allow && !c.inbound && c.app.is_empty() && c.ips.trim().is_empty() && (hit(53) || hit(67) || hit(443))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c() -> Custom {
        Custom { id: 0, name: " A|b ".into(), app: String::new(), inbound: true, allow: false, proto: Proto::Any, ports: "445".into(), ips: String::new(), on: true }
    }
    #[test]
    fn port_lists() {
        assert_eq!(ports("80, 443;5000-5010").as_deref(), Some("80,443,5000-5010"));
        assert_eq!(ports("").as_deref(), Some(""));
        for p in ["0", "65536", "80-", "10-5", "http", "80|443", "-1"] {
            assert_eq!(ports(p), None, "{p}");
        }
    }
    #[test]
    fn address_lists() {
        assert_eq!(addresses("1.2.3.4, 10.0.0.0/8 ,2001:db8::/32,1.1.1.1-1.1.1.9,localsubnet").as_deref(), Some("1.2.3.4,10.0.0.0/8,2001:db8::/32,1.1.1.1-1.1.1.9,LocalSubnet"));
        for a in ["1.2.3", "1.2.3.4/33", "0.0.0.0/0", "example.com", "1.1.1.9-1.1.1.1", "*"] {
            assert_eq!(addresses(a), None, "{a}");
        }
    }
    #[test]
    fn rules_are_checked() {
        let r = clean(c()).unwrap();
        assert!(r.name == "Ab" && r.proto == Proto::Both);
        assert_eq!(clean(Custom { name: String::new(), ..c() }).unwrap().name, "Port 445");
        assert!(clean(Custom { ports: String::new(), ..c() }).is_err());
        assert!(clean(Custom { app: r"C:\Windows\System32\svchost.exe".into(), ports: String::new(), ..c() }).is_err());
        assert!(breaks_network(&Custom { inbound: false, ports: "50-60".into(), ..c() }) && !breaks_network(&c()));
    }
}
