//! The Rules page: everything the user decided, and the editor for port and address rules.
use super::*;
use crate::{paths, ruletext};

fn blank() -> Custom {
    Custom { id: 0, name: String::new(), app: String::new(), inbound: true, allow: false, proto: Proto::Both, ports: String::new(), ips: String::new(), on: true }
}

/// Ready-made rules: title, explanation, rule.
fn templates(l: Lang) -> Vec<(&'static str, &'static str, Custom)> {
    let t = |name: &str, inbound, allow, proto, ports: &str, ips: &str| Custom { name: name.into(), inbound, allow, proto, ports: ports.into(), ips: ips.into(), ..blank() };
    let local = "LocalSubnet";
    let mut v = vec![
        (l.t("Minecraft server", "Server Minecraft"), l.t("Friends can join a server on this PC", "Prietenii pot intra pe serverul de pe acest PC"), true, true, Proto::Tcp, "25565", ""),
        (l.t("Minecraft Bedrock server", "Server Minecraft Bedrock"), l.t("The same, for phones and consoles", "La fel, pentru telefoane și console"), true, true, Proto::Udp, "19132", ""),
        (l.t("Website on this PC", "Site pe acest PC"), l.t("Open it from your own network", "Îl deschizi din rețeaua ta"), true, true, Proto::Tcp, "80,443,8080", local),
        (l.t("Remote Desktop at home", "Remote Desktop acasă"), l.t("Only from your own network", "Doar din rețeaua ta"), true, true, Proto::Both, "3389", local),
        (l.t("Block Remote Desktop", "Blochează Remote Desktop"), l.t("Nobody can take control from a distance", "Nimeni nu preia controlul de la distanță"), true, false, Proto::Both, "3389", ""),
        (l.t("Block file sharing", "Blochează partajarea de fișiere"), l.t("Others cannot open folders on this PC", "Alții nu pot deschide folderele de pe acest PC"), true, false, Proto::Tcp, "139,445", ""),
    ]
    .into_iter()
    .map(|(a, b, i, al, p, ports, ips)| (a, b, t(a, i, al, p, ports, ips)))
    .collect::<Vec<_>>();
    v.shrink_to_fit();
    v
}

/// What the rule does, in one sentence.
pub(super) fn sentence(c: &Custom, apps: &[AppView], l: Lang) -> String {
    let all = c.app.is_empty();
    let key = paths::key(&c.app);
    let who = if all { String::new() } else { apps.iter().find(|a| a.key == key).map_or(paths::stem(&c.app).to_string(), |a| a.name.clone()) };
    let mut s = match (c.inbound, c.allow, all) {
        (true, true, true) => l.t("Others can connect to this PC", "Alții se pot conecta la acest PC").to_string(),
        (true, false, true) => l.t("Nobody can connect to this PC", "Nimeni nu se poate conecta la acest PC").into(),
        (false, true, true) => l.t("Every program can go online", "Orice program are acces la net").into(),
        (false, false, true) => l.t("No program can go online", "Niciun program nu are acces la net").into(),
        (true, true, _) => format!("{} {who}", l.t("Others can connect to", "Alții se pot conecta la")),
        (true, false, _) => format!("{} {who}", l.t("Nobody can connect to", "Nimeni nu se poate conecta la")),
        (false, true, _) => format!("{who} {}", l.t("can go online", "are acces la net")),
        (false, false, _) => format!("{who} {}", l.t("cannot go online", "nu are acces la net")),
    };
    let p = ruletext::ports(&c.ports).unwrap_or_default();
    let proto = match c.proto {
        Proto::Tcp => " (TCP)",
        Proto::Udp => " (UDP)",
        _ => "",
    };
    if !p.is_empty() {
        let many = p.contains([',', '-']);
        s += &format!(" {} {}{proto}", if many { l.t("on ports", "pe porturile") } else { l.t("on port", "pe portul") }, p.replace(',', ", "));
    } else {
        s += proto;
    }
    let ip = ruletext::addresses(&c.ips).unwrap_or_default();
    if ip == "LocalSubnet" {
        s += l.t(", only within your own network", ", doar în rețeaua ta");
    } else if !ip.is_empty() {
        s += &format!(", {} {}", if c.inbound { l.t("from", "de la") } else { l.t("to", "către") }, ip.replace(',', ", "));
    }
    s + "."
}

/// True when the rule is switched on and made for this app.
pub(super) fn about(c: &Custom, a: &AppView) -> bool {
    c.on && !c.app.is_empty() && paths::key(&c.app) == a.key
}

