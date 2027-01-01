//! The NetHelmet window.
mod link;
mod live;
mod pages;
mod rules;
mod widgets;

use crate::explain::{self, Lang};
use crate::model::*;
use egui::accesskit::Role;
use egui::*;
use link::{Ask, Link, Msg, Phase};
use std::collections::HashMap;
use std::time::Instant;
use widgets::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Live,
    /// Score and everything to fix. Opened from the Live page.
    Overview,
    Apps,
    Rules,
    Connections,
    Timeline,
    Guard,
    Automation,
    Settings,
}

#[derive(Clone, Copy, PartialEq)]
enum Filter {
    All,
    Allowed,
    Blocked,
}

pub struct App {
    link: Link,
    demo: bool,
    phase: Phase,
    snap: Snapshot,
    have: bool,
    l: Lang,
    page: Page,
    filter: Filter,
    find: String,
    sel: Option<String>,
    only_blocked: bool,
    with_windows: bool,
    edit: Option<Sched>,
    rule: Option<Custom>,
    remove: Option<(String, String)>,
    icons: HashMap<String, Option<TextureHandle>>,
    busy: bool,
    desktop: bool,
    toast: Option<(String, bool, Instant)>,
    lang_sent: bool,
    /// Animations are allowed in Windows settings.
    motion: bool,
}

fn prefs() -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    return crate::win::known_folder(&windows::Win32::UI::Shell::FOLDERID_RoamingAppData).ok().map(|d| d.join("NetHelmet").join("language.txt"));
    #[cfg(not(windows))]
    None
}

impl App {
    pub fn new(cc: &eframe::CreationContext, demo: bool) -> Self {
        setup(&cc.egui_ctx);
        #[cfg(windows)]
        let link = if demo { Link::demo(cc.egui_ctx.clone()) } else { Link::real(cc.egui_ctx.clone()) };
        #[cfg(not(windows))]
        let link = Link::demo(cc.egui_ctx.clone());
        let ro = prefs().and_then(|p| std::fs::read_to_string(p).ok()).is_some_and(|s| s.trim() == "ro");
        App {
            link,
            demo,
            phase: Phase::Starting,
            snap: Snapshot::default(),
            have: false,
            l: Lang(ro),
            page: Page::Live,
            filter: Filter::All,
            find: String::new(),
            sel: None,
            only_blocked: false,
            with_windows: false,
            edit: None,
            rule: None,
            remove: None,
            icons: HashMap::new(),
            busy: false,
            desktop: true,
            toast: None,
            lang_sent: false,
            #[cfg(windows)]
            motion: crate::win::animations(),
            #[cfg(not(windows))]
            motion: true,
        }
    }

    #[cfg(not(windows))]
    pub fn show(&mut self, page: &str, ro: bool) {
        self.l = Lang(ro);
        self.page = match page {
            "apps" => Page::Apps,
            "rules" | "rule" => Page::Rules,
            "conns" => Page::Connections,
            "time" => Page::Timeline,
            "guard" => Page::Guard,
            "auto" | "sched" => Page::Automation,
            "settings" => Page::Settings,
            "fixes" => Page::Overview,
            _ => Page::Live,
        };
        match page {
            "install" => self.phase = Phase::Install,
            "rule" => self.show_rule(),
            "appsel" => {
                self.page = Page::Apps;
                self.sel = self.snap.apps.iter().find(|a| a.name.contains("Chrome")).map(|a| a.key.clone());
            }
            "stopped" => self.phase = Phase::Stopped,
            "sched" => self.edit = Some(Sched { id: 0, app: self.snap.apps.first().map(|a| a.key.clone()).unwrap_or_default(), from: 1320, to: 420, days: 127, on: true }),
            _ => {}
        }
    }

    fn ask(&mut self, r: Req) {
        self.busy = !self.demo;
        let _ = self.link.tx.send(Ask::Do(r));
    }

    fn note(&mut self, s: impl Into<String>, bad: bool) {
        self.toast = Some((s.into(), bad, Instant::now()));
    }

    fn set_lang(&mut self, ro: bool) {
        self.l = Lang(ro);
        self.ask(Req::Lang { ro });
        if let Some(p) = prefs().filter(|_| !self.demo) {
            let _ = p.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(p, if ro { "ro" } else { "en" });
        }
    }

