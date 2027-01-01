//! Turns a connection into a sentence anyone can understand. The text is based
//! on the program, the port and the country; the content is never inspected.
use crate::{geo, model::*, paths};
use chrono::TimeZone;

/// Picks the text for the current language.
#[derive(Clone, Copy, PartialEq)]
pub struct Lang(pub bool);
impl Lang {
    pub fn t<'a>(&self, en: &'a str, ro: &'a str) -> &'a str {
        if self.0 { ro } else { en }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    Web,
    Game,
    Store,
    Chat,
    Media,
    Cloud,
    Remote,
    Torrent,
    Mail,
    Stream,
    Dns,
    Windows,
    Files,
    Secure,
    Other,
}

fn what(exe: &str, port: u16) -> What {
    let s = paths::stem(exe).to_lowercase();
    let is = |l: &[&str]| l.iter().any(|x| s.contains(x));
    if paths::is_windows(exe) {
        return if port == 53 { What::Dns } else { What::Windows };
    }
    if is(&["chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "browser"]) {
        return What::Web;
    }
    if is(&["steam", "epicgames", "battle.net", "riotclient", "galaxyclient", "eadesktop", "ubisoft", "upc"]) {
        return if (27000..27100).contains(&port) { What::Game } else { What::Store };
    }
    if is(&["discord", "teams", "slack", "whatsapp", "telegram", "signal", "zoom", "skype", "viber", "messenger"]) {
        return What::Chat;
    }
    if is(&["spotify", "vlc", "netflix", "tidal", "deezer", "itunes", "applemusic"]) {
        return What::Media;
    }
    if is(&["onedrive", "dropbox", "googledrive", "megasync", "icloud", "nextcloud", "filecoauth"]) {
        return What::Cloud;
    }
    if is(&["anydesk", "teamviewer", "rustdesk", "ultraviewer", "vnc", "remoting_host", "mstsc", "supremo", "ammyy", "parsec"]) || matches!(port, 3389 | 5900) {
        return What::Remote;
    }
    if is(&["torrent", "transmission", "deluge"]) || (6881..=6999).contains(&port) {
        return What::Torrent;
    }
    if is(&["obs64", "obs32", "streamlabs"]) || port == 1935 {
        return What::Stream;
    }
    match port {
        25 | 110 | 143 | 465 | 587 | 993 | 995 => What::Mail,
        53 | 853 => What::Dns,
        20..=22 | 445 | 989 | 990 => What::Files,
        80 | 443 | 8080 | 8443 => What::Secure,
        _ => What::Other,
    }
}

/// What a program is doing, in a few words.
pub fn short(exe: &str, port: u16, l: Lang) -> &'static str {
    match what(exe, port) {
        What::Web => l.t("Loading a website", "Încarcă un site"),
        What::Game => l.t("Talking to a game server", "Comunică cu un server de jocuri"),
        What::Store => l.t("Syncing with the game store", "Se sincronizează cu magazinul"),
        What::Chat => l.t("Exchanging messages", "Schimbă mesaje"),
        What::Media => l.t("Streaming music or video", "Redă muzică sau video"),
        What::Cloud => l.t("Syncing files", "Sincronizează fișiere"),
        What::Remote => l.t("Connected for remote control", "Conectat pentru control la distanță"),
        What::Torrent => l.t("Sharing files", "Partajează fișiere"),
        What::Mail => l.t("Checking email", "Verifică e-mailul"),
        What::Stream => l.t("Streaming live", "Transmite live"),
        What::Dns => l.t("Looking up an address", "Caută o adresă"),
        What::Windows => l.t("Windows is online", "Windows este online"),
        What::Files => l.t("Transferring files", "Transferă fișiere"),
        What::Secure => l.t("Using a web service", "Folosește un serviciu web"),
        What::Other => l.t("Talking to a server", "Comunică cu un server"),
    }
}

/// "in Germany" and its Romanian form.
pub fn place(cc: &str, l: Lang) -> Option<String> {
    geo::country(cc, l.0).map(|c| if l.0 { format!("din {c}") } else { format!("in {c}") })
}

pub fn connection(exe: &str, port: u16, cc: &str, inbound: bool, l: Lang) -> String {
    let w = what(exe, port);
    if cc == "LAN" {
        return l.t("Talking to a device on your own network", "Comunică cu un dispozitiv din rețeaua ta").into();
    }
    let s = match (w, inbound) {
        (What::Torrent, _) => l.t("Sharing files with a computer", "Partajează fișiere cu un calculator"),
        (What::Remote, _) => l.t("Connected for remote control to a server", "Conectat pentru control la distanță la un server"),
        (_, true) => l.t("A computer connected to this app from outside. It is", "Un calculator din exterior s-a conectat la aplicație. Este"),
        (What::Web, _) => l.t("Loading a website from a server", "Încarcă un site de pe un server"),
        (What::Game, _) => l.t("Talking to a game server", "Comunică cu un server de jocuri"),
        (What::Store, _) => l.t("Downloading or syncing with a game store server", "Descarcă sau sincronizează cu un server al magazinului de jocuri"),
        (What::Chat, _) => l.t("Exchanging messages or calls through a server", "Schimbă mesaje sau apeluri printr-un server"),
        (What::Media, _) => l.t("Streaming music or video from a server", "Redă muzică sau video de pe un server"),
        (What::Cloud, _) => l.t("Syncing files with a server", "Sincronizează fișiere cu un server"),
        (What::Mail, _) => l.t("Checking or sending email through a server", "Verifică sau trimite e-mail printr-un server"),
        (What::Stream, _) => l.t("Sending a live stream to a server", "Trimite o transmisie live către un server"),
        (What::Dns, _) => l.t("Looking up an internet address on a server", "Caută o adresă de internet pe un server"),
        (What::Windows, _) => l.t("Windows is talking to a server", "Windows comunică cu un server"),
        (What::Files, _) => l.t("Transferring files with a server", "Transferă fișiere cu un server"),
        (What::Secure, _) => l.t("Using a web service on a server", "Folosește un serviciu web de pe un server"),
        (What::Other, _) => l.t("Talking to a server", "Comunică cu un server"),
    };
    match place(cc, l) {
        Some(p) => format!("{s} {p}"),
        None => format!("{s} {}", l.t("in an unknown place", "dintr-un loc necunoscut")),
    }
}

pub fn profile(p: Profile, l: Lang) -> &'static str {
    match p {
        Profile::Home => l.t("Home", "Acasă"),
        Profile::Public => "Public",
        Profile::Gaming => "Gaming",
        Profile::Streaming => "Streaming",
        Profile::Lockdown => l.t("Lockdown", "Blocare totală"),
    }
}

