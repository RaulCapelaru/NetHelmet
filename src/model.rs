//! Data shared by the service, the interface and the saved state.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Profile {
    #[default]
    Home,
    Public,
    Gaming,
    Streaming,
    Lockdown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Gaming,
    Streaming,
}

/// What the user decided for one program.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppCfg {
    pub name: String,
    #[serde(default)]
    pub publisher: String,
    /// Most recent location first. Apps that update themselves change folder.
    pub paths: Vec<String>,
    pub out: bool,
    /// None: leave the decision to Windows.
    pub inn: Option<bool>,
    #[serde(default)]
    pub temp_until: Option<i64>,
    /// Apply the rules to helper programs in the same folder too.
    #[serde(default)]
    pub helpers: bool,
    #[serde(default)]
    pub gaming: bool,
    #[serde(default)]
    pub streaming: bool,
    #[serde(default)]
    pub last_seen: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sched {
    pub id: u32,
    /// Key of the app in `State::apps`.
    pub app: String,
    /// Minutes after midnight.
    pub from: u16,
    pub to: u16,
    /// Bit 0 is Monday.
    pub days: u8,
    pub on: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Proto {
    Any,
    Tcp,
    Udp,
    Both,
}

/// A rule the user wrote: any mix of program, port and address.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Custom {
    pub id: u32,
    pub name: String,
    /// Full path, or empty for every program.
    pub app: String,
    pub inbound: bool,
    pub allow: bool,
    pub proto: Proto,
    /// This PC's ports for incoming rules, the other side's for outgoing ones.
    pub ports: String,
    /// Addresses on the other side. Empty means anywhere.
    pub ips: String,
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NetCfg {
    pub name: String,
    pub profile: Profile,
    pub last_seen: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Decision {
    Undone,
    Kept,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GuardItem {
    /// Unique rule id used by Windows.
    pub id: String,
    pub name: String,
    pub app: String,
    pub inbound: bool,
    pub ports: String,
    /// An existing rule was changed to allow traffic, rather than a new one added.
    pub changed: bool,
    pub at: i64,
    pub decision: Option<Decision>,
}

/// Firewall settings found before NetHelmet changed them: domain, private, public.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct OrigPolicy {
    pub out_block: [bool; 3],
    pub block_in: [bool; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum EventKind {
    Connect { ip: String, port: u16, cc: String },
    BlockedOut { ip: String, port: u16, cc: String },
    BlockedIn { ip: String, port: u16, cc: String },
    RuleAdded { rule: String },
    Profile { to: Profile, net: Option<String> },
    TempStart { until: i64 },
    TempEnd,
    SchedStart,
    SchedEnd,
    Allowed,
    Blocked,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub at: i64,
    pub app: String,
    pub exe: String,
    pub kind: EventKind,
    #[serde(default)]
    pub times: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub apps: BTreeMap<String, AppCfg>,
    pub profile: Profile,
    pub scheds: Vec<Sched>,
    pub rules: Vec<Custom>,
    pub nets: BTreeMap<String, NetCfg>,
    pub unknown_public: bool,
    pub last_net: Option<String>,
    pub guard: Vec<GuardItem>,
    /// Rule id to fingerprint. Empty until the first scan.
    pub known_rules: BTreeMap<String, u64>,
    pub orig: Option<OrigPolicy>,
    pub notify: bool,
    /// Show the icon next to the clock.
    pub tray: bool,
    pub lang_ro: bool,
}

impl Default for State {
    fn default() -> Self {
        State {
            apps: BTreeMap::new(),
            profile: Profile::Home,
            scheds: vec![],
            rules: vec![],
            nets: BTreeMap::new(),
            unknown_public: false,
            last_net: None,
            guard: vec![],
            known_rules: BTreeMap::new(),
            orig: None,
            notify: true,
            tray: true,
            lang_ro: false,
        }
    }
}

/// The part of the state a user can save to a file and load back.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Backup {
    pub nethelmet_backup: u32,
    pub apps: BTreeMap<String, AppCfg>,
    pub scheds: Vec<Sched>,
    #[serde(default)]
    pub rules: Vec<Custom>,
    pub unknown_public: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    Rule,
    Temp,
    Schedule,
    Profile,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppView {
    pub key: String,
    pub name: String,
    pub publisher: String,
    pub path: String,
    pub out: bool,
    pub inn: bool,
    pub why: Why,
    pub out_rule: bool,
    /// The user's own choice for incoming traffic, if any.
    pub in_rule: Option<bool>,
    pub temp_until: Option<i64>,
    pub helpers: bool,
    pub gaming: bool,
    pub streaming: bool,
    pub active: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConnView {
    /// None for Windows components.
    pub key: Option<String>,
    pub app: String,
    pub exe: String,
    pub ip: String,
    pub port: u16,
    pub local_port: u16,
    pub inbound: bool,
    pub cc: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Issue {
    FirewallOff,
    Remote { key: String, name: String },
    Inbound { key: String, name: String },
    Guard { count: u32 },
    UnknownNet,
    Rdp,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NetView {
    pub id: String,
    pub name: String,
    pub profile: Profile,
    pub current: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Snapshot {
    pub version: String,
    pub now: i64,
    pub firewall_on: bool,
    pub profile: Profile,
    pub net: Option<String>,
    pub score: u32,
    pub issues: Vec<(u32, Issue)>,
    pub apps: Vec<AppView>,
    pub conns: Vec<ConnView>,
    pub events: Vec<Event>,
    pub guard: Vec<GuardItem>,
    pub nets: Vec<NetView>,
    pub scheds: Vec<Sched>,
    pub rules: Vec<Custom>,
    pub unknown_public: bool,
    pub notify: bool,
    pub tray: bool,
    pub problem: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Req {
    Snapshot,
    SetOut { key: String, on: bool },
    SetIn { key: String, on: bool },
    BlockAll { key: String },
    Temp { key: String, minutes: u32 },
    EndTemp { key: String },
    Helpers { key: String, on: bool },
    InMode { key: String, mode: Mode, on: bool },
    AddApp { path: String },
    RemoveApp { key: String },
    SetProfile(Profile),
    Guard { id: String, undo: bool },
    NetProfile { id: String, profile: Profile },
    ForgetNet { id: String },
    UnknownPublic(bool),
    PutSched(Sched),
    DelSched { id: u32 },
    PutRule(Custom),
    DelRule { id: u32 },
    FirewallOn,
    Notify(bool),
    Tray(bool),
    Lang { ro: bool },
    ClearTimeline,
    Export,
    Import(Backup),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Resp {
    Ok(Box<Snapshot>),
    Backup(Backup),
    Err(String),
}

/// The little that the icon next to the clock may know. Any signed-in user can read it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Status {
    pub version: String,
    pub firewall_on: bool,
    pub profile: Profile,
    pub pending: u32,
    pub tray: bool,
    pub ro: bool,
    pub notice: Option<Notice>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Notice {
    pub at: i64,
    pub app: String,
    pub count: u32,
}