    fn icon(&mut self, ctx: &Context, path: &str) -> Option<TextureId> {
        if !self.icons.contains_key(path) {
            #[cfg(windows)]
            let px = if self.demo { None } else { crate::win::apps::icon(path) };
            #[cfg(not(windows))]
            let px: Option<(usize, Vec<u8>)> = None;
            let t = px.map(|(n, p)| ctx.load_texture(path, ColorImage::from_rgba_unmultiplied([n, n], &p), TextureOptions::LINEAR));
            self.icons.insert(path.into(), t);
        }
        self.icons[path].as_ref().map(|t| t.id())
    }

    fn backup(&mut self, b: Backup) {
        #[cfg(windows)]
        if let Some(p) = rfd::FileDialog::new().set_file_name("NetHelmet rules.json").add_filter("NetHelmet", &["json"]).save_file() {
            match serde_json::to_vec_pretty(&b).map_err(|e| e.to_string()).and_then(|v| std::fs::write(&p, v).map_err(|e| e.to_string())) {
                Ok(()) => self.note(self.l.t("Rules saved", "Reguli salvate").to_string(), false),
                Err(e) => self.note(explain::error(&e, self.l), true),
            }
        }
        #[cfg(not(windows))]
        let _ = b;
    }

    fn restore(&mut self) {
        #[cfg(windows)]
        if let Some(p) = rfd::FileDialog::new().add_filter("NetHelmet", &["json"]).pick_file() {
            match std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Backup>(&b).ok()) {
                Some(b) => self.ask(Req::Import(b)),
                None => self.note(explain::error("not a NetHelmet backup", self.l), true),
            }
        }
    }

    fn add_program(&mut self) {
        #[cfg(windows)]
        if let Some(p) = rfd::FileDialog::new().add_filter(self.l.t("Programs", "Programe"), &["exe"]).pick_file() {
            let path = p.to_string_lossy().into_owned();
            self.sel = Some(crate::paths::key(&path));
            self.ask(Req::AddApp { path });
        }
    }

    fn receive(&mut self, ctx: &Context) {
        while let Ok(m) = self.link.rx.try_recv() {
            match m {
                Msg::Phase(Phase::Gone) | Msg::Installed => ctx.send_viewport_cmd(ViewportCommand::Close),
                Msg::Phase(p) => self.phase = p,
                Msg::Snap(s) => {
                    self.snap = *s;
                    self.have = true;
                    if self.sel.as_ref().is_none_or(|k| !self.snap.apps.iter().any(|a| &a.key == k)) {
                        self.sel = self.snap.apps.iter().find(|a| !a.out).or(self.snap.apps.first()).map(|a| a.key.clone());
                    }
                    if !self.lang_sent {
                        self.lang_sent = true;
                        let _ = self.link.tx.send(Ask::Do(Req::Lang { ro: self.l.0 }));
                    }
                }
                Msg::Backup(b) => self.backup(b),
                Msg::Err(e) => self.note(explain::error(&e, self.l), true),
                Msg::Busy(b) => self.busy = b,
            }
        }
    }

    fn header(&mut self, ui: &mut Ui) {
        let l = self.l;
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
        let mut row = ui.new_child(UiBuilder::new().max_rect(bar).layout(Layout::left_to_right(Align::Center)));
        let ui_ = &mut row;
        ui_.spacing_mut().item_spacing.x = 2.0;
        let (r, _) = ui_.allocate_exact_size(vec2(42.0, 42.0), Sense::hover());
        helmet(ui_.painter(), r, ACCENT, BG);
        if bar.width() > if l.0 { 1180.0 } else { 1100.0 } {
            ui_.add_space(6.0);
            text(ui_, "NetHelmet", head(28.0), TEXT);
        }
        ui_.add_space(12.0);
        let pending = self.snap.guard.iter().filter(|g| g.decision.is_none()).count();
        for (p, s) in [
            (Page::Live, "Live"),
            (Page::Apps, l.t("Apps", "Aplicații")),
            (Page::Rules, l.t("Rules", "Reguli")),
            (Page::Timeline, l.t("Timeline", "Cronologie")),
            (Page::Guard, l.t("Rule guard", "Paznic")),
            (Page::Automation, l.t("Automation", "Automatizări")),
            (Page::Settings, l.t("Settings", "Setări")),
        ] {
            let on = self.page == p || p == Page::Live && matches!(self.page, Page::Overview | Page::Connections);
            let badge = p == Page::Guard && pending > 0;
            let g = ui_.painter().layout_no_wrap(s.into(), bold(16.0), TEXT);
            let (r, resp) = ui_.allocate_exact_size(vec2(g.size().x + if badge { 52.0 } else { 24.0 }, 44.0), Sense::click());
            resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, s));
            ui_.painter().rect_filled(r, 10.0, if on { ACCENT } else if resp.hovered() { CARD } else { Color32::TRANSPARENT });
            let c = if on { BG } else if resp.hovered() { TEXT } else { SOFT };
            ui_.painter().galley_with_override_text_color(pos2(r.left() + 12.0, r.center().y - g.size().y / 2.0), g, c);
            if badge {
                let c = pos2(r.right() - 20.0, r.center().y);
                ui_.painter().circle_filled(c, 11.0, if on { BG } else { WARN });
                ui_.painter().text(c, Align2::CENTER_CENTER, pending.min(99), bold(13.5), if on { ACCENT } else { BG });
            }
            if resp.has_focus() {
                ui_.painter().rect_stroke(r, 10.0, Stroke::new(2.0, TEXT), StrokeKind::Inside);
            }
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                self.page = p;
            }
        }
        let mut right = ui.new_child(UiBuilder::new().max_rect(bar).layout(Layout::right_to_left(Align::Center)).id_salt("right"));
        let now = self.snap.profile;
        let lock = now == Profile::Lockdown;
        let s = if lock { l.t("End lockdown", "Oprește blocarea") } else { explain::profile(Profile::Lockdown, l) };
        if button(&mut right, s, Kind::Danger, vec2(0.0, 44.0), !self.busy).on_hover_text(l.t("Cut all internet traffic", "Oprește tot traficul de internet")).clicked() {
            self.ask(Req::SetProfile(if lock { Profile::Home } else { Profile::Lockdown }));
        }
        right.add_space(8.0);
        let s = format!("{}  {}", l.t("Profile:", "Profil:"), explain::profile(now, l));
        let b = button(&mut right, &s, Kind::Ghost, vec2(0.0, 44.0), !self.busy);
        Popup::menu(&b).gap(6.0).show(|ui| {
            ui.set_min_width(290.0);
            for (p, why) in [
                (Profile::Home, l.t("Your own rules", "Regulile tale")),
                (Profile::Public, l.t("Nobody can connect to this PC", "Nimeni nu se poate conecta la acest PC")),
                (Profile::Gaming, l.t("Only games and chosen apps go online", "Doar jocurile și aplicațiile alese au net")),
                (Profile::Streaming, l.t("Only chosen apps go online", "Doar aplicațiile alese au net")),
            ] {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
                let name = explain::profile(p, l);
                resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, now == p, name));
                if now == p || resp.hovered() || resp.has_focus() {
                    ui.painter().rect_filled(r, 8.0, if now == p { ACCENT } else { RAISE });
                }
                let (a, b) = if now == p { (BG, BG) } else { (TEXT, SOFT) };
                line(ui, Rect::from_min_size(r.min + vec2(14.0, 7.0), vec2(r.width() - 20.0, 22.0)), name, bold(16.0), a, false);
                line(ui, Rect::from_min_size(r.min + vec2(14.0, 29.0), vec2(r.width() - 20.0, 20.0)), why, body(14.0), b, false);
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.ask(Req::SetProfile(p));
                    ui.close();
                }
            }
        });

        let mut strip: Option<(String, Option<Req>)> = self.snap.problem.as_ref().map(|e| (explain::error(e, l), None));
        if !self.snap.firewall_on {
            strip = Some((l.t("Windows Firewall is off, so none of your rules work.", "Windows Firewall este oprit, deci nicio regulă nu funcționează.").into(), Some(Req::FirewallOn)));
        } else if lock && strip.is_none() {
            strip = Some((l.t("Lockdown is on. Nothing on this PC can use the internet.", "Blocarea totală este pornită. Nimic de pe acest PC nu are net.").into(), None));
        }
        if let Some((s, act)) = strip {
            ui.add_space(4.0);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
            ui.painter().rect_filled(r, 12.0, RED);
            line(ui, r.shrink2(vec2(18.0, 0.0)).with_max_x(r.right() - if act.is_some() { 150.0 } else { 18.0 }), &s, bold(16.0), Color32::WHITE, false);
            if let Some(q) = act {
                let mut c = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(6.0, 0.0))).layout(Layout::right_to_left(Align::Center)).id_salt("strip"));
                if button(&mut c, l.t("Turn on", "Pornește"), Kind::Primary, vec2(110.0, 38.0), !self.busy).clicked() {
                    self.ask(q);
                }
            }
        }
    }

    /// One sentence about the current profile.
    fn profile_note(&self) -> String {
        let l = self.l;
        let names = |s: bool| {
            let v: Vec<&str> = self.snap.apps.iter().filter(|a| if s { a.streaming } else { a.gaming }).map(|a| a.name.as_str()).collect();
            if v.is_empty() {
                l.t("No app is chosen yet. Choose them in Apps.", "Nicio aplicație aleasă încă. Alege-le din Aplicații.").to_string()
            } else {
                format!("{} {}{}", l.t("Only these can go online:", "Doar acestea au acces la net:"), v.join(", "), if s { "" } else { l.t(", installed games", ", jocurile instalate") })
            }
        };
        match self.snap.profile {
            Profile::Home => l.t("Your own rules apply.", "Se aplică regulile tale.").into(),
            Profile::Public => l.t("Your own rules apply, and nobody can connect to this PC.", "Se aplică regulile tale și nimeni nu se poate conecta la acest PC.").into(),
            Profile::Gaming => names(false),
            Profile::Streaming => names(true),
            Profile::Lockdown => l.t("Your rules return when you pick another profile.", "Regulile tale revin când alegi alt profil.").into(),
        }
    }

    /// Everything shown before the service is ready.
    fn welcome(&mut self, ui: &mut Ui) {
        let l = self.l;
        let w = 520.0;
        let h = ui.available_height();
        let mid = Rect::from_center_size(ui.max_rect().center(), vec2(w, h));
        ui.scope_builder(UiBuilder::new().max_rect(mid).layout(Layout::top_down(Align::Center)), |ui| {
            ui.add_space((h * 0.5 - 250.0).max(24.0));
            let (r, _) = ui.allocate_exact_size(vec2(120.0, 120.0), Sense::hover());
            helmet(ui.painter(), r, ACCENT, BG);
            text(ui, "NetHelmet", head(56.0), TEXT);
            ui.add_space(6.0);
            let (say, act): (String, Option<(&str, bool)>) = match &self.phase {
                Phase::Install => (
                    l.t("See which apps use the internet and decide for each one. NetHelmet works with the firewall already built into Windows and installs one small service, so your rules keep working when this window is closed.", "Vezi ce aplicații folosesc internetul și decide pentru fiecare. NetHelmet folosește firewall-ul din Windows și instalează un mic serviciu, ca regulile tale să funcționeze și cu fereastra închisă.").into(),
                    Some((l.t("Install", "Instalează"), true)),
                ),
                Phase::Update(v) => (format!("{} {v}. {} {VERSION}.", l.t("Installed now:", "Instalată acum:"), l.t("Your rules are kept. This version:", "Regulile tale se păstrează. Versiunea aceasta:")), Some((l.t("Update", "Actualizează"), true))),
                Phase::Stopped => (l.t("The NetHelmet service is not running. Your rules are still active, but schedules, temporary access and the rule guard are paused.", "Serviciul NetHelmet nu rulează. Regulile tale sunt în continuare active, dar programul orar, accesul temporar și paznicul regulilor sunt în pauză.").into(), Some((l.t("Start the service", "Pornește serviciul"), false))),
                _ => (l.t("Connecting to the service", "Se conectează la serviciu").into(), None),
            };
            ui.add(Label::new(RichText::new(say).color(SOFT).font(body(17.0))).wrap().halign(Align::Center));
            ui.add_space(18.0);
            match act {
                Some((s, install)) => {
                    if install && self.phase == Phase::Install {
                        ui.checkbox(&mut self.desktop, l.t("Add a shortcut on the desktop", "Adaugă o scurtătură pe desktop"));
                        ui.add_space(8.0);
                    }
                    let s = if self.busy { l.t("Working", "Se lucrează") } else { s };
                    if button(ui, s, Kind::Primary, vec2(220.0, 50.0), !self.busy).clicked() {
                        self.busy = true;
                        let _ = self.link.tx.send(if install { Ask::Install { desktop: self.desktop } } else { Ask::Start });
                    }
                }
                None => {
                    ui.add(Spinner::new().color(ACCENT).size(28.0));
                }
            }
            ui.add_space(22.0);
            if let Some(ro) = ui.allocate_ui(vec2(176.0, 50.0), |ui| segments(ui, Some(l.0), &[(false, "English"), (true, "Română")], 38.0, 16.0, None)).inner {
                self.l = Lang(ro);
                self.set_lang(ro);
                self.busy = false;
            }
        });
    }

    fn toast(&mut self, ui: &mut Ui) {
        let Some((s, bad, at)) = &self.toast else { return };
        if at.elapsed().as_secs_f32() > if *bad { 8.0 } else { 3.5 } {
            self.toast = None;
            return;
        }
        let (s, c) = (s.clone(), if *bad { WARN } else { ACCENT });
        ui.ctx().request_repaint_after_secs(0.5);
        Area::new(Id::unique("toast")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -24.0)).order(Order::Foreground).show(ui.ctx(), |ui| {
            Frame::new().fill(RAISE).stroke(Stroke::new(1.0, c)).corner_radius(10).inner_margin(Margin::symmetric(18, 12)).show(ui, |ui| {
                ui.set_max_width(560.0);
                text(ui, s, medium(15.5), TEXT)
            })
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.receive(&ctx);
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, BG);
        if self.phase != Phase::Ready || !self.have {
            self.welcome(ui);
            self.toast(ui);
            return;
        }
        let main = full.shrink2(vec2(28.0, 18.0));
        ui.scope_builder(UiBuilder::new().max_rect(main), |ui| {
            self.header(ui);
            ui.add_space(8.0);
            match self.page {
                Page::Live => self.live(ui),
                Page::Overview => self.overview(ui),
                Page::Apps => self.apps(ui),
                Page::Rules => self.rules(ui),
                Page::Connections => self.connections(ui),
                Page::Timeline => self.timeline(ui),
                Page::Guard => self.guard(ui),
                Page::Automation => self.automation(ui),
                Page::Settings => self.settings(ui),
            }
        });
        self.sched_editor(&ctx);
        self.rule_editor(&ctx);
        self.remove_dialog(&ctx);
        self.toast(ui);
    }
}