/// A short label for the Apps page when rules change what the switch says.
fn short_note(rules: &[Custom], a: &AppView, inbound: bool, l: Lang) -> Option<String> {
    let on = if inbound { a.inn } else { a.out };
    // A block always wins, so an allow rule matters only where nothing blocks the app outright.
    if !on && (!inbound || a.in_rule == Some(false) || matches!(a.why, Why::Profile | Why::Schedule)) {
        return None;
    }
    let v: Vec<&Custom> = rules.iter().filter(|c| about(c, a) && c.inbound == inbound && c.allow != on).collect();
    let c = v.first()?;
    if let Some(c) = v.iter().find(|c| c.ports.is_empty() && c.ips.is_empty() && matches!(c.proto, Proto::Any | Proto::Both)) {
        return Some(if c.allow { l.t("Allowed by rule", "Permis de regulă") } else { l.t("Blocked by rule", "Blocat de regulă") }.into());
    }
    if v.len() == 1 && !c.ports.is_empty() && c.ips.is_empty() && !c.ports.contains([',', '-']) {
        return Some(format!("{}: {}", if c.allow { l.t("Allowed", "Permis") } else { l.t("Blocked", "Blocat") }, c.ports));
    }
    Some(if c.allow { l.t("Partly allowed", "Permis parțial") } else { l.t("Partly blocked", "Blocat parțial") }.into())
}

fn tag(ui: &Ui, r: Rect, allow: bool, on: bool, l: Lang) {
    let c = if !on { GREY } else if allow { ACCENT } else { WARN };
    ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0, c), StrokeKind::Inside);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, if allow { l.t("Allow", "Permite") } else { l.t("Block", "Blochează") }, bold(13.5), c);
}

