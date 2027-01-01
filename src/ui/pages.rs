//! The pages of the main window.
use super::*;
use crate::model::Event;
use crate::paths;

fn hhmm(m: u16) -> String {
    format!("{:02}:{:02}", m / 60, m % 60)
}

fn th(ui: &Ui, r: Rect, s: &str, right: bool) {
    line(ui, r, s, medium(13.5), DIM, right);
}

/// Where the columns of the app list begin. A narrow list drops the last one.
fn columns(w: f32) -> [f32; 3] {
    if w < 500.0 { [0.38, 0.68, 1.0] } else { [0.40, 0.67, 0.90] }
}

fn cut(r: Rect, a: f32, b: f32) -> Rect {
    Rect::from_min_max(pos2(r.left() + r.width() * a, r.top()), pos2(r.left() + r.width() * b - 8.0, r.bottom()))
}

impl App {
    fn colour(&self, e: &Event) -> (&'static str, Color32) {
        let l = self.l;
        match e.kind {
            EventKind::Connect { .. } | EventKind::Allowed => (l.t("Allowed", "Permis"), SOFT),
            EventKind::BlockedOut { .. } | EventKind::BlockedIn { .. } | EventKind::Blocked => (l.t("Blocked", "Blocat"), WARN),
            EventKind::RuleAdded { .. } => (l.t("Rule guard", "Paznic"), ACCENT),
            EventKind::Profile { .. } => (l.t("Profile", "Profil"), ACCENT),
            EventKind::TempStart { .. } | EventKind::TempEnd => (l.t("Temporary", "Temporar"), ACCENT),
            EventKind::SchedStart | EventKind::SchedEnd => (l.t("Schedule", "Program orar"), ACCENT),
        }
    }

