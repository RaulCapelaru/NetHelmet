//! Country lookup for IP addresses from the built-in database. Nothing is sent online.
use crate::countries::COUNTRIES;
use std::net::IpAddr;
use std::sync::OnceLock;

struct Db {
    codes: Vec<[u8; 2]>,
    v4: (Vec<u64>, Vec<u8>),
    v6: (Vec<u64>, Vec<u8>),
}

static DB: OnceLock<Db> = OnceLock::new();

fn load() -> Db {
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(include_bytes!("../assets/geo.bin")).expect("built-in database");
    let u32at = |i: usize| u32::from_le_bytes(raw[i..i + 4].try_into().unwrap()) as usize;
    let n = u32at(0);
    let codes = raw[4..4 + n * 2].chunks(2).map(|c| [c[0], c[1]]).collect();
    let mut i = 4 + n * 2;
    let mut table = || {
        let (count, bytes) = (u32at(i), u32at(i + 4));
        i += 8;
        let end = i + bytes;
        let mut starts = Vec::with_capacity(count);
        let (mut at, mut shift, mut cur) = (0u64, 0, 0u64);
        for &b in &raw[i..end] {
            cur |= ((b & 127) as u64) << shift;
            shift += 7;
            if b < 128 {
                at += cur;
                starts.push(at);
                cur = 0;
                shift = 0;
            }
        }
        let idx = raw[end..end + count].to_vec();
        i = end + count;
        (starts, idx)
    };
    let v4 = table();
    let v6 = table();
    Db { codes, v4, v6 }
}

/// Two-letter country code, `LAN` for the local network, or an empty text when unknown.
pub fn lookup(ip: IpAddr) -> String {
    let ip = match ip {
        IpAddr::V6(v) => v.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        v => v,
    };
    if is_local(ip) {
        return "LAN".into();
    }
    let db = DB.get_or_init(load);
    let (t, x) = match ip {
        IpAddr::V4(a) => (&db.v4, u32::from(a) as u64),
        IpAddr::V6(a) => (&db.v6, (u128::from(a) >> 64) as u64),
    };
    let i = t.0.partition_point(|s| *s <= x);
    if i == 0 {
        return String::new();
    }
    let c = db.codes[t.1[i - 1] as usize];
    if &c == b"--" || &c == b"ZZ" {
        String::new()
    } else {
        String::from_utf8_lossy(&c).into_owned()
    }
}

pub fn is_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let o = a.octets();
            a.is_private() || a.is_loopback() || a.is_link_local() || a.is_unspecified() || (o[0] == 100 && (64..128).contains(&o[1]))
        }
        IpAddr::V6(a) => a.is_loopback() || a.is_unspecified() || (a.segments()[0] & 0xfe00) == 0xfc00 || (a.segments()[0] & 0xffc0) == 0xfe80,
    }
}

pub fn is_noise(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => a.is_multicast() || a.is_broadcast() || a.octets()[3] == 255 || a.is_loopback() || a.is_unspecified(),
        IpAddr::V6(a) => a.is_multicast() || a.is_loopback() || a.is_unspecified(),
    }
}

pub fn country(cc: &str, ro: bool) -> Option<&'static str> {
    COUNTRIES.binary_search_by(|c| c.0.cmp(cc)).ok().map(|i| if ro { COUNTRIES[i].2 } else { COUNTRIES[i].1 })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_addresses() {
        for (ip, cc) in [("8.8.8.8", "US"), ("193.231.252.1", "RO"), ("2a00:1450:4001:80e::200e", "IE"), ("192.168.1.4", "LAN"), ("::1", "LAN"), ("fe80::1", "LAN"), ("::ffff:10.0.0.1", "LAN"), ("0.1.2.3", "")] {
            let got = lookup(ip.parse().unwrap());
            if ip.starts_with("2a00:1450") {
                assert!(got.len() == 2, "{got}");
            } else {
                assert_eq!(got, cc, "{ip}");
            }
        }
        assert_eq!(country("RO", true), Some("România"));
        assert_eq!(country("LAN", true), None);
    }
}