impl App {
    pub(super) fn rules(&mut self, ui: &mut Ui) {
        let l = self.l;
        ui.horizontal(|ui| {
            ui.set_height(46.0);
            text(ui, l.t("Rules", "Reguli"), head(30.0), TEXT);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, l.t("Add rule", "Adaugă regulă"), Kind::Primary, vec2(0.0, 44.0), !self.busy).clicked() {
                    self.rule = Some(blank());
                }
            });
        });
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let w = ui.available_width();
            let side = 340.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.allocate_ui_with_layout(vec2(w - side - 16.0, 10.0), Layout::top_down(Align::Min), |ui| {
                    self.own_rules(ui);
                    ui.add_space(8.0);
                    self.app_rules(ui);
                });
                ui.allocate_ui_with_layout(vec2(side, 10.0), Layout::top_down(Align::Min), |ui| {
                    card(ui, Margin::same(20), |ui| {
                        text(ui, l.t("Ready-made rules", "Reguli gata făcute"), bold(18.0), TEXT);
                        text(ui, l.t("You can change them before saving.", "Le poți modifica înainte de salvare."), body(15.5), SOFT);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add_space(8.0);
                        for (name, why, c) in templates(l) {
                            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::click());
                            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
                            if resp.hovered() || resp.has_focus() {
                                ui.painter().rect_filled(r.expand2(vec2(10.0, 0.0)), 8.0, PICK);
                            }
                            ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, LINE));
                            line(ui, Rect::from_min_size(r.min + vec2(0.0, 9.0), vec2(r.width(), 22.0)), name, medium(15.5), TEXT, false);
                            line(ui, Rect::from_min_size(r.min + vec2(0.0, 31.0), vec2(r.width(), 20.0)), why, body(13.5), DIM, false);
                            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                self.rule = Some(c);
                            }
                        }
                    });
                });
            });
        });
    }

    pub(super) fn rule_note(&self, a: &AppView, inbound: bool) -> Option<String> {
        if inbound && self.snap.profile == Profile::Public {
            return None;
        }
        short_note(&self.snap.rules, a, inbound, self.l)
    }

    fn own_rules(&mut self, ui: &mut Ui) {
        let l = self.l;
        card(ui, Margin::same(20), |ui| {
            text(ui, l.t("Ports and addresses", "Porturi și adrese"), bold(18.0), TEXT);
            let rules = self.snap.rules.clone();
            if rules.is_empty() {
                text(ui, l.t("No rules yet. Press Add rule or start from a ready-made one.", "Nicio regulă încă. Apasă Adaugă regulă sau pornește de la una gata făcută."), body(15.5), SOFT);
                return;
            }
            if self.snap.profile == Profile::Public && rules.iter().any(|c| c.on && c.allow && c.inbound) {
                text(ui, l.t("The Public profile refuses all incoming connections, so rules that let others connect are paused.", "Profilul Public refuză toate conexiunile primite, deci regulile care permit altora să se conecteze sunt în pauză."), body(15.5), WARN);
            }
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            for c in rules {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
                let hit = r.with_max_x(r.right() - 54.0);
                let resp = ui.interact(hit, ui.scope_id().with(("rule", c.id)), Sense::click());
                resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{} {}", l.t("Edit", "Modifică"), c.name)));
                if resp.hovered() || resp.has_focus() {
                    ui.painter().rect_filled(hit.expand2(vec2(10.0, 0.0)), 8.0, PICK);
                }
                ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, LINE));
                tag(ui, Rect::from_min_size(pos2(r.left(), r.center().y - 14.0), vec2(84.0, 28.0)), c.allow, c.on, l);
                let t = hit.with_min_x(r.left() + 98.0);
                let say = sentence(&c, &self.snap.apps, l);
                line(ui, Rect::from_min_size(t.min + vec2(0.0, 11.0), vec2(t.width() - 8.0, 22.0)), &c.name, medium(15.5), if c.on { TEXT } else { DIM }, false);
                line(ui, Rect::from_min_size(t.min + vec2(0.0, 33.0), vec2(t.width() - 8.0, 20.0)), &say, body(13.5), DIM, false);
                let sw = Rect::from_min_max(pos2(r.right() - 38.0, r.top()), r.max);
                if switch(ui, sw, ui.scope_id().with(("on", c.id)), c.on, !self.busy, GREY, &c.name).clicked() {
                    self.ask(Req::PutRule(Custom { on: !c.on, ..c.clone() }));
                }
                if resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(say).clicked() {
                    self.rule = Some(c);
                }
            }
        });
    }

    fn app_rules(&mut self, ui: &mut Ui) {
        let l = self.l;
        let v: Vec<(String, String, String)> = self
            .snap
            .apps
            .iter()
            .filter_map(|a| {
                let mut s = vec![];
                if !a.out_rule {
                    s.push(l.t("Internet blocked", "Net blocat"));
                }
                match a.in_rule {
                    Some(true) => s.push(l.t("Incoming allowed", "Conexiuni primite permise")),
                    Some(false) => s.push(l.t("Incoming blocked", "Conexiuni primite blocate")),
                    None => {}
                }
                (!s.is_empty()).then(|| (a.key.clone(), a.name.clone(), s.join(", ")))
            })
            .collect();
        card(ui, Margin::same(20), |ui| {
            text(ui, l.t("Apps", "Aplicații"), bold(18.0), TEXT);
            if v.is_empty() {
                text(ui, l.t("No app is blocked completely. Use the switches in Apps.", "Nicio aplicație blocată complet. Folosește comutatoarele din Aplicații."), body(15.5), SOFT);
            }
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            for (key, name, s) in v {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
                resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{name}, {s}")));
                if resp.hovered() || resp.has_focus() {
                    ui.painter().rect_filled(r.expand2(vec2(10.0, 0.0)), 8.0, PICK);
                }
                ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, LINE));
                let m = r.left() + r.width() * 0.45;
                line(ui, r.with_max_x(m - 10.0), &name, medium(15.5), TEXT, false);
                line(ui, r.with_min_x(m), &s, body(15.5), SOFT, true);
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.sel = Some(key);
                    self.filter = Filter::All;
                    self.find.clear();
                    self.page = Page::Apps;
                }
            }
        });
    }

    pub(super) fn rule_editor(&mut self, ctx: &Context) {
        let Some(mut c) = self.rule.take() else { return };
        let l = self.l;
        let mut keep = true;
        let r = Modal::new(Id::unique("rule")).frame(Frame::new().fill(CARD).stroke(Stroke::new(1.0, EDGE)).corner_radius(14).inner_margin(Margin::symmetric(24, 16))).show(ctx, |ui| {
            ui.set_width(640.0);
            text(ui, if c.id == 0 { l.t("New rule", "Regulă nouă") } else { l.t("Edit rule", "Modifică regula") }, head(24.0), TEXT);
            let label = |ui: &mut Ui, s: &str| {
                text(ui, s, medium(14.5), SOFT);
            };
            let field = |ui: &mut Ui, v: &mut String, hint: &str, bad: bool, name: &str| {
                ui.scope(|ui| {
                    if bad {
                        let w = &mut ui.visuals_mut().widgets;
                        w.inactive.bg_stroke = Stroke::new(1.5, WARN);
                        w.hovered.bg_stroke = Stroke::new(1.5, WARN);
                        ui.visuals_mut().selection.stroke = Stroke::new(2.0, WARN);
                    } else {
                        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, EDGE);
                    }
                    let r = ui.add(TextEdit::singleline(v).hint_text(RichText::new(hint).color(DIM)).char_limit(400).margin(Margin::symmetric(12, 10)).background_color(BG).desired_width(ui.available_width()));
                    r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, name));
                });
            };
            ui.columns(2, |col| {
                let ui = &mut col[0];
                label(ui, l.t("Action", "Acțiune"));
                if let Some(v) = segments(ui, Some(c.allow), &[(false, l.t("Block", "Blochează")), (true, l.t("Allow", "Permite"))], 36.0, 18.0, Some(false)) {
                    c.allow = v;
                }
                let ui = &mut col[1];
                label(ui, l.t("Direction", "Direcție"));
                if let Some(v) = segments(ui, Some(c.inbound), &[(true, l.t("Incoming", "Primește")), (false, l.t("Outgoing", "Trimite"))], 36.0, 18.0, None) {
                    c.inbound = v;
                }
            });
            label(ui, l.t("Program", "Program"));
            ui.horizontal(|ui| {
                let every = l.t("Every program", "Orice program");
                let shown = if c.app.is_empty() { every.to_string() } else { self.snap.apps.iter().find(|a| a.path.eq_ignore_ascii_case(&c.app)).map_or(paths::stem(&c.app).to_string(), |a| a.name.clone()) };
                let choose = l.t("Choose file", "Alege fișier");
                ComboBox::from_id_salt("rapp").width(ui.available_width() - 132.0).height(300.0).selected_text(shown).show_ui(ui, |ui| {
                    ui.selectable_value(&mut c.app, String::new(), every);
                    for a in &self.snap.apps {
                        ui.selectable_value(&mut c.app, a.path.clone(), &a.name);
                    }
                });
                if button(ui, choose, Kind::Ghost, vec2(124.0, 38.0), true).clicked() {
                    #[cfg(windows)]
                    if let Some(p) = rfd::FileDialog::new().add_filter(l.t("Programs", "Programe"), &["exe"]).pick_file() {
                        c.app = p.to_string_lossy().into_owned();
                    }
                }
            });
            let (bad_p, bad_i) = (ruletext::ports(&c.ports).is_none(), ruletext::addresses(&c.ips).is_none());
            ui.columns(2, |col| {
                let ui = &mut col[0];
                let s = if c.inbound { l.t("Ports on this PC", "Porturi pe acest PC") } else { l.t("Ports on the other side", "Porturi la destinație") };
                label(ui, s);
                field(ui, &mut c.ports, l.t("All ports", "Toate porturile"), bad_p, s);
                let ui = &mut col[1];
                label(ui, l.t("Protocol", "Protocol"));
                let now = if c.proto == Proto::Any { Proto::Both } else { c.proto };
                if let Some(v) = segments(ui, Some(now), &[(Proto::Both, l.t("Both", "Ambele")), (Proto::Tcp, "TCP"), (Proto::Udp, "UDP")], 36.0, 16.0, None) {
                    c.proto = v;
                }
            });
            text(ui, if bad_p { l.t("Use numbers from 1 to 65535, for example 80, 443 or 5000-5010.", "Folosește numere de la 1 la 65535, de exemplu 80, 443 sau 5000-5010.") } else { l.t("For example 80, 443 or 5000-5010.", "De exemplu 80, 443 sau 5000-5010.") }, body(13.5), if bad_p { WARN } else { DIM });
            let s = l.t("Addresses on the other side", "Adrese la celălalt capăt");
            label(ui, s);
            ui.horizontal(|ui| {
                let w = ui.available_width() - if l.0 { 158.0 } else { 146.0 };
                ui.allocate_ui(vec2(w, 40.0), |ui| field(ui, &mut c.ips, l.t("Any address", "Orice adresă"), bad_i, s));
                let on = c.ips.trim().eq_ignore_ascii_case("localsubnet");
                if chip(ui, l.t("My network only", "Doar rețeaua mea"), on) {
                    c.ips = if on { String::new() } else { "LocalSubnet".into() };
                }
            });
            text(ui, if bad_i { l.t("Use IP addresses, not website names. For example 203.0.113.7 or 192.168.1.0/24.", "Folosește adrese IP, nu nume de site-uri. De exemplu 203.0.113.7 sau 192.168.1.0/24.") } else { l.t("For example 203.0.113.7 or 192.168.1.0/24.", "De exemplu 203.0.113.7 sau 192.168.1.0/24.") }, body(13.5), if bad_i { WARN } else { DIM });
            let s = l.t("Name", "Nume");
            label(ui, s);
            field(ui, &mut c.name, l.t("Optional", "Opțional"), false, s);
            ui.add_space(4.0);
            let check = ruletext::clean(c.clone());
            let (say, color) = match &check {
                Ok(c) if ruletext::breaks_network(c) => (l.t("Careful: most websites and programs will stop working with this rule.", "Atenție: cele mai multe site-uri și programe nu vor mai merge cu această regulă.").to_string(), WARN),
                Ok(c) => (sentence(c, &self.snap.apps, l), TEXT),
                Err(_) if bad_p || bad_i => (String::new(), DIM),
                Err(e) => (explain::error(e, l), SOFT),
            };
            // A fixed height, so the buttons stay in place while typing.
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
            ui.painter().galley(r.min, ui.painter().layout(say, medium(15.5), color, r.width()), color);
            ui.horizontal(|ui| {
                if c.id != 0 && button(ui, l.t("Delete", "Șterge"), Kind::Plain, vec2(0.0, 44.0), true).clicked() {
                    self.ask(Req::DelRule { id: c.id });
                    keep = false;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, l.t("Save", "Salvează"), Kind::Primary, vec2(100.0, 44.0), check.is_ok()).clicked() {
                        if let Ok(c) = check {
                            self.ask(Req::PutRule(c));
                            self.page = Page::Rules;
                        }
                        keep = false;
                    }
                    if button(ui, l.t("Cancel", "Renunță"), Kind::Ghost, vec2(90.0, 44.0), true).clicked() {
                        keep = false;
                    }
                });
            });
        });
        if keep && !r.should_close() {
            self.rule = Some(c);
        }
    }

    pub(super) fn new_rule(&mut self) {
        self.page = Page::Rules;
        self.rule = Some(blank());
    }

    #[cfg(not(windows))]
    pub(super) fn show_rule(&mut self) {
        self.rule = templates(self.l).into_iter().next().map(|t| t.2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_port_rule_shows_in_apps() {
        let l = Lang(false);
        let a = AppView { key: paths::key(r"C:\x\Fire.exe"), name: "Firefox".into(), publisher: String::new(), path: r"C:\x\Fire.exe".into(), out: true, inn: false, why: Why::Rule, out_rule: true, in_rule: None, temp_until: None, helpers: false, gaming: false, streaming: false, active: 0 };
        let c = Custom { app: a.path.clone(), inbound: false, ports: "443".into(), ..blank() };
        let n = |c: &Custom, a: &AppView, i| short_note(std::slice::from_ref(c), a, i, l);
        assert_eq!(n(&c, &a, false).as_deref(), Some("Blocked: 443"));
        assert_eq!(sentence(&c, std::slice::from_ref(&a), l), "Firefox cannot go online on port 443.");
        assert_eq!(n(&c, &a, true), None);
        assert_eq!(n(&Custom { ports: "80,443".into(), ..c.clone() }, &a, false).as_deref(), Some("Partly blocked"));
        assert_eq!(n(&Custom { ports: String::new(), ..c.clone() }, &a, false).as_deref(), Some("Blocked by rule"));
        assert_eq!(n(&Custom { on: false, ..c.clone() }, &a, false), None);
        assert_eq!(n(&Custom { inbound: true, allow: true, ..c.clone() }, &a, true).as_deref(), Some("Allowed: 443"));
        assert_eq!(n(&c, &AppView { out: false, ..a.clone() }, false), None);
    }

    #[test]
    fn templates_are_valid_and_explained() {
        for l in [Lang(false), Lang(true)] {
            for (n, _, c) in templates(l) {
                assert!(ruletext::clean(c).is_ok(), "{n}");
            }
        }
        let c = Custom { ports: "25565".into(), allow: true, proto: Proto::Tcp, ..blank() };
        assert_eq!(sentence(&c, &[], Lang(false)), "Others can connect to this PC on port 25565 (TCP).");
        let c = Custom { app: r"C:\x\Game.exe".into(), inbound: false, ips: "1.2.3.4".into(), ..blank() };
        assert_eq!(sentence(&c, &[], Lang(true)), "Game nu are acces la net, către 1.2.3.4.");
    }
}