    fn event_row(&self, ui: &mut Ui, e: &Event, first: bool) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
        if !first {
            ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, LINE));
        }
        let (s, c) = self.colour(e);
        line(ui, cut(r, 0.0, 0.07), &explain::clock(e.at), body(15.5), SOFT, false);
        line(ui, cut(r, 0.07, 0.26), &e.app, medium(15.5), TEXT, false);
        let say = explain::event(e, self.l);
        let mid = cut(r, 0.26, 0.87);
        line(ui, mid, &say, body(15.5), TEXT, false);
        let tip = match &e.kind {
            EventKind::Connect { ip, port, .. } | EventKind::BlockedOut { ip, port, .. } | EventKind::BlockedIn { ip, port, .. } => format!("{say}\n{ip}, port {port}\n{}", e.exe),
            _ => say,
        };
        ui.interact(mid, ui.scope_id().with(("ev", e.at, r.top() as i32)), Sense::hover()).on_hover_text(tip);
        line(ui, cut(r, 0.87, 1.0).with_max_x(r.right()), s, bold(15.0), c, true);
    }

    pub(super) fn overview(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let w = ui.available_width();
            if w < 840.0 {
                self.score(ui);
                ui.add_space(6.0);
                self.fixes(ui);
            } else {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui(vec2((w * 0.28).clamp(250.0, 360.0), 10.0), |ui| ui.vertical(|ui| self.score(ui)));
                    ui.add_space(12.0);
                    ui.vertical(|ui| self.fixes(ui));
                });
            }
        });
    }

    fn score(&self, ui: &mut Ui) {
        let l = self.l;
        card(ui, Margin::same(22), |ui| {
            let s = self.snap.score;
            let c = if s < 70 { WARN } else { ACCENT };
            text(ui, l.t("Safety score", "Scor de siguranță"), bold(16.5), TEXT);
            ui.horizontal(|ui| {
                let g = ui.painter().layout_no_wrap(s.to_string(), head(84.0), c);
                let (r, _) = ui.allocate_exact_size(vec2(g.size().x, 78.0), Sense::hover());
                ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, c);
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.add_space(8.0);
                    text(ui, "/ 100", body(19.0), DIM);
                });
            });
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
            ui.painter().rect_filled(r, 4.0, RAISE);
            ui.painter().rect_filled(r.with_max_x(r.left() + r.width() * s as f32 / 100.0), 4.0, c);
            ui.add_space(4.0);
            text(ui, if s < 70 { l.t("Needs attention", "Necesită atenție") } else if s < 90 { l.t("Good, with a few gaps", "Bine, cu câteva goluri") } else { l.t("Well protected", "Bine protejat") }, bold(16.0), TEXT);
            text(ui, l.t("Higher is safer. Each fix adds points.", "Mai mare înseamnă mai sigur. Fiecare remediere adaugă puncte."), body(15.5), SOFT);
        });
    }

    fn fixes(&mut self, ui: &mut Ui) {
        let l = self.l;
        text(ui, l.t("What to fix", "Ce poți remedia"), bold(16.5), TEXT);
        card(ui, Margin::symmetric(20, 4), |ui| {
            if self.snap.issues.is_empty() {
                ui.add_space(14.0);
                text(ui, l.t("Nothing to fix. Your PC is well protected.", "Nimic de remediat. PC-ul tău este bine protejat."), body(15.5), SOFT);
                ui.add_space(14.0);
            }
            for (n, (pts, i)) in self.snap.issues.clone().into_iter().enumerate() {
                self.issue(ui, n, pts, i);
            }
        });
    }

    /// Title, reason, button text and what the button does.
    fn issue_text(&self, i: &Issue) -> (String, &'static str, &'static str, Option<Req>) {
        let l = self.l;
        let fix = l.t("Fix", "Remediază");
        match i {
            Issue::FirewallOff => (l.t("Windows Firewall is off", "Windows Firewall este oprit").to_string(), l.t("None of your rules work until it is on.", "Nicio regulă nu funcționează până nu îl pornești."), l.t("Turn on", "Pornește"), Some(Req::FirewallOn)),
            Issue::Remote { key, name } => (format!("{name} {}", l.t("can go online at any time", "are oricând acces la net")), l.t("Remote control apps are safer when allowed only as needed.", "Aplicațiile de control la distanță sunt mai sigure pornite la nevoie."), fix, Some(Req::BlockAll { key: key.clone() })),
            Issue::Inbound { key, name } => (format!("{name} {}", l.t("accepts incoming connections", "primește conexiuni")), l.t("Other computers can reach this app. Turn it off if you do not need it.", "Alte calculatoare pot ajunge la ea. Oprește dacă nu ai nevoie."), fix, Some(Req::SetIn { key: key.clone(), on: false })),
            Issue::Guard { count } => (format!("{} {count}", l.t("New rules were added without you:", "Reguli apărute fără tine:")), l.t("Check what programs changed in your firewall.", "Vezi ce au schimbat programele în firewall."), l.t("Review", "Verifică"), None),
            Issue::UnknownNet => (l.t("Unknown Wi-Fi does not switch to Public", "Wi-Fi-ul necunoscut nu trece pe Public").to_string(), l.t("Switch automatically in cafes, hotels and airports.", "Comută automat în cafenele, hoteluri și aeroporturi."), fix, Some(Req::UnknownPublic(true))),
            Issue::Rdp => (l.t("Remote Desktop is on", "Remote Desktop este pornit").to_string(), l.t("Turn it off in Windows if you do not use it.", "Oprește-l din Windows dacă nu îl folosești."), l.t("Open", "Deschide"), None),
        }
    }

    fn issue_act(&mut self, i: &Issue, req: Option<Req>) {
        match (req, i) {
            (Some(q), _) => self.ask(q),
            (None, Issue::Guard { .. }) => self.page = Page::Guard,
            _ => {
                #[cfg(windows)]
                let _ = std::process::Command::new(crate::win::system_tool("control.exe")).args(["sysdm.cpl,,5"]).spawn();
            }
        }
    }

    /// A fix on the Live page: the title may take two lines, the reason is a tip.
    pub(super) fn issue_card(&mut self, ui: &mut Ui, r: Rect, n: usize, i: Issue) {
        let (title, why, act, req) = self.issue_text(&i);
        let bw = if self.l.0 { 108.0 } else { 92.0 };
        let b = Rect::from_center_size(pos2(r.right() - 18.0 - bw / 2.0, r.center().y), vec2(bw, 44.0));
        let t = Rect::from_min_max(pos2(r.left() + 20.0, r.top()), pos2(b.left() - 14.0, r.bottom()));
        let mut j = text::LayoutJob::simple(title, bold(16.5), TEXT, t.width());
        j.wrap.max_rows = 2;
        let g = ui.painter().layout_job(j);
        ui.painter().galley(pos2(t.left(), t.center().y - g.size().y / 2.0), g, TEXT);
        ui.interact(t, ui.scope_id().with(("tip", n)), Sense::hover()).on_hover_text(why);
        if button(&mut ui.new_child(UiBuilder::new().max_rect(b).id_salt(("go", n))), act, Kind::Primary, b.size(), !self.busy).clicked() {
            self.issue_act(&i, req);
        }
    }

    pub(super) fn issue(&mut self, ui: &mut Ui, n: usize, pts: u32, i: Issue) {
        let l = self.l;
        let (title, why, act, req) = self.issue_text(&i);
        let bw = if l.0 { 118.0 } else { 104.0 };
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 68.0), Sense::hover());
        if n > 0 {
            ui.painter().hline(r.x_range(), r.top() - 4.0, Stroke::new(1.0, LINE));
        }
        let t = r.with_max_x(r.right() - bw - 64.0);
        line(ui, Rect::from_min_size(t.min + vec2(0.0, 11.0), vec2(t.width(), 22.0)), &title, bold(15.5), TEXT, false);
        let sub = Rect::from_min_size(t.min + vec2(0.0, 33.0), vec2(t.width(), 22.0));
        line(ui, sub, why, body(15.0), SOFT, false);
        ui.interact(t, ui.scope_id().with(("issue", n)), Sense::hover()).on_hover_text(why);
        line(ui, Rect::from_min_max(pos2(r.right() - bw - 56.0, r.top()), pos2(r.right() - bw - 16.0, r.bottom())), &format!("+{pts}"), bold(15.5), WARN, true);
        let b = Rect::from_center_size(pos2(r.right() - bw / 2.0, r.center().y), vec2(bw, 42.0));
        let hit = button(&mut ui.new_child(UiBuilder::new().max_rect(b).id_salt(n)), act, Kind::Primary, b.size(), !self.busy).clicked();
        if hit {
            self.issue_act(&i, req);
        }
    }

    pub(super) fn app_icon(&mut self, ui: &Ui, r: Rect, path: &str, name: &str) {
        ui.painter().rect_filled(r, 8.0, RAISE);
        match self.icon(ui.ctx(), path) {
            Some(t) => {
                ui.painter().image(t, r.shrink(r.width() * 0.14), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                let c: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
                ui.painter().text(r.center(), Align2::CENTER_CENTER, c, bold(r.width() * 0.5), TEXT);
            }
        }
    }

    pub(super) fn apps(&mut self, ui: &mut Ui) {
        let l = self.l;
        let full = ui.available_rect_before_wrap();
        let dw = (full.width() * 0.34).clamp(290.0, 380.0);
        let left = full.with_max_x(full.right() - dw - 20.0);
        ui.scope_builder(UiBuilder::new().max_rect(left), |ui| {
            let chips = [(Filter::All, l.t("All", "Toate")), (Filter::Allowed, l.t("Allowed", "Permise")), (Filter::Blocked, l.t("Blocked", "Blocate"))];
            let narrow = left.width() < 560.0;
            let hint = RichText::new(l.t("Search apps", "Caută aplicație")).color(DIM);
            if narrow {
                ui.add_sized([ui.available_width(), 42.0], TextEdit::singleline(&mut self.find).hint_text(hint.clone()).margin(Margin::symmetric(14, 11)));
            }
            ui.horizontal(|ui| {
                if !narrow {
                    ui.add_sized([ui.available_width() - 345.0, 42.0], TextEdit::singleline(&mut self.find).hint_text(hint).margin(Margin::symmetric(14, 11)));
                }
                for (f, s) in chips {
                    if chip(ui, s, self.filter == f) {
                        self.filter = f;
                    }
                }
                if button(ui, l.t("Add app", "Adaugă"), Kind::Ghost, vec2(0.0, 42.0), !self.busy).clicked() {
                    self.add_program();
                }
            });
            let q = self.find.trim().to_lowercase();
            let rows: Vec<AppView> = self
                .snap
                .apps
                .iter()
                .filter(|a| (q.is_empty() || a.name.to_lowercase().contains(&q) || a.path.to_lowercase().contains(&q)) && match self.filter {
                    Filter::All => true,
                    Filter::Allowed => a.out,
                    Filter::Blocked => !a.out || self.rule_note(a, false).is_some(),
                })
                .cloned()
                .collect();
            let area = ui.available_rect_before_wrap();
            let h = (rows.len().max(1) as f32 * 56.0 + 42.0).min(area.height());
            let box_ = Rect::from_min_size(area.min, vec2(area.width(), h));
            ui.painter().rect_filled(box_, 12.0, CARD);
            let hr = Rect::from_min_size(box_.min, vec2(box_.width(), 40.0)).shrink2(vec2(18.0, 0.0));
            let [x1, x2, x3] = columns(hr.width());
            th(ui, cut(hr, 0.0, x1), l.t("App", "Aplicație"), false);
            th(ui, cut(hr, x1, x2), l.t("Outgoing", "Iese pe net"), false);
            th(ui, cut(hr, x2, x3), l.t("Incoming", "Primește"), false);
            if x3 < 1.0 {
                th(ui, cut(hr, x3, 1.0).with_max_x(hr.right()), l.t("Active", "Active"), true);
            }
            let list = box_.with_min_y(box_.top() + 41.0);
            ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if rows.is_empty() {
                    line(ui, list.shrink2(vec2(18.0, 0.0)), l.t("No apps found. Change the filter or search.", "Nicio aplicație găsită. Schimbă filtrul sau căutarea."), body(15.5), SOFT, false);
                }
                ScrollArea::vertical().auto_shrink(false).show_rows(ui, 56.0, rows.len(), |ui, range| {
                    for a in &rows[range] {
                        self.app_row(ui, a);
                    }
                });
            });
        });
        let det = Rect::from_min_max(pos2(full.right() - dw, full.top()), full.max);
        if let Some(a) = self.sel.as_ref().and_then(|k| self.snap.apps.iter().find(|a| &a.key == k)).cloned() {
            ui.scope_builder(UiBuilder::new().max_rect(det), |ui| {
                ScrollArea::vertical().id_salt("details").auto_shrink([false, false]).show(ui, |ui| self.details(ui, &a));
            });
        }
    }

    fn app_row(&mut self, ui: &mut Ui, a: &AppView) {
        let l = self.l;
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
        resp.widget_info(|| WidgetInfo::selected(Role::Button, true, self.sel.as_ref() == Some(&a.key), &a.name));
        if self.sel.as_ref() == Some(&a.key) {
            ui.painter().rect_filled(r, 0.0, PICK);
        } else if resp.hovered() {
            ui.painter().rect_filled(r, 0.0, PICK.gamma_multiply(0.5));
        }
        ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, LINE));
        if resp.clicked() {
            self.sel = Some(a.key.clone());
        }
        let c = r.shrink2(vec2(18.0, 0.0));
        let ic = Rect::from_center_size(pos2(c.left() + 16.0, c.center().y), vec2(32.0, 32.0));
        self.app_icon(ui, ic, &a.path, &a.name);
        let [x1, x2, x3] = columns(c.width());
        line(ui, cut(c, 0.0, x1).with_min_x(ic.right() + 12.0), &a.name, medium(15.5), TEXT, false);
        let held = matches!(a.why, Why::Profile | Why::Schedule);
        let why = match a.why {
            Why::Profile => l.t("Decided by the current profile", "Decis de profilul curent"),
            Why::Schedule => l.t("Blocked by its schedule", "Blocată de programul orar"),
            _ => "",
        };
        let o = cut(c, x1, x2);
        let s = match (a.out, a.temp_until) {
            (true, Some(t)) => format!("{} {}", l.t("Until", "Până la"), explain::clock(t)),
            (true, None) => l.t("Allowed", "Permis").into(),
            (false, _) if a.why == Why::Schedule => l.t("Scheduled", "Program").into(),
            _ => l.t("Blocked", "Blocat").into(),
        };
        let sw = switch(ui, o.with_max_x(o.left() + 38.0), ui.scope_id().with(("out", &a.key)), a.out, !held && !self.busy, WARN, &format!("{}: {}", a.name, l.t("Outgoing", "Iese pe net")));
        if sw.clicked() {
            self.ask(if a.temp_until.is_some() && a.out { Req::EndTemp { key: a.key.clone() } } else { Req::SetOut { key: a.key.clone(), on: !a.out } });
        }
        if held {
            sw.on_hover_text(why);
        }
        let note = self.rule_note(a, false).filter(|_| a.temp_until.is_none());
        line(ui, o.with_min_x(o.left() + 47.0), note.as_ref().unwrap_or(&s), body(15.5), if a.out && note.is_none() { TEXT } else { WARN }, false);
        let n = cut(c, x2, x3);
        let public = self.snap.profile == Profile::Public;
        let sw = switch(ui, n.with_max_x(n.left() + 38.0), ui.scope_id().with(("in", &a.key)), a.inn, !held && !public && !self.busy, GREY, &format!("{}: {}", a.name, l.t("Incoming", "Primește")));
        if sw.clicked() {
            self.ask(Req::SetIn { key: a.key.clone(), on: !a.inn });
        }
        if held || public {
            sw.on_hover_text(if public { l.t("Off in the Public profile", "Oprit în profilul Public") } else { why });
        }
        let note = self.rule_note(a, true);
        let c_in = if note.is_some() { if a.inn { WARN } else { ACCENT } } else if a.inn { TEXT } else { SOFT };
        line(ui, n.with_min_x(n.left() + 47.0), note.as_deref().unwrap_or(if a.inn { l.t("Allowed", "Permis") } else { l.t("Blocked", "Blocat") }), body(15.5), c_in, false);
        if x3 < 1.0 {
            line(ui, cut(c, x3, 1.0).with_max_x(c.right()), &a.active.to_string(), body(15.5), if a.active > 0 { TEXT } else { DIM }, true);
        }
    }

    fn details(&mut self, ui: &mut Ui, a: &AppView) {
        let l = self.l;
        let held = matches!(a.why, Why::Profile | Why::Schedule);
        card(ui, Margin::same(20), |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
                self.app_icon(ui, r, &a.path, &a.name);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add(Label::new(RichText::new(&a.name).font(head(22.0))).truncate());
                    if !a.publisher.is_empty() {
                        ui.add(Label::new(RichText::new(&a.publisher).font(body(14.0)).color(DIM)).truncate());
                    }
                });
            });
            ui.add(Label::new(RichText::new(&a.path).font(body(13.5)).color(DIM)).wrap_mode(TextWrapMode::Wrap));
            let w = ui.available_width();
            let (s, k, req) = match a.why {
                Why::Profile => (l.t("Blocked by profile", "Blocată de profil"), Kind::Primary, None),
                Why::Schedule => (l.t("Blocked by schedule", "Blocată de programul orar"), Kind::Primary, None),
                Why::Temp => (l.t("End temporary access", "Oprește accesul temporar"), Kind::Warn, Some(Req::EndTemp { key: a.key.clone() })),
                _ if a.out || a.inn => (l.t("Block completely", "Blochează complet"), Kind::Warn, Some(Req::BlockAll { key: a.key.clone() })),
                _ => (l.t("Allow internet access", "Permite accesul la net"), Kind::Primary, Some(Req::SetOut { key: a.key.clone(), on: true })),
            };
            if button(ui, s, k, vec2(w, 46.0), req.is_some() && !self.busy).clicked() {
                self.ask(req.unwrap());
            }
            if !a.out && a.why != Why::Profile {
                ui.add_space(4.0);
                text(ui, l.t("Allow for a while", "Permite temporar"), bold(15.5), TEXT);
                ui.horizontal(|ui| {
                    let b = (w - 16.0) / 3.0;
                    for (m, s) in [(15, "15 min"), (60, l.t("1 hour", "1 oră")), (240, l.t("4 hours", "4 ore"))] {
                        if button(ui, s, Kind::Ghost, vec2(b.max(60.0), 42.0), !self.busy).clicked() {
                            self.ask(Req::Temp { key: a.key.clone(), minutes: m });
                        }
                    }
                });
                text(ui, l.t("It blocks itself again when time is up.", "Se blochează singură când expiră timpul."), body(15.0), SOFT);
            }
            let _ = held;
            let own: Vec<Custom> = self.snap.rules.iter().filter(|c| rules::about(c, a)).cloned().collect();
            if !own.is_empty() {
                ui.add_space(4.0);
                text(ui, l.t("Its rules", "Regulile ei"), bold(15.5), TEXT);
                for c in own {
                    let s = rules::sentence(&c, &self.snap.apps, l);
                    let r = ui.add(Label::new(RichText::new(s).font(body(15.5)).color(if c.allow { TEXT } else { WARN })).wrap().sense(Sense::click()));
                    if r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(l.t("Edit", "Modifică")).clicked() {
                        self.rule = Some(c);
                    }
                }
            }
            ui.add_space(4.0);
            text(ui, l.t("What it is doing now", "Ce face acum"), bold(15.5), TEXT);
            let conns: Vec<ConnView> = self.snap.conns.iter().filter(|c| c.key.as_ref() == Some(&a.key)).cloned().collect();
            if conns.is_empty() {
                text(ui, l.t("No active connections.", "Nicio conexiune activă."), body(15.0), SOFT);
            }
            for c in conns.iter().take(6) {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    text(ui, explain::connection(&c.exe, c.port, &c.cc, c.inbound, l), body(15.5), TEXT);
                    text(ui, format!("{}, port {}", c.ip, if c.inbound { c.local_port } else { c.port }), body(13.5), DIM);
                });
            }
            if conns.len() > 6 {
                text(ui, format!("+{} {}", conns.len() - 6, l.t("more in Connections", "în Conexiuni")), body(14.0), DIM);
            }
            ui.add_space(6.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            for (k, t, on, mode) in [(1, l.t("Keep online in Gaming", "Păstrează netul în Gaming"), a.gaming, Mode::Gaming), (2, l.t("Keep online in Streaming", "Păstrează netul în Streaming"), a.streaming, Mode::Streaming)] {
                if switch_row(ui, k, t, "", on) {
                    self.ask(Req::InMode { key: a.key.clone(), mode, on: !on });
                }
            }
            if paths::app_folder(&a.path).is_some() && switch_row(ui, 3, l.t("Include helper programs", "Include programele ajutătoare"), l.t("Same rules for programs in its folder", "Aceleași reguli pentru programele din folder"), a.helpers) {
                self.ask(Req::Helpers { key: a.key.clone(), on: !a.helpers });
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if button(ui, l.t("Add schedule", "Adaugă program orar"), Kind::Plain, vec2(0.0, 34.0), true).clicked() {
                    self.edit = Some(Sched { id: 0, app: a.key.clone(), from: 22 * 60, to: 7 * 60, days: 127, on: true });
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, l.t("Forget", "Uită"), Kind::Plain, vec2(0.0, 34.0), !self.busy).on_hover_text(l.t("Remove its rules and take it off the list", "Șterge regulile și scoate-o din listă")).clicked() {
                        self.remove = Some((a.key.clone(), a.name.clone()));
                    }
                });
            });
        });
    }

    pub(super) fn connections(&mut self, ui: &mut Ui) {
        let l = self.l;
        ui.horizontal(|ui| {
            text(ui, format!("{} {}", self.snap.conns.iter().filter(|c| self.with_windows || c.key.is_some()).count(), l.t("active connections", "conexiuni active")), bold(18.0), TEXT);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if chip(ui, l.t("Show Windows too", "Arată și Windows"), self.with_windows) {
                    self.with_windows = !self.with_windows;
                }
            });
        });
        let rows: Vec<ConnView> = self.snap.conns.iter().filter(|c| self.with_windows || c.key.is_some()).cloned().collect();
        let area = ui.available_rect_before_wrap();
        let box_ = Rect::from_min_size(area.min, vec2(area.width(), (rows.len().max(1) as f32 * 54.0 + 42.0).min(area.height())));
        ui.painter().rect_filled(box_, 12.0, CARD);
        let hr = Rect::from_min_size(box_.min, vec2(box_.width(), 40.0)).shrink2(vec2(18.0, 0.0));
        for (a, b, s) in [(0.0, 0.17, l.t("App", "Aplicație")), (0.17, 0.69, l.t("What is happening", "Ce se întâmplă")), (0.69, 0.9, l.t("Address", "Adresă"))] {
            th(ui, cut(hr, a, b), s, false);
        }
        th(ui, cut(hr, 0.89, 1.0).with_max_x(hr.right()), l.t("Action", "Acțiune"), true);
        let list = box_.with_min_y(box_.top() + 41.0);
        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if rows.is_empty() {
                line(ui, list.shrink2(vec2(18.0, 0.0)), l.t("No active connections.", "Nicio conexiune activă."), body(15.5), SOFT, false);
            }
            ScrollArea::vertical().auto_shrink(false).show_rows(ui, 54.0, rows.len(), |ui, range| {
                for i in range {
                    let c = &rows[i];
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::hover());
                    ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, LINE));
                    let r = r.shrink2(vec2(18.0, 0.0));
                    line(ui, cut(r, 0.0, 0.17), &c.app, medium(15.5), TEXT, false);
                    let say = explain::connection(&c.exe, c.port, &c.cc, c.inbound, l);
                    let mid = cut(r, 0.17, 0.69);
                    line(ui, mid, &say, body(15.5), TEXT, false);
                    ui.interact(mid, ui.scope_id().with(("c", i)), Sense::hover()).on_hover_text(format!("{say}\n{}", c.exe));
                    line(ui, cut(r, 0.69, 0.9), &format!("{}, port {}", c.ip, if c.inbound { c.local_port } else { c.port }), body(14.0), SOFT, false);
                    if let Some(k) = &c.key {
                        let b = cut(r, 0.89, 1.0).with_max_x(r.right());
                        let resp = ui.interact(b, ui.scope_id().with(("b", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{} {}", l.t("Block", "Blochează"), c.app)));
                        line(ui, b, l.t("Block", "Blochează"), bold(15.5), if resp.hovered() || resp.has_focus() { TEXT } else { WARN }, true);
                        if resp.clicked() && !self.busy {
                            self.note(format!("{} {}. {}", c.app, l.t("is blocked", "este blocată"), l.t("Open connections can take a moment to end.", "Conexiunile deschise se pot închide cu o mică întârziere.")), false);
                            self.ask(Req::BlockAll { key: k.clone() });
                        }
                    }
                }
            });
        });
    }

    pub(super) fn timeline(&mut self, ui: &mut Ui) {
        let l = self.l;
        ui.horizontal(|ui| {
            text(ui, l.t("What happened", "Ce s-a întâmplat"), bold(18.0), TEXT);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, l.t("Clear", "Golește"), Kind::Plain, vec2(0.0, 42.0), !self.busy && !self.snap.events.is_empty()).clicked() {
                    self.ask(Req::ClearTimeline);
                }
                if chip(ui, l.t("Blocked", "Blocate"), self.only_blocked) {
                    self.only_blocked = true;
                }
                if chip(ui, l.t("All", "Toate"), !self.only_blocked) {
                    self.only_blocked = false;
                }
            });
        });
        let ev: Vec<Event> = self.snap.events.iter().filter(|e| !self.only_blocked || matches!(e.kind, EventKind::BlockedOut { .. } | EventKind::BlockedIn { .. } | EventKind::Blocked)).cloned().collect();
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if ev.is_empty() {
                card(ui, Margin::same(20), |ui| text(ui, l.t("Nothing here yet.", "Încă nu e nimic aici."), body(15.5), SOFT));
            }
            let mut i = 0;
            while i < ev.len() {
                let d = explain::day(ev[i].at, self.snap.now, l);
                let n = ev[i..].iter().take_while(|e| explain::day(e.at, self.snap.now, l) == d).count();
                text(ui, d, bold(15.5), SOFT);
                card(ui, Margin::symmetric(20, 4), |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (k, e) in ev[i..i + n].iter().enumerate() {
                        self.event_row(ui, e, k == 0);
                    }
                });
                ui.add_space(6.0);
                i += n;
            }
        });
    }

    pub(super) fn guard(&mut self, ui: &mut Ui) {
        let l = self.l;
        ui.horizontal_top(|ui| {
            let w = (ui.available_width() - 200.0).min(700.0);
            ui.allocate_ui(vec2(w, 10.0), |ui| text(ui, l.t("Here you see rules added by other programs, so you can keep or undo them. Your own rules are in Rules.", "Aici vezi regulile adăugate de alte programe, ca să le păstrezi sau să le anulezi. Regulile tale sunt în Reguli."), body(15.5), SOFT));
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                if button(ui, l.t("Add rule", "Adaugă regulă"), Kind::Ghost, vec2(0.0, 44.0), true).clicked() {
                    self.new_rule();
                }
            });
        });
        ui.add_space(6.0);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(920.0));
            let items = self.snap.guard.clone();
            if items.is_empty() {
                card(ui, Margin::same(20), |ui| text(ui, l.t("No new rules. NetHelmet is watching.", "Nicio regulă nouă. NetHelmet veghează."), body(15.5), SOFT));
            }
            for g in items {
                card(ui, Margin::symmetric(20, 16), |ui| {
                    ui.horizontal_top(|ui| {
                        let bw = if g.decision.is_none() { if l.0 { 290.0 } else { 230.0 } } else { 150.0 };
                        ui.allocate_ui(vec2(ui.available_width() - bw, 10.0), |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                let name = if g.app.is_empty() { g.name.clone() } else { paths::stem(&g.app).to_string() };
                                text(ui, name, bold(18.0), TEXT);
                                text(ui, match (g.app.is_empty(), g.inbound, g.ports.is_empty()) {
                                    (true, true, _) => l.t("Lets other computers connect to any program.", "Permite altor calculatoare să se conecteze la orice program."),
                                    (true, false, _) => l.t("Lets any program go online.", "Permite oricărui program accesul la net."),
                                    (_, true, false) if g.ports == "5353" => l.t("Lets it find devices such as TVs and printers on your network.", "Îi permite să găsească dispozitive din rețea, ca televizoare și imprimante."),
                                    (_, true, true) => l.t("Lets other computers connect to it, on every port.", "Permite altor calculatoare să se conecteze la el, pe orice port."),
                                    (_, true, false) => l.t("Lets other computers connect to it.", "Permite altor calculatoare să se conecteze la el."),
                                    _ => l.t("Lets it go online at any time.", "Îi permite oricând accesul la net."),
                                }, body(15.5), TEXT);
                                let mut m = format!("{} {}, {} \"{}\"", explain::day(g.at, self.snap.now, l), explain::clock(g.at), if g.changed { l.t("changed rule", "regulă modificată") } else { l.t("new rule", "regulă nouă") }, g.name);
                                if !g.ports.is_empty() {
                                    m += &format!(", port {}", g.ports);
                                }
                                if !g.app.is_empty() {
                                    m += &format!("\n{}", g.app);
                                }
                                text(ui, m, body(13.5), DIM);
                            });
                        });
                        ui.with_layout(Layout::right_to_left(Align::Min), |ui| match g.decision {
                            None => {
                                if button(ui, l.t("Keep", "Păstrează"), Kind::Ghost, vec2(0.0, 42.0), !self.busy).clicked() {
                                    self.ask(Req::Guard { id: g.id.clone(), undo: false });
                                }
                                if button(ui, l.t("Undo rule", "Anulează regula"), Kind::Warn, vec2(0.0, 42.0), !self.busy).clicked() {
                                    self.ask(Req::Guard { id: g.id.clone(), undo: true });
                                }
                            }
                            Some(d) => {
                                text(ui, if d == Decision::Undone { l.t("Rule undone", "Regulă anulată") } else { l.t("Rule kept", "Regulă păstrată") }, bold(15.5), SOFT);
                            }
                        });
                    });
                });
            }
        });
    }

    pub(super) fn automation(&mut self, ui: &mut Ui) {
        let l = self.l;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.columns(2, |c| {
                let ui = &mut c[0];
                card(ui, Margin::same(20), |ui| {
                    text(ui, l.t("Profile by network", "Profil după rețea"), bold(18.0), TEXT);
                    text(ui, l.t("The right profile turns on when you join a network.", "Profilul potrivit pornește când te conectezi la o rețea."), body(15.5), SOFT);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add_space(8.0);
                    for n in self.snap.nets.clone().into_iter().take(12) {
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
                        ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, LINE));
                        let sw = if l.0 { 168.0 } else { 162.0 };
                        let t = r.with_max_x(r.right() - sw - 10.0);
                        line(ui, Rect::from_min_size(t.min + vec2(0.0, 11.0), vec2(t.width(), 22.0)), &n.name, medium(15.5), TEXT, false);
                        line(ui, Rect::from_min_size(t.min + vec2(0.0, 33.0), vec2(t.width(), 20.0)), if n.current { l.t("Connected now", "Conectat acum") } else { l.t("Saved network", "Rețea salvată") }, body(13.5), if n.current { ACCENT } else { DIM }, false);
                        let s = Rect::from_min_max(pos2(r.right() - sw, r.top() + 8.0), r.max);
                        let mut side = ui.new_child(UiBuilder::new().max_rect(s).layout(Layout::right_to_left(Align::Min)).id_salt(&n.id));
                        if let Some(p) = segments(&mut side, Some(n.profile), &[(Profile::Home, explain::profile(Profile::Home, l)), (Profile::Public, "Public")], 38.0, 14.0, None) {
                            self.ask(Req::NetProfile { id: n.id.clone(), profile: p });
                        }
                        if !n.current {
                            resp.context_menu(|ui| {
                                if ui.button(l.t("Forget this network", "Uită această rețea")).clicked() {
                                    self.ask(Req::ForgetNet { id: n.id.clone() });
                                    ui.close();
                                }
                            });
                        }
                    }
                    let on = self.snap.unknown_public;
                    if switch_row(ui, "unk", l.t("Use Public on unknown networks", "Folosește Public pe rețele necunoscute"), "", on) {
                        self.ask(Req::UnknownPublic(!on));
                    }
                });
                let ui = &mut c[1];
                card(ui, Margin::same(20), |ui| {
                    text(ui, l.t("Schedule", "Program orar"), bold(18.0), TEXT);
                    text(ui, l.t("Apps lose internet access during these hours.", "Aplicațiile nu au acces la net în aceste ore."), body(15.5), SOFT);
                    ui.add_space(8.0);
                    ui.scope(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for s in self.snap.scheds.clone() {
                            let name = self.snap.apps.iter().find(|a| a.key == s.app).map_or(s.app.clone(), |a| a.name.clone());
                            let note = format!("{}–{}, {}", hhmm(s.from), hhmm(s.to), self.days(s.days));
                            let y = ui.cursor().top();
                            if switch_row(ui, ("s", s.id), &name, &note, s.on) {
                                self.ask(Req::PutSched(Sched { on: !s.on, ..s.clone() }));
                            }
                            let hit = Rect::from_min_max(pos2(ui.min_rect().left(), y), pos2(ui.min_rect().right() - 54.0, y + 62.0));
                            let r = ui.interact(hit, ui.scope_id().with(("edit", s.id)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(l.t("Edit", "Modifică"));
                            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{} {name}", l.t("Edit", "Modifică"))));
                            if r.clicked() {
                                self.edit = Some(s);
                            }
                        }
                    });
                    ui.add_space(4.0);
                    if button(ui, l.t("Add schedule", "Adaugă program orar"), Kind::Ghost, vec2(0.0, 42.0), !self.snap.apps.is_empty()).clicked() {
                        self.edit = Some(Sched { id: 0, app: self.sel.clone().unwrap_or_default(), from: 22 * 60, to: 7 * 60, days: 127, on: true });
                    }
                });
            });
        });
    }

    fn days(&self, d: u8) -> String {
        let l = self.l;
        match d & 127 {
            127 => l.t("every day", "în fiecare zi").into(),
            31 => l.t("Monday to Friday", "luni–vineri").into(),
            96 => l.t("weekend", "în weekend").into(),
            _ => {
                let n = if l.0 { ["lu", "ma", "mi", "jo", "vi", "sâ", "du"] } else { ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] };
                (0..7).filter(|i| d & (1 << i) != 0).map(|i| n[i]).collect::<Vec<_>>().join(", ")
            }
        }
    }

    pub(super) fn sched_editor(&mut self, ctx: &Context) {
        let Some(mut s) = self.edit.take() else { return };
        let l = self.l;
        let mut keep = true;
        let r = Modal::new(Id::unique("sched")).frame(Frame::new().fill(CARD).stroke(Stroke::new(1.0, EDGE)).corner_radius(14).inner_margin(24)).show(ctx, |ui| {
            ui.set_width(430.0);
            text(ui, if s.id == 0 { l.t("New schedule", "Program orar nou") } else { l.t("Edit schedule", "Modifică programul orar") }, head(24.0), TEXT);
            ui.add_space(6.0);
            text(ui, l.t("App", "Aplicație"), medium(14.5), SOFT);
            let name = self.snap.apps.iter().find(|a| a.key == s.app).map_or(String::new(), |a| a.name.clone());
            ComboBox::from_id_salt("app").width(414.0).height(320.0).selected_text(&name).show_ui(ui, |ui| {
                for a in &self.snap.apps {
                    ui.selectable_value(&mut s.app, a.key.clone(), &a.name);
                }
            });
            ui.add_space(4.0);
            text(ui, l.t("No internet from", "Fără net de la"), medium(14.5), SOFT);
            ui.horizontal(|ui| {
                let time = |ui: &mut Ui, v: &mut u16| {
                    let (mut h, mut m) = (*v / 60, *v % 60);
                    let two = |n: f64, _: std::ops::RangeInclusive<usize>| format!("{n:02.0}");
                    ui.add_sized([54.0, 40.0], DragValue::new(&mut h).range(0..=23).speed(0.1).custom_formatter(two));
                    text(ui, ":", bold(17.0), SOFT);
                    ui.add_sized([54.0, 40.0], DragValue::new(&mut m).range(0..=59).speed(0.3).custom_formatter(two));
                    *v = h * 60 + m;
                };
                time(ui, &mut s.from);
                ui.add_space(6.0);
                text(ui, l.t("to", "până la"), body(15.5), SOFT);
                ui.add_space(6.0);
                time(ui, &mut s.to);
            });
            text(ui, l.t("Drag a number or click it to type.", "Trage de un număr sau apasă pe el ca să scrii."), body(13.5), DIM);
            ui.add_space(4.0);
            text(ui, l.t("Days", "Zile"), medium(14.5), SOFT);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let n = if l.0 { ["L", "Ma", "Mi", "J", "V", "S", "D"] } else { ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] };
                for (i, d) in n.iter().enumerate() {
                    if chip(ui, d, s.days & (1 << i) != 0) {
                        s.days ^= 1 << i;
                    }
                }
            });
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if s.id != 0 && button(ui, l.t("Delete", "Șterge"), Kind::Plain, vec2(0.0, 44.0), true).clicked() {
                    self.ask(Req::DelSched { id: s.id });
                    keep = false;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let ok = s.days & 127 != 0 && !name.is_empty();
                    if button(ui, l.t("Save", "Salvează"), Kind::Primary, vec2(100.0, 44.0), ok).clicked() {
                        self.ask(Req::PutSched(s.clone()));
                        keep = false;
                    }
                    if button(ui, l.t("Cancel", "Renunță"), Kind::Ghost, vec2(90.0, 44.0), true).clicked() {
                        keep = false;
                    }
                });
            });
        });
        if keep && !r.should_close() {
            self.edit = Some(s);
        }
    }

    pub(super) fn remove_dialog(&mut self, ctx: &Context) {
        let Some((key, name)) = self.remove.clone() else { return };
        let l = self.l;
        let r = Modal::new(Id::unique("remove")).frame(Frame::new().fill(CARD).stroke(Stroke::new(1.0, EDGE)).corner_radius(14).inner_margin(24)).show(ctx, |ui| {
            ui.set_width(400.0);
            text(ui, format!("{} {name}?", l.t("Forget", "Uiți")), head(24.0), TEXT);
            text(ui, l.t("Its rules and schedules are deleted. If it goes online again, it comes back to the list as allowed.", "Regulile și programele ei orare se șterg. Dacă se conectează din nou, revine în listă ca permisă."), body(15.5), SOFT);
            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, l.t("Forget", "Uită"), Kind::Warn, vec2(100.0, 44.0), true).clicked() {
                    self.ask(Req::RemoveApp { key });
                    self.remove = None;
                }
                if button(ui, l.t("Cancel", "Renunță"), Kind::Ghost, vec2(90.0, 44.0), true).clicked() {
                    self.remove = None;
                }
            });
        });
        if r.should_close() {
            self.remove = None;
        }
    }

    pub(super) fn settings(&mut self, ui: &mut Ui) {
        let l = self.l;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(760.0));
            card(ui, Margin::same(20), |ui| {
                text(ui, l.t("Language", "Limbă"), bold(18.0), TEXT);
                if let Some(ro) = segments(ui, Some(l.0), &[(false, "English"), (true, "Română")], 40.0, 18.5, None) {
                    self.set_lang(ro);
                }
            });
            ui.add_space(6.0);
            card(ui, Margin::same(20), |ui| {
                text(ui, l.t("Your rules", "Regulile tale"), bold(18.0), TEXT);
                text(ui, l.t("Save your rules and schedules to a file, or load them back.", "Salvează regulile și programele orare într-un fișier sau încarcă-le înapoi."), body(15.5), SOFT);
                ui.horizontal(|ui| {
                    if button(ui, l.t("Save rules", "Salvează regulile"), Kind::Ghost, vec2(0.0, 42.0), !self.busy).clicked() {
                        self.ask(Req::Export);
                    }
                    if button(ui, l.t("Restore", "Restaurează"), Kind::Ghost, vec2(0.0, 42.0), !self.busy).clicked() {
                        self.restore();
                    }
                });
            });
            ui.add_space(6.0);
            card(ui, Margin::same(20), |ui| {
                text(ui, l.t("Icon and notifications", "Iconiță și notificări"), bold(18.0), TEXT);
                let on = self.snap.tray;
                if switch_row(ui, "tray", l.t("Show the NetHelmet icon next to the clock", "Arată iconița NetHelmet lângă ceas"), l.t("Starts with Windows. Protection works without it too", "Pornește cu Windows. Protecția funcționează și fără ea"), on) {
                    self.ask(Req::Tray(!on));
                }
                let on = self.snap.notify;
                if switch_row(ui, "notify", l.t("Tell me when a program adds a firewall rule", "Anunță-mă când un program adaugă o regulă în firewall"), l.t("Works even when this window is closed", "Funcționează și cu fereastra închisă"), on) {
                    self.ask(Req::Notify(!on));
                }
            });
            ui.add_space(6.0);
            card(ui, Margin::same(20), |ui| {
                text(ui, l.t("Remove NetHelmet", "Elimină NetHelmet"), bold(18.0), TEXT);
                text(ui, l.t("Open Windows Settings, Apps, Installed apps. Your firewall returns to the way it was before.", "Deschide Setări Windows, Aplicații, Aplicații instalate. Firewall-ul revine exact cum era înainte."), body(15.5), SOFT);
            });
            ui.add_space(6.0);
            card(ui, Margin::same(20), |ui| {
                text(ui, l.t("About", "Despre"), bold(18.0), TEXT);
                text(ui, format!("NetHelmet {VERSION}"), body(15.5), TEXT);
                text(ui, l.t("Nothing is sent online. Countries come from a list inside the app: data by NRO (nro.net), CC BY 4.0, prepared by ip-location-db. A country can be wrong for some addresses.", "Nu se trimite nimic pe internet. Țările vin dintr-o listă din aplicație: date NRO (nro.net), CC BY 4.0, pregătite de ip-location-db. Pentru unele adrese țara poate fi greșită."), body(15.5), SOFT);
                text(ui, l.t("Fonts: Barlow, SIL Open Font License.", "Fonturi: Barlow, SIL Open Font License."), body(15.5), SOFT);
            });
        });
    }
}
