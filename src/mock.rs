//! A pretend computer, used by the tests and by `NetHelmet.exe --demo`.
//! Nothing here touches the real firewall.
use crate::{core::*, model::*, regrule::*};
use std::collections::VecDeque;

pub struct Mock {
    pub now: i64,
    pub clock: (u8, u16),
    pub live: bool,
    pub rules: Vec<RegRule>,
    pub applied: Desired,
    pub applies: u32,
    pub fail: bool,
    pub changed: bool,
    pub conns: Vec<RawConn>,
    pub drops: Vec<Drop>,
    pub net: Option<(String, String)>,
    pub fw_on: bool,
    pub rdp: bool,
    pub notices: Vec<String>,
    pub tray: bool,
}

pub fn rule(id: &str, name: &str, app: &str, allow: bool, inbound: bool) -> RegRule {
    RegRule { id: id.into(), name: name.into(), app: app.into(), allow, inbound, active: true, print: crate::paths::hash(&format!("{id}{name}{allow}")), ..Default::default() }
}

impl Mock {
    pub fn new() -> Self {
        Mock { now: 1_800_000_000, clock: (2, 12 * 60), live: false, rules: vec![rule("base", "Base", "", true, false)], applied: Desired::default(), applies: 0, fail: false, changed: true, conns: vec![], drops: vec![], net: None, fw_on: true, rdp: false, notices: vec![], tray: true }
    }
}

pub fn conn(path: &str, ip: &str, port: u16) -> RawConn {
    RawConn { path: path.into(), ip: ip.parse().unwrap(), port, local_port: 50000, inbound: false }
}

impl Platform for Mock {
    fn now(&self) -> i64 {
        if self.live { chrono::Utc::now().timestamp() } else { self.now }
    }
    fn local(&self) -> (u8, u16) {
        if self.live { crate::local_now() } else { self.clock }
    }
    fn apply(&mut self, want: &Desired, orig: &mut Option<OrigPolicy>) -> Result<(), String> {
        if self.fail {
            return Err("access denied".into());
        }
        let touched = want.out_block || want.block_in;
        if touched && orig.is_none() {
            *orig = Some(OrigPolicy::default());
        } else if !touched {
            *orig = None;
        }
        self.applies += 1;
        self.applied = want.clone();
        self.rules.retain(|r| !r.ours());
        for w in &want.rules {
            let mut r = rule(&w.name, &w.name, &w.app, w.allow, w.inbound);
            r.group = GROUP.into();
            self.rules.push(r);
        }
        Ok(())
    }
    fn rules(&mut self) -> Result<Vec<RegRule>, String> {
        Ok(self.rules.clone())
    }
    fn rules_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }
    fn conns(&mut self) -> Vec<RawConn> {
        self.conns.clone()
    }
    fn drops(&mut self) -> Vec<Drop> {
        std::mem::take(&mut self.drops)
    }
    fn network(&mut self) -> Option<(String, String)> {
        self.net.clone()
    }
    fn firewall_on(&mut self) -> bool {
        self.fw_on
    }
    fn turn_on(&mut self) -> Result<(), String> {
        self.fw_on = true;
        Ok(())
    }
    fn describe(&mut self, path: &str) -> (String, String) {
        let n = match crate::paths::stem(path) {
            "chrome" => "Google Chrome",
            "obs64" => "OBS Studio",
            "steam" => "Steam",
            "qbittorrent" => "qBittorrent",
            s => s,
        };
        (n.into(), String::new())
    }
    fn exists(&self, _: &str) -> bool {
        true
    }
    fn helpers(&mut self, path: &str) -> Vec<String> {
        crate::paths::app_folder(path).map(|d| vec![format!("{d}\\helper.exe")]).unwrap_or_default()
    }
    fn games(&mut self) -> Vec<String> {
        vec![r"D:\Steam\steamapps\common\Game\game.exe".into()]
    }
    fn remove_rule(&mut self, id: &str) -> Result<(), String> {
        self.rules.retain(|r| r.id != id);
        Ok(())
    }
    fn disable_rule(&mut self, id: &str) -> Result<(), String> {
        self.rules.iter_mut().filter(|r| r.id == id).for_each(|r| r.active = false);
        Ok(())
    }
    fn remote_desktop(&mut self) -> bool {
        self.rdp
    }
    fn notify(&mut self, _: &str, text: &str) {
        self.notices.push(text.into());
    }
    fn tray(&mut self, on: bool) {
        self.tray = on;
    }
    fn save(&mut self, _: &State, _: &VecDeque<Event>) -> Result<(), String> {
        Ok(())
    }
}