pub fn run(demo: bool, page: Option<&str>) -> Result<(), String> {
    let guard = page == Some("guard");
    let mut r = png::Decoder::new(std::io::Cursor::new(&include_bytes!("../../assets/icon.png")[..])).read_info().map_err(|e| e.to_string())?;
    let mut px = vec![0; r.output_buffer_size().unwrap_or(0)];
    let i = r.next_frame(&mut px).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    let size = crate::win::window_size([1180.0, 740.0]);
    #[cfg(not(windows))]
    let size = std::env::var("NH_SIZE").ok().and_then(|s| s.split_once('x').map(|(w, h)| [w.parse().unwrap(), h.parse().unwrap()])).unwrap_or([1180.0, 740.0]);
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default().with_title("NetHelmet").with_inner_size(size).with_min_inner_size([1000.0, 600.0]).with_maximized(false).with_icon(IconData { rgba: px, width: i.width, height: i.height }),
        centered: true,
        ..Default::default()
    };
    eframe::run_native("NetHelmet", opts, Box::new(move |cc| {
        let mut app = App::new(cc, demo);
        if guard {
            app.page = Page::Guard;
        }
        Ok(Box::new(Shot::new(app)))
    })).map_err(|e| e.to_string())
}

/// Passes everything through. On Linux it can also save a picture for the documentation.
struct Shot {
    app: App,
    #[cfg(not(windows))]
    frame: u32,
}

