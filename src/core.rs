//! The brain of NetHelmet. It decides which firewall rules should exist and
//! keeps the timeline, and talks to Windows only through `Platform`.
use crate::{geo, model::*, paths, regrule::RegRule, ruletext};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FwRule {
    pub name: String,
    /// Empty means every program.
    pub app: String,
    pub service: String,
    pub allow: bool,
    pub inbound: bool,
    /// None means every protocol; 6 is TCP and 17 is UDP.
    pub proto: Option<u8>,
    pub ports: String,
    pub ips: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Desired {
    pub rules: BTreeSet<FwRule>,
    /// Refuse everything that has no allow rule (gaming and streaming).
    pub out_block: bool,
    /// Refuse every incoming connection, even allowed ones.
    pub block_in: bool,
}

#[derive(Clone, Debug)]
pub struct RawConn {
    pub path: String,
    pub ip: std::net::IpAddr,
    pub port: u16,
    pub local_port: u16,
    pub inbound: bool,
}

#[derive(Clone, Debug)]
pub struct Drop {
    pub path: String,
    pub ip: std::net::IpAddr,
    pub port: u16,
    pub inbound: bool,
}

pub trait Platform: Send {
    fn now(&self) -> i64;
    /// Day of the week (Monday is 0) and minutes after midnight, local time.
    fn local(&self) -> (u8, u16);
    fn apply(&mut self, want: &Desired, orig: &mut Option<OrigPolicy>) -> Result<(), String>;
    fn rules(&mut self) -> Result<Vec<RegRule>, String>;
    /// True when firewall rules changed since the last call.
    fn rules_changed(&mut self) -> bool;
    fn conns(&mut self) -> Vec<RawConn>;
    fn drops(&mut self) -> Vec<Drop>;
    fn network(&mut self) -> Option<(String, String)>;
    fn firewall_on(&mut self) -> bool;
    fn turn_on(&mut self) -> Result<(), String>;
    fn describe(&mut self, path: &str) -> (String, String);
    /// Readable text for rule names Windows keeps as `@file.dll,-123`.
    fn title(&mut self, name: &str) -> String {
        name.into()
    }
    fn exists(&self, path: &str) -> bool;
    /// Programs in the folder of an app.
    fn helpers(&mut self, path: &str) -> Vec<String>;
    fn games(&mut self) -> Vec<String>;
    fn remove_rule(&mut self, id: &str) -> Result<(), String>;
    fn disable_rule(&mut self, id: &str) -> Result<(), String>;
    fn remote_desktop(&mut self) -> bool;
    fn notify(&mut self, title: &str, text: &str);
    /// Shows or hides the icon next to the clock.
    fn tray(&mut self, on: bool);
    fn save(&mut self, state: &State, events: &VecDeque<Event>) -> Result<(), String>;
}

const REMOTE: &[&str] = &["anydesk", "teamviewer", "teamviewer_service", "rustdesk", "ultraviewer", "ultraviewer_desktop", "winvnc", "tvnserver", "supremo", "ammyy", "remoting_host", "splashtop"];
const GAMING: &[&str] = &["steam", "discord", "epicgameslauncher", "battle.net", "riotclientservices", "galaxyclient", "eadesktop", "ubisoftconnect", "upc", "teamspeak3", "ts3client_win64"];
const STREAMING: &[&str] = &["steam", "discord", "obs64", "obs32", "streamlabs obs", "streamlabs desktop"];
const MAX_EVENTS: usize = 2000;
const MAX_RULES: usize = 900;

pub fn sched_active(s: &Sched, (day, min): (u8, u16)) -> bool {
    let on = |d: u8| s.days & (1 << d) != 0;
    if !s.on {
        return false;
    }
    if s.from < s.to {
        on(day) && min >= s.from && min < s.to
    } else {
        // Past midnight the window belongs to the day it started on.
        on(day) && min >= s.from || on((day + 6) % 7) && min < s.to
    }
}

pub struct Core<P: Platform> {
    pub p: P,
    pub st: State,
    pub events: VecDeque<Event>,
    applied: Option<Desired>,
    rules: Vec<RegRule>,
    conns: Vec<ConnView>,
    fw_on: bool,
    rdp: bool,
    net: Option<(String, String)>,
    recent: HashMap<(String, String, u8), i64>,
    windows_sched: BTreeSet<String>,
    helper_cache: HashMap<String, Vec<String>>,
    games: Vec<String>,
    dirty: bool,
    saved_at: i64,
    last_scan: i64,
    last_notice: i64,
    notice: Option<Notice>,
    problem: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Eff {
    out: bool,
    inn: bool,
    why: Why,
}

#[derive(Default)]
struct Foreign {
    in_allow: BTreeSet<String>,
    in_block: BTreeSet<String>,
    out_block: BTreeSet<String>,
}

impl<P: Platform> Core<P> {
    pub fn new(p: P, st: State, events: VecDeque<Event>) -> Self {
        Core {
            p,
            st,
            events,
            applied: None,
            rules: vec![],
            conns: vec![],
            fw_on: true,
            rdp: false,
            net: None,
            recent: HashMap::new(),
            windows_sched: BTreeSet::new(),
            helper_cache: HashMap::new(),
            games: vec![],
            dirty: false,
            saved_at: 0,
            last_scan: 0,
            last_notice: 0,
            notice: None,
            problem: None,
        }
    }

    fn event(&mut self, app: &str, exe: &str, kind: EventKind) {
        let at = self.p.now();
        self.events.push_front(Event { at, app: app.into(), exe: exe.into(), kind, times: 1 });
        self.events.truncate(MAX_EVENTS);
        self.dirty = true;
    }

    fn app_event(&mut self, key: &str, kind: EventKind) {
        if let Some(a) = self.st.apps.get(key) {
            let (n, e) = (a.name.clone(), a.paths.first().cloned().unwrap_or_default());
            self.event(&n, &e, kind);
        }
    }

    fn is_ours(&self, r: &RegRule) -> bool {
        r.ours() && self.applied.as_ref().is_some_and(|d| d.rules.iter().any(|w| w.name == r.name))
    }

    fn foreign(&self) -> Foreign {
        let mut f = Foreign::default();
        for r in self.rules.iter().filter(|r| r.active && !r.app.is_empty() && !r.ours()) {
            let k = paths::key(&r.app);
            match (r.inbound, r.allow) {
                (true, true) => f.in_allow.insert(k),
                // A block for some ports or addresses does not block the whole app.
                (true, false) if !r.partial => f.in_block.insert(k),
                (false, false) if !r.partial => f.out_block.insert(k),
                _ => false,
            };
        }
        f
    }

    fn in_mode(&self, a: &AppCfg) -> Option<bool> {
        match self.st.profile {
            Profile::Gaming => Some(a.gaming),
            Profile::Streaming => Some(a.streaming),
            _ => None,
        }
    }

    fn effective(&self, key: &str, a: &AppCfg, f: &Foreign) -> Eff {
        let off = |why| Eff { out: false, inn: false, why };
        if self.st.profile == Profile::Lockdown || self.in_mode(a) == Some(false) {
            return off(Why::Profile);
        }
        let temp = a.temp_until.is_some_and(|t| t > self.p.now());
        let sched = self.st.scheds.iter().any(|s| s.app == key && sched_active(s, self.p.local()));
        if sched && !temp {
            return off(Why::Schedule);
        }
        let mut inn = a.inn.unwrap_or_else(|| f.in_allow.contains(key)) && !f.in_block.contains(key);
        if self.st.profile == Profile::Public {
            inn = false;
        }
        Eff { out: temp || a.out && !f.out_block.contains(key), inn, why: if temp { Why::Temp } else { Why::Rule } }
    }

    fn files(&mut self, a: &AppCfg, all: bool) -> Vec<String> {
        let mut v: Vec<String> = a.paths.iter().take(3).cloned().collect();
        if all {
            for p in a.paths.iter().take(1) {
                let more = match self.helper_cache.get(p) {
                    Some(m) => m.clone(),
                    None => {
                        let m = self.p.helpers(p);
                        self.helper_cache.insert(p.clone(), m.clone());
                        m
                    }
                };
                v.extend(more);
            }
        }
        let mut seen = BTreeSet::new();
        v.retain(|p| !paths::is_critical(p) && seen.insert(p.to_lowercase()));
        v
    }

    pub fn desired(&mut self) -> Desired {
        let mut d = Desired::default();
        let mut add = |app: &str, service: &str, allow: bool, inbound: bool| {
            let id = paths::hash(&format!("{}|{service}|{allow}|{inbound}", app.to_lowercase()));
            let what = if app.is_empty() { "everything" } else if !service.is_empty() { service } else { paths::stem(app) };
            let name = format!("NetHelmet {} {} {what} {:08x}", if allow { "allow" } else { "block" }, if inbound { "in" } else { "out" }, id as u32);
            d.rules.insert(FwRule { name, app: app.into(), service: service.into(), allow, inbound, proto: None, ports: String::new(), ips: String::new() });
        };
        let profile = self.st.profile;
        if profile == Profile::Lockdown {
            add("", "", false, false);
            add("", "", false, true);
            d.block_in = true;
            return d;
        }
        let closed = matches!(profile, Profile::Gaming | Profile::Streaming);
        let f = self.foreign();
        let apps: Vec<(String, AppCfg)> = self.st.apps.iter().map(|(k, a)| (k.clone(), a.clone())).collect();
        let mut blocked = BTreeSet::new();
        for (k, a) in &apps {
            let e = self.effective(k, a, &f);
            let kept = self.in_mode(a) == Some(true);
            for path in self.files(a, a.helpers || kept) {
                if !e.out {
                    add(&path, "", false, false);
                    blocked.insert(path.to_lowercase());
                } else if closed {
                    add(&path, "", true, false);
                }
                let off_by = matches!(e.why, Why::Profile | Why::Schedule);
                if off_by || a.inn == Some(false) {
                    add(&path, "", false, true);
                } else if a.inn == Some(true) {
                    add(&path, "", true, true);
                }
            }
        }
        if closed {
            // Without these Windows cannot get an address or look up names.
            for s in ["Dnscache", "Dhcp", "NlaSvc", "W32Time"] {
                add(r"%SystemRoot%\System32\svchost.exe", s, true, false);
            }
            if profile == Profile::Gaming {
                if self.games.is_empty() {
                    self.games = self.p.games();
                }
                for g in self.games.iter().filter(|g| !blocked.contains(&g.to_lowercase())).take(MAX_RULES - 300) {
                    add(g, "", true, false);
                }
            }
        }
        for c in self.st.rules.iter().filter(|c| c.on) {
            let protos: &[Option<u8>] = match c.proto {
                Proto::Any => &[None],
                Proto::Tcp => &[Some(6)],
                Proto::Udp => &[Some(17)],
                Proto::Both => &[Some(6), Some(17)],
            };
            for p in protos {
                let id = paths::hash(&format!("{}|{}|{}|{}|{p:?}|{}|{}", c.id, c.app.to_lowercase(), c.allow, c.inbound, c.ports, c.ips));
                d.rules.insert(FwRule { name: format!("NetHelmet rule {} {:08x}", c.name, id as u32), app: c.app.clone(), service: String::new(), allow: c.allow, inbound: c.inbound, proto: *p, ports: c.ports.clone(), ips: c.ips.clone() });
            }
        }
        d.out_block = closed;
        d.block_in = profile == Profile::Public;
        d
    }

    /// Brings Windows Firewall in line with the current decisions.
    pub fn sync(&mut self, force: bool) -> Result<(), String> {
        let want = self.desired();
        if !force && self.applied.as_ref() == Some(&want) {
            return Ok(());
        }
        let had = self.st.orig;
        let r = self.p.apply(&want, &mut self.st.orig);
        if had != self.st.orig {
            self.dirty = true;
        }
        r?;
        self.applied = Some(want);
        if let Ok(r) = self.p.rules() {
            self.rules = r;
        }
        Ok(())
    }

    fn see(&mut self, path: &str) -> Option<String> {
        if paths::is_windows(path) || paths::stem(path).eq_ignore_ascii_case("nethelmet") {
            return None;
        }
        let key = paths::key(path);
        let now = self.p.now();
        if let Some(a) = self.st.apps.get_mut(&key) {
            if now - a.last_seen > 3600 {
                a.last_seen = now;
                self.dirty = true;
            }
            if !a.paths.first().is_some_and(|p| p.eq_ignore_ascii_case(path)) {
                a.paths.retain(|p| !p.eq_ignore_ascii_case(path));
                a.paths.insert(0, path.into());
                a.paths.truncate(3);
                self.dirty = true;
            }
            return Some(key);
        }
        self.add_app(path);
        Some(key)
    }

    fn add_app(&mut self, path: &str) {
        let (name, publisher) = self.p.describe(path);
        let stem = paths::stem(path).to_lowercase();
        let now = self.p.now();
        self.st.apps.insert(
            paths::key(path),
            AppCfg {
                name: if name.trim().is_empty() { paths::stem(path).into() } else { name.trim().into() },
                publisher,
                paths: vec![path.into()],
                out: true,
                inn: None,
                temp_until: None,
                helpers: false,
                gaming: GAMING.contains(&stem.as_str()),
                streaming: STREAMING.contains(&stem.as_str()),
                last_seen: now,
            },
        );
        self.dirty = true;
    }

    fn once_per(&mut self, app: &str, what: &str, kind: u8, secs: i64) -> bool {
        let now = self.p.now();
        if self.recent.len() > 4000 {
            self.recent.retain(|_, t| now - *t < 1800);
        }
        let k = (app.to_string(), what.to_string(), kind);
        // The timer restarts on every sighting, so a steady connection is one event.
        let old = self.recent.insert(k, now);
        old.is_none_or(|t| now - t > secs)
    }

    fn scan_conns(&mut self) {
        let raw = self.p.conns();
        let mut out = vec![];
        for c in raw {
            if geo::is_noise(c.ip) {
                continue;
            }
            let key = self.see(&c.path);
            let name = match &key {
                Some(k) => self.st.apps[k].name.clone(),
                None => "Windows".into(),
            };
            let cc = geo::lookup(c.ip);
            if key.is_some() && cc != "LAN" && self.once_per(&c.path, &cc, c.inbound as u8, 900) {
                self.event(&name, &c.path, EventKind::Connect { ip: c.ip.to_string(), port: c.port, cc: cc.clone() });
            }
            out.push(ConnView { key, app: name, exe: c.path, ip: c.ip.to_string(), port: c.port, local_port: c.local_port, inbound: c.inbound, cc });
        }
        out.sort_by(|a, b| (a.key.is_none(), a.app.to_lowercase(), &a.ip, a.port).cmp(&(b.key.is_none(), b.app.to_lowercase(), &b.ip, b.port)));
        out.dedup_by(|a, b| a.exe == b.exe && a.ip == b.ip && a.port == b.port && a.inbound == b.inbound);
        self.conns = out;
    }

    fn scan_drops(&mut self) {
        for d in self.p.drops() {
            if geo::is_noise(d.ip) || paths::is_windows(&d.path) {
                continue;
            }
            let Some(key) = self.see(&d.path) else { continue };
            let name = self.st.apps[&key].name.clone();
            let cc = geo::lookup(d.ip);
            let kind = 2 + d.inbound as u8;
            if self.once_per(&d.path, "", kind, 600) {
                let (ip, port) = (d.ip.to_string(), d.port);
                let k = if d.inbound { EventKind::BlockedIn { ip, port, cc } } else { EventKind::BlockedOut { ip, port, cc } };
                self.event(&name, &d.path, k);
            } else if let Some(e) = self.events.iter_mut().take(200).find(|e| {
                e.exe == d.path && matches!((&e.kind, d.inbound), (EventKind::BlockedOut { .. }, false) | (EventKind::BlockedIn { .. }, true))
            }) {
                e.times += 1;
            }
        }
    }

    fn scan_rules(&mut self) -> Result<(), String> {
        self.rules = self.p.rules()?;
        let first = self.st.known_rules.is_empty();
        let mut known = BTreeMap::new();
        let mut fresh = vec![];
        for r in &self.rules {
            if self.is_ours(r) {
                continue;
            }
            let old = self.st.known_rules.get(&r.id);
            known.insert(r.id.clone(), r.print);
            if !first && old != Some(&r.print) && r.active && r.allow && !r.packaged {
                fresh.push((r.clone(), old.is_some()));
            }
        }
        if known != self.st.known_rules {
            self.st.known_rules = known;
            self.dirty = true;
        }
        let now = self.p.now();
        // A decision about a rule that no longer exists needs no answer.
        let ids: BTreeSet<&str> = self.rules.iter().map(|r| r.id.as_str()).collect();
        let n = self.st.guard.len();
        self.st.guard.retain(|g| g.decision.is_some() || ids.contains(g.id.as_str()));
        self.dirty |= n != self.st.guard.len();
        let count = fresh.len();
        let mut last = String::new();
        for (r, changed) in fresh {
            self.st.guard.retain(|g| g.id != r.id);
            let title = self.p.title(&r.name);
            let label = if r.app.is_empty() { title.clone() } else { self.p.describe(&r.app).0 };
            let label = if label.trim().is_empty() { paths::stem(&r.app).to_string() } else { label };
            self.event(&label, &r.app, EventKind::RuleAdded { rule: title.clone() });
            last = label;
            self.st.guard.insert(0, GuardItem { id: r.id, name: title, app: r.app, inbound: r.inbound, ports: r.ports, changed, at: now, decision: None });
        }
        self.st.guard.truncate(200);
        if count > 0 && self.st.notify && now - self.last_notice > 60 {
            self.last_notice = now;
            if self.st.tray {
                // The icon next to the clock shows it as a normal notification.
                self.notice = Some(Notice { at: now, app: last, count: count as u32 });
                return Ok(());
            }
            let text = match (self.st.lang_ro, count) {
                (false, 1) => format!("A new firewall rule was added for {last}.\n\nOpen NetHelmet and choose Rule guard to keep it or undo it."),
                (false, n) => format!("{n} new firewall rules were added.\n\nOpen NetHelmet and choose Rule guard to keep or undo them."),
                (true, 1) => format!("A apărut o regulă nouă în firewall pentru {last}.\n\nDeschide NetHelmet, la Paznicul regulilor, ca s-o păstrezi sau s-o anulezi."),
                (true, n) => format!("Au apărut {n} reguli noi în firewall.\n\nDeschide NetHelmet, la Paznicul regulilor, ca să le păstrezi sau să le anulezi."),
            };
            self.p.notify("NetHelmet", &text);
        }
        Ok(())
    }

    fn scan_network(&mut self) {
        let net = self.p.network();
        let now = self.p.now();
        if let Some((id, name)) = &net {
            let first_run = self.st.nets.is_empty() && self.st.last_net.is_none();
            let moved = self.st.last_net.as_ref() != Some(id);
            let known = self.st.nets.contains_key(id);
            if !known {
                let profile = if self.st.unknown_public && !first_run { Profile::Public } else { Profile::Home };
                self.st.nets.insert(id.clone(), NetCfg { name: name.clone(), profile, last_seen: now });
            }
            if moved {
                self.dirty = true;
                self.st.last_net = Some(id.clone());
                let n = self.st.nets.get_mut(id).unwrap();
                n.name = name.clone();
                n.last_seen = now;
                let to = n.profile;
                // Gaming, Streaming and Lockdown are chosen by hand and stay on.
                if matches!(self.st.profile, Profile::Home | Profile::Public) && self.st.profile != to {
                    self.st.profile = to;
                    self.event("NetHelmet", "", EventKind::Profile { to, net: Some(name.clone()) });
                }
            }
        }
        self.net = net;
    }

    /// Called every two seconds.
    pub fn tick(&mut self) {
        let now = self.p.now();
        if self.applied.is_none() {
            // After a start, learn which rules are ours before looking for strangers.
            self.rules = self.p.rules().unwrap_or_default();
            self.problem = self.sync(true).err();
        }
        let ended: Vec<String> = self.st.apps.iter().filter(|(_, a)| a.temp_until.is_some_and(|t| t <= now)).map(|(k, _)| k.clone()).collect();
        for k in ended {
            self.st.apps.get_mut(&k).unwrap().temp_until = None;
            self.app_event(&k, EventKind::TempEnd);
        }
        let local = self.p.local();
        let active: BTreeSet<String> = self.st.scheds.iter().filter(|s| sched_active(s, local)).map(|s| s.app.clone()).collect();
        for k in active.difference(&self.windows_sched.clone()) {
            self.app_event(k, EventKind::SchedStart);
        }
        for k in self.windows_sched.clone().difference(&active) {
            self.app_event(k, EventKind::SchedEnd);
        }
        self.windows_sched = active;
        self.scan_network();
        self.scan_conns();
        self.scan_drops();
        let changed = self.p.rules_changed() || now - self.last_scan >= 60;
        let mut problem = None;
        if changed {
            self.last_scan = now;
            self.fw_on = self.p.firewall_on();
            self.rdp = self.p.remote_desktop();
            problem = self.scan_rules().err();
        }
        // Put back any of our rules that something else removed.
        let missing = changed && self.applied.as_ref().is_some_and(|d| d.rules.iter().any(|w| !self.rules.iter().any(|r| r.name == w.name && r.active)));
        let r = self.sync(missing);
        self.problem = r.err().or(problem);
        if self.dirty && now - self.saved_at >= 10 {
            self.save();
        }
    }

    pub fn save(&mut self) {
        self.saved_at = self.p.now();
        match self.p.save(&self.st, &self.events) {
            Ok(()) => self.dirty = false,
            Err(e) => self.problem = Some(e),
        }
    }

    fn issues(&self, apps: &[AppView]) -> Vec<(u32, Issue)> {
        let mut v = vec![];
        if !self.fw_on {
            v.push((40, Issue::FirewallOff));
        }
        let mut inbound = vec![];
        for a in apps {
            let who = || (a.key.clone(), a.name.clone());
            if a.out && a.why != Why::Temp && REMOTE.contains(&paths::stem(&a.path).to_lowercase().as_str()) {
                let (key, name) = who();
                v.push((15, Issue::Remote { key, name }));
            } else if a.inn {
                let (key, name) = who();
                inbound.push((5, Issue::Inbound { key, name }));
            }
        }
        let pending = self.st.guard.iter().filter(|g| g.decision.is_none()).count() as u32;
        if pending > 0 {
            v.push((15, Issue::Guard { count: pending }));
        }
        if self.rdp && self.st.profile != Profile::Lockdown {
            v.push((10, Issue::Rdp));
        }
        if !self.st.unknown_public {
            v.push((10, Issue::UnknownNet));
        }
        inbound.truncate(4);
        v.extend(inbound);
        v
    }

    pub fn status(&self) -> Status {
        Status {
            version: VERSION.into(),
            firewall_on: self.fw_on,
            profile: self.st.profile,
            pending: self.st.guard.iter().filter(|g| g.decision.is_none()).count() as u32,
            tray: self.st.tray,
            ro: self.st.lang_ro,
            notice: self.notice.clone(),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let f = self.foreign();
        let mut apps: Vec<AppView> = self
            .st
            .apps
            .iter()
            .map(|(k, a)| {
                let e = self.effective(k, a, &f);
                AppView {
                    key: k.clone(),
                    name: a.name.clone(),
                    publisher: a.publisher.clone(),
                    path: a.paths.first().cloned().unwrap_or_default(),
                    out: e.out,
                    inn: e.inn,
                    why: e.why,
                    out_rule: a.out && !f.out_block.contains(k),
                    in_rule: a.inn,
                    temp_until: a.temp_until,
                    helpers: a.helpers,
                    gaming: a.gaming,
                    streaming: a.streaming,
                    active: self.conns.iter().filter(|c| c.key.as_ref() == Some(k)).count() as u32,
                }
            })
            .collect();
        apps.sort_by_cached_key(|a| (a.name.to_lowercase(), a.key.clone()));
        let issues = self.issues(&apps);
        let mut nets: Vec<(i64, NetView)> = self
            .st
            .nets
            .iter()
            .map(|(id, n)| (n.last_seen, NetView { id: id.clone(), name: n.name.clone(), profile: n.profile, current: self.net.as_ref().is_some_and(|c| &c.0 == id) }))
            .collect();
        nets.sort_by_key(|(t, n)| (!n.current, -t));
        Snapshot {
            version: VERSION.into(),
            now: self.p.now(),
            firewall_on: self.fw_on,
            profile: self.st.profile,
            net: self.net.as_ref().map(|n| n.1.clone()),
            score: 100u32.saturating_sub(issues.iter().map(|i| i.0).sum()),
            issues,
            apps,
            conns: self.conns.clone(),
            events: self.events.iter().take(400).cloned().collect(),
            guard: self.st.guard.clone(),
            nets: nets.into_iter().map(|n| n.1).collect(),
            scheds: self.st.scheds.clone(),
            rules: self.st.rules.clone(),
            unknown_public: self.st.unknown_public,
            notify: self.st.notify,
            tray: self.st.tray,
            problem: self.problem.clone(),
        }
    }

    /// Turns off rules made by others that would overrule the user's choice to allow.
    fn clear_foreign(&mut self, key: &str, inbound: bool) -> Result<(), String> {
        let ids: Vec<String> = self.rules.iter().filter(|r| r.active && !r.allow && !r.partial && r.inbound == inbound && !r.ours() && !r.app.is_empty() && paths::key(&r.app) == key).map(|r| r.id.clone()).collect();
        for id in &ids {
            self.p.disable_rule(id)?;
        }
        if !ids.is_empty() {
            self.rules = self.p.rules()?;
        }
        Ok(())
    }

    fn app(&mut self, key: &str) -> Result<&mut AppCfg, String> {
        self.st.apps.get_mut(key).ok_or_else(|| "unknown app".into())
    }

    fn change(&mut self, req: Req) -> Result<(), String> {
        match req {
            Req::SetOut { key, on } => {
                self.app(&key)?;
                if on {
                    self.clear_foreign(&key, false)?;
                }
                let a = self.app(&key)?;
                a.out = on;
                a.temp_until = None;
                self.app_event(&key, if on { EventKind::Allowed } else { EventKind::Blocked });
            }
            Req::SetIn { key, on } => {
                self.app(&key)?;
                if on {
                    self.clear_foreign(&key, true)?;
                }
                self.app(&key)?.inn = Some(on);
            }
            Req::BlockAll { key } => {
                let a = self.app(&key)?;
                (a.out, a.inn, a.temp_until) = (false, Some(false), None);
                self.app_event(&key, EventKind::Blocked);
            }
            Req::Temp { key, minutes } => {
                if !(1..=1440).contains(&minutes) {
                    return Err("invalid time".into());
                }
                self.app(&key)?;
                self.clear_foreign(&key, false)?;
                let until = self.p.now() + minutes as i64 * 60;
                let a = self.app(&key)?;
                a.out = false;
                a.temp_until = Some(until);
                self.app_event(&key, EventKind::TempStart { until });
            }
            Req::EndTemp { key } => {
                self.app(&key)?.temp_until = None;
                self.app_event(&key, EventKind::TempEnd);
            }
            Req::Helpers { key, on } => {
                self.helper_cache.clear();
                self.app(&key)?.helpers = on;
            }
            Req::InMode { key, mode, on } => {
                let a = self.app(&key)?;
                match mode {
                    Mode::Gaming => a.gaming = on,
                    Mode::Streaming => a.streaming = on,
                }
            }
            Req::AddApp { path } => {
                let ok = path.len() > 3 && path.get(1..3) == Some(":\\") && path.to_lowercase().ends_with(".exe") && !path.contains(['|', '"', '*', '?']);
                if !ok || !self.p.exists(&path) {
                    return Err("not a program file".into());
                }
                if paths::is_critical(&path) {
                    return Err("critical".into());
                }
                if !self.st.apps.contains_key(&paths::key(&path)) {
                    self.add_app(&path);
                }
            }
            Req::RemoveApp { key } => {
                self.st.apps.remove(&key);
                self.st.scheds.retain(|s| s.app != key);
            }
            Req::SetProfile(to) => {
                if self.st.profile != to {
                    self.games.clear();
                    self.helper_cache.clear();
                    self.st.profile = to;
                    self.event("NetHelmet", "", EventKind::Profile { to, net: None });
                }
            }
            Req::Guard { id, undo } => {
                let g = self.st.guard.iter().find(|g| g.id == id && g.decision.is_none()).cloned().ok_or("unknown rule")?;
                if undo {
                    if g.changed {
                        self.p.disable_rule(&id)?;
                    } else {
                        self.p.remove_rule(&id)?;
                    }
                }
                let g = self.st.guard.iter_mut().find(|g| g.id == id).unwrap();
                g.decision = Some(if undo { Decision::Undone } else { Decision::Kept });
                self.rules = self.p.rules()?;
            }
            Req::NetProfile { id, profile } => {
                if !matches!(profile, Profile::Home | Profile::Public) {
                    return Err("invalid profile".into());
                }
                let current = self.net.as_ref().is_some_and(|n| n.0 == id);
                self.st.nets.get_mut(&id).ok_or("unknown network")?.profile = profile;
                if current && matches!(self.st.profile, Profile::Home | Profile::Public) {
                    self.change(Req::SetProfile(profile))?;
                }
            }
            Req::ForgetNet { id } => {
                if self.net.as_ref().is_some_and(|n| n.0 == id) {
                    return Err("network in use".into());
                }
                self.st.nets.remove(&id);
            }
            Req::UnknownPublic(on) => self.st.unknown_public = on,
            Req::PutSched(mut s) => {
                if s.from >= 1440 || s.to >= 1440 || s.days & 127 == 0 || !self.st.apps.contains_key(&s.app) {
                    return Err("invalid schedule".into());
                }
                s.days &= 127;
                match self.st.scheds.iter_mut().find(|o| o.id == s.id && s.id != 0) {
                    Some(o) => *o = s,
                    None => {
                        s.id = self.st.scheds.iter().map(|o| o.id).max().unwrap_or(0) + 1;
                        self.st.scheds.push(s);
                    }
                }
            }
            Req::DelSched { id } => self.st.scheds.retain(|s| s.id != id),
            Req::PutRule(c) => {
                let mut c = ruletext::clean(c)?;
                if !c.app.is_empty() && !self.p.exists(&c.app) {
                    return Err("not a program file".into());
                }
                if let Some(o) = self.st.rules.iter_mut().find(|o| o.id == c.id && c.id != 0) {
                    *o = c;
                } else if self.st.rules.len() >= 200 {
                    return Err("too many rules".into());
                } else {
                    c.id = self.st.rules.iter().map(|o| o.id).max().unwrap_or(0) + 1;
                    self.st.rules.push(c);
                }
            }
            Req::DelRule { id } => self.st.rules.retain(|c| c.id != id),
            Req::FirewallOn => {
                self.p.turn_on()?;
                self.fw_on = self.p.firewall_on();
            }
            Req::Notify(on) => self.st.notify = on,
            Req::Tray(on) => {
                self.st.tray = on;
                self.p.tray(on);
            }
            Req::Lang { ro } => self.st.lang_ro = ro,
            Req::ClearTimeline => self.events.clear(),
            Req::Import(b) => {
                if b.nethelmet_backup != 1 {
                    return Err("not a NetHelmet backup".into());
                }
                self.st.apps = b.apps.into_iter().filter(|(k, a)| a.paths.first().is_some_and(|p| &paths::key(p) == k && !paths::is_critical(p))).collect();
                for a in self.st.apps.values_mut() {
                    a.temp_until = None;
                }
                let apps = &self.st.apps;
                self.st.scheds = b.scheds.into_iter().filter(|s| s.from < 1440 && s.to < 1440 && apps.contains_key(&s.app)).collect();
                self.st.rules = b.rules.into_iter().filter_map(|c| ruletext::clean(c).ok()).take(200).enumerate().map(|(i, c)| Custom { id: i as u32 + 1, ..c }).collect();
                self.st.unknown_public = b.unknown_public;
            }
            Req::Snapshot | Req::Export => {}
        }
        Ok(())
    }

    pub fn handle(&mut self, req: Req) -> Resp {
        match req {
            Req::Snapshot => return Resp::Ok(Box::new(self.snapshot())),
            Req::Export => return Resp::Backup(Backup { nethelmet_backup: 1, apps: self.st.apps.clone(), scheds: self.st.scheds.clone(), rules: self.st.rules.clone(), unknown_public: self.st.unknown_public }),
            _ => {}
        }
        let before = (self.st.clone(), self.events.clone());
        let r = self.change(req).and_then(|_| self.sync(false));
        if let Err(e) = r {
            // Keep what is shown equal to what Windows really does.
            let orig = self.st.orig;
            (self.st, self.events) = before;
            self.st.orig = orig.or(self.st.orig);
            let _ = self.sync(true);
            return Resp::Err(e);
        }
        self.dirty = true;
        self.save();
        Resp::Ok(Box::new(self.snapshot()))
    }
}