/// A computer full of example apps, for demonstrations.
pub fn demo() -> Core<Mock> {
    let mut m = Mock::new();
    m.live = true;
    let (pf, x86, up) = (r"C:\Program Files", r"C:\Program Files (x86)", r"C:\Users\User\AppData");
    let p = |a: &str, b: &str| format!("{a}\\{b}");
    let (chrome, steam, discord) = (p(pf, r"Google\Chrome\Application\chrome.exe"), p(x86, r"Steam\steam.exe"), p(up, r"Local\Discord\app-1.0.9163\Discord.exe"));
    let (any, spot, one, qbit) = (p(x86, r"AnyDesk\AnyDesk.exe"), p(up, r"Roaming\Spotify\Spotify.exe"), p(pf, r"Microsoft OneDrive\OneDrive.exe"), p(pf, r"qBittorrent\qbittorrent.exe"));
    let obs = p(pf, r"obs-studio\bin\64bit\obs64.exe");
    m.rules.push(rule("r1", "Steam", &steam, true, true));
    m.rules.push(rule("r2", "qBittorrent", &qbit, true, true));
    m.net = Some(("home".into(), "Casa_5G".into()));
    m.conns = vec![conn(&one, "20.190.160.20", 443), conn(&obs, "185.42.204.1", 1935)];
    let mut c = Core::new(m, State::default(), VecDeque::new());
    c.tick();
    c.p.conns = vec![
        conn(&chrome, "172.217.16.14", 443), conn(&chrome, "193.231.252.1", 443), conn(&steam, "155.133.226.75", 27017), conn(&steam, "23.50.131.20", 443),
        conn(&discord, "162.159.135.234", 443), conn(&any, "195.181.174.167", 7070), conn(&spot, "35.186.224.25", 4070), conn(&qbit, "91.121.1.1", 6881),
        conn(r"C:\Windows\System32\svchost.exe", "20.190.160.20", 443), conn(&chrome, "192.168.1.1", 80),
    ];
    c.tick();
    let key = |s: &str| crate::paths::key(s);
    c.handle(Req::SetOut { key: key(&one), on: false });
    c.p.drops = vec![Drop { path: one.clone(), ip: "20.190.160.20".parse().unwrap(), port: 443, inbound: false }];
    c.p.rules.push(rule("g1", "SetupHelper", r"C:\ProgramData\SetupHelper\SetupHelper.exe", true, true));
    c.p.rules.push(rule("g2", "PrintTool", r"C:\Program Files\PrintTool\PrintTool.exe", true, false));
    c.p.changed = true;
    c.tick();
    for (app, from, to, days, on) in [(&steam, 22 * 60, 7 * 60, 127, false), (&qbit, 9 * 60, 17 * 60, 31, false)] {
        c.handle(Req::PutSched(Sched { id: 0, app: key(app), from, to, days, on }));
    }
    for (name, inbound, allow, proto, ports) in [("Minecraft server", true, true, Proto::Both, "25565"), ("No file sharing", true, false, Proto::Tcp, "139,445")] {
        c.handle(Req::PutRule(Custom { id: 0, name: name.into(), app: String::new(), inbound, allow, proto, ports: ports.into(), ips: String::new(), on: true }));
    }
    c.handle(Req::PutRule(Custom { id: 0, name: "Chrome without port 8080".into(), app: chrome.clone(), inbound: false, allow: false, proto: Proto::Both, ports: "8080".into(), ips: String::new(), on: true }));
    for (id, name, profile) in [("o", "Office-WiFi", Profile::Public), ("c", "Cafe Central", Profile::Public)] {
        c.st.nets.insert(id.into(), NetCfg { name: name.into(), profile, last_seen: 1 });
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::key;
    const A: &str = r"C:\Program Files\App\app.exe";
    const STEAM: &str = r"C:\Program Files (x86)\Steam\steam.exe";

    fn core() -> Core<Mock> {
        let mut m = Mock::new();
        m.conns = vec![conn(A, "8.8.8.8", 443), conn(STEAM, "8.8.4.4", 443), conn(r"C:\Windows\System32\svchost.exe", "8.8.8.8", 443)];
        let mut c = Core::new(m, State::default(), VecDeque::new());
        c.tick();
        c
    }
    fn ok(r: Resp) -> Snapshot {
        match r {
            Resp::Ok(s) => *s,
            o => panic!("{o:?}"),
        }
    }
    fn view(c: &Core<Mock>, p: &str) -> AppView {
        c.snapshot().apps.into_iter().find(|a| a.key == key(p)).unwrap()
    }
    fn has(c: &Core<Mock>, app: &str, allow: bool, inbound: bool) -> bool {
        c.p.applied.rules.iter().any(|r| r.app == app && r.allow == allow && r.inbound == inbound)
    }

    #[test]
    fn nothing_changes_until_asked() {
        let c = core();
        assert!(c.p.applied == Desired::default());
        assert_eq!(c.snapshot().apps.len(), 2, "Windows itself is not listed as an app");
        assert_eq!(c.snapshot().conns.len(), 3);
    }

    #[test]
    fn block_and_allow() {
        let mut c = core();
        ok(c.handle(Req::SetOut { key: key(A), on: false }));
        assert!(has(&c, A, false, false) && !view(&c, A).out);
        ok(c.handle(Req::SetOut { key: key(A), on: true }));
        assert!(c.p.applied.rules.is_empty() && view(&c, A).out);
    }

    #[test]
    fn temporary_access_ends_by_itself() {
        let mut c = core();
        ok(c.handle(Req::SetOut { key: key(A), on: false }));
        ok(c.handle(Req::Temp { key: key(A), minutes: 15 }));
        assert!(view(&c, A).out && !has(&c, A, false, false));
        c.p.now += 14 * 60;
        c.tick();
        assert!(view(&c, A).out);
        c.p.now += 61;
        c.tick();
        assert!(!view(&c, A).out && has(&c, A, false, false));
        assert!(c.events.iter().any(|e| e.kind == EventKind::TempEnd));
    }

    #[test]
    fn temporary_access_ends_even_after_a_restart() {
        let mut c = core();
        ok(c.handle(Req::Temp { key: key(A), minutes: 15 }));
        let st: State = serde_json::from_str(&serde_json::to_string(&c.st).unwrap()).unwrap();
        let mut m = Mock::new();
        m.now = c.p.now + 3600;
        let mut c = Core::new(m, st, VecDeque::new());
        c.tick();
        assert!(has(&c, A, false, false));
    }

    #[test]
    fn schedule_crosses_midnight() {
        let s = Sched { id: 1, app: String::new(), from: 22 * 60, to: 7 * 60, days: 1 << 4, on: true }; // Friday
        assert!(sched_active(&s, (4, 22 * 60)) && sched_active(&s, (5, 6 * 60 + 59)));
        assert!(!sched_active(&s, (4, 6 * 60)) && !sched_active(&s, (5, 7 * 60)) && !sched_active(&s, (5, 23 * 60)));
        let sun = Sched { days: 1 << 6, ..s.clone() };
        assert!(sched_active(&sun, (0, 60)));
        let d = Sched { from: 540, to: 1020, days: 31, ..s.clone() };
        assert!(sched_active(&d, (0, 540)) && !sched_active(&d, (0, 1020)) && !sched_active(&d, (5, 600)));
        assert!(!sched_active(&Sched { on: false, ..d }, (0, 600)));
    }

    #[test]
    fn schedule_blocks_and_releases() {
        let mut c = core();
        ok(c.handle(Req::PutSched(Sched { id: 0, app: key(A), from: 13 * 60, to: 14 * 60, days: 127, on: true })));
        assert!(view(&c, A).out);
        c.p.clock.1 = 13 * 60;
        c.tick();
        assert!(has(&c, A, false, false) && view(&c, A).why == Why::Schedule);
        ok(c.handle(Req::Temp { key: key(A), minutes: 5 }));
        assert!(view(&c, A).out, "temporary access wins over the schedule");
        ok(c.handle(Req::EndTemp { key: key(A) }));
        ok(c.handle(Req::SetOut { key: key(A), on: true }));
        c.p.clock.1 = 14 * 60;
        c.tick();
        assert!(c.p.applied.rules.is_empty());
    }

    #[test]
    fn lockdown_blocks_everything_and_gives_it_back() {
        let mut c = core();
        ok(c.handle(Req::SetProfile(Profile::Lockdown)));
        assert!(c.p.applied.block_in && has(&c, "", false, false));
        assert!(c.snapshot().apps.iter().all(|a| !a.out && !a.inn));
        ok(c.handle(Req::SetProfile(Profile::Home)));
        assert!(c.p.applied == Desired::default() && c.st.orig.is_none());
    }

    #[test]
    fn gaming_keeps_games_only() {
        let mut c = core();
        ok(c.handle(Req::SetProfile(Profile::Gaming)));
        assert!(c.p.applied.out_block && has(&c, STEAM, true, false) && has(&c, A, false, false));
        assert!(has(&c, r"C:\Program Files (x86)\Steam\helper.exe", true, false));
        assert!(has(&c, r"D:\Steam\steamapps\common\Game\game.exe", true, false));
        assert!(c.p.applied.rules.iter().any(|r| r.service == "Dnscache" && r.allow));
        ok(c.handle(Req::SetOut { key: key(STEAM), on: false }));
        assert!(!has(&c, STEAM, true, false), "an app the user blocked stays blocked");
        ok(c.handle(Req::SetProfile(Profile::Streaming)));
        assert!(!has(&c, r"D:\Steam\steamapps\common\Game\game.exe", true, false));
    }

    #[test]
    fn rule_guard_reports_and_undoes() {
        let mut c = core();
        assert!(c.st.guard.is_empty(), "existing rules are the baseline");
        c.p.rules.push(rule("new", "Sneaky", A, true, true));
        let mut store = rule("pkg", "Store app", "", true, true);
        store.packaged = true;
        c.p.rules.push(store);
        c.p.rules.push(rule("blk", "A block", A, false, false));
        c.p.changed = true;
        c.tick();
        let g = c.snapshot().guard;
        assert_eq!(g.len(), 1);
        assert!(c.p.notices.is_empty());
        assert_eq!(c.status().notice.map(|n| n.count), Some(1));
        assert_eq!(c.status().pending, 1);
        ok(c.handle(Req::Guard { id: "new".into(), undo: true }));
        assert!(!c.p.rules.iter().any(|r| r.id == "new"));
        assert_eq!(c.st.guard[0].decision, Some(Decision::Undone));
        assert!(matches!(c.handle(Req::Guard { id: "new".into(), undo: true }), Resp::Err(_)));
    }

    #[test]
    fn rule_guard_sees_changes_and_impostors() {
        let mut c = core();
        c.p.rules[0].print += 1;
        let mut fake = rule("fake", "NetHelmet allow in evil 0", A, true, true);
        fake.group = GROUP.into();
        c.p.rules.push(fake);
        c.p.changed = true;
        c.tick();
        let g = &c.st.guard;
        assert!(g.iter().any(|g| g.id == "base" && g.changed) && g.iter().any(|g| g.id == "fake"));
    }

    #[test]
    fn without_the_icon_a_message_is_shown() {
        let mut c = core();
        ok(c.handle(Req::Tray(false)));
        assert!(!c.p.tray && !c.status().tray);
        c.p.rules.push(rule("new", "Sneaky", A, true, true));
        c.p.changed = true;
        c.tick();
        assert!(c.p.notices.len() == 1 && c.status().notice.is_none());
    }

    #[test]
    fn old_saved_data_gets_the_icon() {
        let st: State = serde_json::from_str(r#"{"notify":false}"#).unwrap();
        assert!(st.tray && !st.notify);
    }

    #[test]
    fn our_own_rules_are_not_reported() {
        let mut c = core();
        ok(c.handle(Req::SetIn { key: key(A), on: true }));
        c.p.changed = true;
        c.tick();
        assert!(c.st.guard.is_empty() && view(&c, A).inn);
    }

    #[test]
    fn our_rules_are_recognised_after_a_restart() {
        let mut c = core();
        ok(c.handle(Req::SetIn { key: key(A), on: true }));
        let mut m = Mock::new();
        m.rules = c.p.rules.clone();
        let mut c = Core::new(m, c.st.clone(), VecDeque::new());
        c.tick();
        assert!(c.st.guard.is_empty() && view(&c, A).inn);
    }

    #[test]
    fn a_removed_rule_comes_back() {
        let mut c = core();
        ok(c.handle(Req::SetOut { key: key(A), on: false }));
        c.p.rules.retain(|r| !r.ours());
        c.p.changed = true;
        c.tick();
        assert!(c.p.rules.iter().any(|r| r.ours()));
    }

    #[test]
    fn rules_from_others_count() {
        let mut c = core();
        c.p.rules.push(rule("in", "In", A, true, true));
        c.p.rules.push(rule("out", "Out", A, false, false));
        c.p.changed = true;
        c.tick();
        assert!(view(&c, A).inn && !view(&c, A).out);
        ok(c.handle(Req::SetOut { key: key(A), on: true }));
        assert!(view(&c, A).out);
        ok(c.handle(Req::SetIn { key: key(A), on: false }));
        assert!(!view(&c, A).inn && has(&c, A, false, true));
    }

    #[test]
    fn networks_switch_the_profile() {
        let mut c = core();
        c.p.net = Some(("h".into(), "Home".into()));
        c.tick();
        assert_eq!(c.st.profile, Profile::Home);
        ok(c.handle(Req::UnknownPublic(true)));
        c.p.net = Some(("x".into(), "Airport".into()));
        c.tick();
        assert!(c.st.profile == Profile::Public && c.p.applied.block_in);
        c.p.net = Some(("h".into(), "Home".into()));
        c.tick();
        assert_eq!(c.st.profile, Profile::Home);
        ok(c.handle(Req::SetProfile(Profile::Lockdown)));
        c.p.net = Some(("x".into(), "Airport".into()));
        c.tick();
        assert_eq!(c.st.profile, Profile::Lockdown, "a manual lockdown is never lifted");
    }

    #[test]
    fn a_failed_change_is_taken_back() {
        let mut c = core();
        c.p.fail = true;
        assert!(matches!(c.handle(Req::SetOut { key: key(A), on: false }), Resp::Err(_)));
        assert!(view(&c, A).out);
    }

    #[test]
    fn updated_apps_keep_their_rules() {
        let mut c = core();
        let (v1, v2) = (r"C:\Users\U\AppData\Local\Discord\app-1.0.1\Discord.exe", r"C:\Users\U\AppData\Local\Discord\app-1.0.2\Discord.exe");
        c.p.conns = vec![conn(v1, "8.8.8.8", 443)];
        c.tick();
        ok(c.handle(Req::SetOut { key: key(v1), on: false }));
        c.p.conns = vec![conn(v2, "8.8.8.8", 443)];
        c.tick();
        assert!(has(&c, v2, false, false));
    }

    #[test]
    fn score_rises_with_fixes() {
        let mut c = core();
        c.p.conns.push(conn(r"C:\Program Files\AnyDesk\AnyDesk.exe", "8.8.8.8", 443));
        c.p.rdp = true;
        c.p.changed = true;
        c.tick();
        assert_eq!(c.snapshot().score, 100 - 15 - 10 - 10);
        ok(c.handle(Req::UnknownPublic(true)));
        ok(c.handle(Req::BlockAll { key: key(r"C:\Program Files\AnyDesk\AnyDesk.exe") }));
        assert_eq!(c.snapshot().score, 90);
    }

    #[test]
    fn bad_requests_are_refused() {
        let mut c = core();
        for r in [
            Req::AddApp { path: r"C:\Windows\System32\svchost.exe".into() },
            Req::AddApp { path: r"\\server\x.exe".into() },
            Req::Temp { key: key(A), minutes: 0 },
            Req::PutSched(Sched { id: 0, app: key(A), from: 5000, to: 1, days: 1, on: true }),
            Req::SetOut { key: "nope".into(), on: true },
        ] {
            assert!(matches!(c.handle(r), Resp::Err(_)));
        }
    }

    fn custom() -> Custom {
        Custom { id: 0, name: "Game".into(), app: String::new(), inbound: true, allow: true, proto: Proto::Both, ports: "25565, 25570-25580".into(), ips: String::new(), on: true }
    }

    #[test]
    fn own_rules_are_applied_edited_and_deleted() {
        let mut c = core();
        let s = ok(c.handle(Req::PutRule(custom())));
        assert_eq!(c.p.applied.rules.len(), 2, "one for TCP and one for UDP");
        assert!(c.p.applied.rules.iter().all(|r| r.ports == "25565,25570-25580" && r.allow && r.inbound));
        ok(c.handle(Req::PutRule(Custom { proto: Proto::Tcp, allow: false, ..s.rules[0].clone() })));
        assert!(c.p.applied.rules.len() == 1 && c.st.rules.len() == 1);
        ok(c.handle(Req::PutRule(Custom { on: false, ..c.st.rules[0].clone() })));
        assert!(c.p.applied.rules.is_empty());
        ok(c.handle(Req::DelRule { id: 1 }));
        assert!(c.st.rules.is_empty());
    }

    #[test]
    fn a_rule_for_one_port_does_not_block_the_app() {
        let mut c = core();
        let mut r = rule("p", "One port", A, false, false);
        r.partial = true;
        c.p.rules.push(r);
        c.p.changed = true;
        c.tick();
        assert!(view(&c, A).out);
    }

    #[test]
    fn old_backups_still_load() {
        let b: Backup = serde_json::from_str(r#"{"nethelmet_backup":1,"apps":{},"scheds":[],"unknown_public":true}"#).unwrap();
        ok(core().handle(Req::Import(b)));
    }

    #[test]
    fn backup_round_trip() {
        let mut c = core();
        ok(c.handle(Req::SetOut { key: key(A), on: false }));
        let Resp::Backup(b) = c.handle(Req::Export) else { panic!() };
        ok(c.handle(Req::SetOut { key: key(A), on: true }));
        ok(c.handle(Req::Import(b)));
        assert!(has(&c, A, false, false));
    }

    #[test]
    fn steady_connections_are_one_event() {
        let mut c = core();
        for _ in 0..1000 {
            c.p.now += 2;
            c.tick();
        }
        assert_eq!(c.events.iter().filter(|e| matches!(e.kind, EventKind::Connect { .. })).count(), 2);
    }
}