impl Shot {
    fn new(app: App) -> Self {
        Shot {
            app,
            #[cfg(not(windows))]
            frame: 0,
        }
    }
}

impl eframe::App for Shot {
    fn ui(&mut self, ui: &mut Ui, f: &mut eframe::Frame) {
        #[cfg(not(windows))]
        if let Ok(p) = std::env::var("NH_SHOT") {
            let (page, rest) = p.split_once(',').unwrap_or((&p, ""));
            self.frame += 1;
            if self.frame == 30 {
                ui.ctx().all_styles_mut(|s| s.interaction.tooltip_delay = 1e9);
                self.app.show(page, rest == "ro");
            }
            if self.frame == 60 {
                let name = format!("/tmp/shots/{page}{rest}{}.png", std::env::var("NH_SIZE").unwrap_or_default());
                ui.ctx().send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(move |i| {
                let out = std::fs::File::create(name).unwrap();
                let mut e = png::Encoder::new(out, i.resolution()[0] as u32, i.resolution()[1] as u32);
                e.set_color(png::ColorType::Rgba);
                e.write_header().unwrap().write_image_data(i.as_raw()).unwrap();
                std::process::exit(0);
                })));
            }
            ui.ctx().request_repaint();
        }
        self.app.ui(ui, f);
    }
}