pub fn clock(at: i64) -> String {
    chrono::Local.timestamp_opt(at, 0).single().map(|t| t.format("%H:%M").to_string()).unwrap_or_default()
}

pub fn day(at: i64, now: i64, l: Lang) -> String {
    let f = |t: i64| chrono::Local.timestamp_opt(t, 0).single().map(|d| d.date_naive());
    let (Some(a), Some(n)) = (f(at), f(now)) else { return String::new() };
    match (n - a).num_days() {
        0 => l.t("Today", "Astăzi").into(),
        1 => l.t("Yesterday", "Ieri").into(),
        _ => a.format("%d.%m.%Y").to_string(),
    }
}

pub fn event(e: &Event, l: Lang) -> String {
    let more = |s: String| if e.times > 1 { format!("{s} ({} {})", e.times, l.t("times", "ori")) } else { s };
    let from = |cc: &str| match (cc, place(cc, l)) {
        ("LAN", _) => l.t("on your own network", "din rețeaua ta").to_string(),
        (_, Some(p)) => p,
        _ => l.t("in an unknown place", "dintr-un loc necunoscut").to_string(),
    };
    match &e.kind {
        EventKind::Connect { port, cc, .. } => connection(&e.exe, *port, cc, false, l),
        EventKind::BlockedOut { cc, .. } => more(format!("{} {}", l.t("Tried to reach a server", "A încercat să ajungă la un server"), from(cc))),
        EventKind::BlockedIn { cc, .. } => more(format!("{} {}", l.t("Refused an incoming connection from a computer", "A refuzat o conexiune de la un calculator"), from(cc))),
        EventKind::RuleAdded { rule } => format!("{} {rule}", l.t("New firewall rule:", "Regulă nouă în firewall:")),
        EventKind::Profile { to, net: Some(n) } => format!("{} {} {} {n}", l.t("Switched to", "A trecut pe"), profile(*to, l), l.t("because you joined", "pentru că te-ai conectat la")),
        EventKind::Profile { to, net: None } => format!("{} {}", l.t("You switched to", "Ai trecut pe"), profile(*to, l)),
        EventKind::TempStart { until } => format!("{} {}", l.t("Temporary access until", "Acces temporar până la"), clock(*until)),
        EventKind::TempEnd => l.t("Temporary access ended", "Accesul temporar s-a încheiat").into(),
        EventKind::SchedStart => l.t("Schedule started, internet access is off", "A început programul orar, accesul la net este oprit").into(),
        EventKind::SchedEnd => l.t("Schedule ended", "Programul orar s-a încheiat").into(),
        EventKind::Allowed => l.t("You allowed internet access", "Ai permis accesul la net").into(),
        EventKind::Blocked => l.t("You blocked internet access", "Ai blocat accesul la net").into(),
    }
}

/// Explains an error from the service in plain words.
pub fn error(e: &str, l: Lang) -> String {
    let s = match e {
        "critical" => l.t("Windows needs this program to work, so NetHelmet will not block it.", "Windows are nevoie de acest program, așa că NetHelmet nu îl blochează."),
        "not a program file" => l.t("Choose a program file (.exe) on this PC.", "Alege un fișier de program (.exe) de pe acest PC."),
        "not a NetHelmet backup" => l.t("This file is not a NetHelmet backup.", "Acest fișier nu este o copie NetHelmet."),
        "network in use" => l.t("You are connected to this network now.", "Ești conectat acum la această rețea."),
        "bad ports" => l.t("Use port numbers from 1 to 65535.", "Folosește porturi de la 1 la 65535."),
        "bad address" => l.t("Use IP addresses, not website names.", "Folosește adrese IP, nu nume de site-uri."),
        "rule too wide" => l.t("Choose a program, a port or an address.", "Alege un program, un port sau o adresă."),
        "too many rules" => l.t("You can have at most 200 rules.", "Poți avea cel mult 200 de reguli."),
        "offline" => l.t("The NetHelmet service did not answer.", "Serviciul NetHelmet nu a răspuns."),
        _ => return format!("{} {e}", l.t("This did not work:", "Nu a funcționat:")),
    };
    s.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sentences() {
        let (en, ro) = (Lang(false), Lang(true));
        assert_eq!(connection(r"C:\x\steam.exe", 27017, "DE", false, en), "Talking to a game server in Germany");
        assert_eq!(connection(r"C:\x\steam.exe", 27017, "DE", false, ro), "Comunică cu un server de jocuri din Germania");
        assert!(connection(r"C:\x\a.exe", 443, "", false, en).contains("unknown"));
        assert!(connection(r"C:\x\a.exe", 443, "LAN", false, en).contains("own network"));
    }
}
