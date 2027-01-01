//! The look of NetHelmet: colours, type and a few controls.
use egui::accesskit::Role;
use egui::*;

pub const BG: Color32 = Color32::from_rgb(28, 28, 26);
pub const SIDE: Color32 = Color32::from_rgb(20, 20, 18);
pub const CARD: Color32 = Color32::from_rgb(39, 39, 36);
pub const PICK: Color32 = Color32::from_rgb(51, 51, 47);
pub const RAISE: Color32 = Color32::from_rgb(69, 69, 63);
pub const LINE: Color32 = Color32::from_rgb(56, 56, 51);
pub const EDGE: Color32 = Color32::from_rgb(84, 84, 76);
pub const TEXT: Color32 = Color32::from_rgb(246, 244, 238);
pub const SOFT: Color32 = Color32::from_rgb(201, 198, 186);
pub const DIM: Color32 = Color32::from_rgb(166, 163, 151);
pub const GREY: Color32 = Color32::from_rgb(138, 136, 126);
pub const ACCENT: Color32 = Color32::from_rgb(255, 198, 26);
/// Lockdown, the strongest action.
pub const RED: Color32 = Color32::from_rgb(216, 54, 30);
pub const WARN: Color32 = Color32::from_rgb(255, 138, 115);

pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
pub fn head(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("head".into()))
}
pub fn body(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn setup(ctx: &Context) {
    let mut f = FontDefinitions::empty();
    for (n, b) in [
        ("regular", &include_bytes!("../../assets/Barlow-Regular.ttf")[..]),
        ("medium", &include_bytes!("../../assets/Barlow-Medium.ttf")[..]),
        ("bold", &include_bytes!("../../assets/Barlow-SemiBold.ttf")[..]),
        ("head", &include_bytes!("../../assets/BarlowCondensed-ExtraBold.ttf")[..]),
    ] {
        f.font_data.insert(n.into(), std::sync::Arc::new(FontData::from_static(b)));
        f.families.insert(FontFamily::Name(n.into()), vec![n.into()]);
    }
    f.families.insert(FontFamily::Proportional, vec!["regular".into()]);
    f.families.insert(FontFamily::Monospace, vec!["regular".into()]);
    #[cfg(windows)]
    {
        // For app names in scripts Barlow does not cover.
        let dir = crate::win::known_folder(&windows::Win32::UI::Shell::FOLDERID_Fonts).unwrap_or_default();
        for n in ["segoeui.ttf", "msyh.ttc", "malgun.ttf"] {
            if let Ok(b) = std::fs::read(dir.join(n)) {
                f.font_data.insert(n.into(), std::sync::Arc::new(FontData::from_owned(b)));
                for v in f.families.values_mut() {
                    v.push(n.into());
                }
            }
        }
    }
    ctx.set_fonts(f);
    ctx.set_theme(Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.text_styles = [(TextStyle::Body, body(15.5)), (TextStyle::Button, medium(15.5)), (TextStyle::Small, body(13.5)), (TextStyle::Heading, bold(18.0)), (TextStyle::Monospace, body(15.5))].into();
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(14.0, 8.0);
        s.spacing.interact_size = vec2(40.0, 36.0);
        s.spacing.combo_width = 220.0;
        s.interaction.selectable_labels = false;
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.window_stroke = Stroke::new(1.0, EDGE);
        v.window_corner_radius = 12.into();
        v.extreme_bg_color = CARD;
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = Color32::from_rgb(112, 88, 20);
        v.selection.stroke = Stroke::new(2.0, ACCENT);
        for (w, bg, edge) in [(&mut v.widgets.noninteractive, CARD, LINE), (&mut v.widgets.inactive, PICK, EDGE), (&mut v.widgets.hovered, RAISE, GREY), (&mut v.widgets.active, RAISE, ACCENT), (&mut v.widgets.open, PICK, ACCENT)] {
            w.bg_fill = bg;
            w.weak_bg_fill = bg;
            w.bg_stroke = Stroke::new(1.0, edge);
            w.fg_stroke = Stroke::new(1.5, TEXT);
            w.corner_radius = 8.into();
            w.expansion = 0.0;
        }
    });
}

fn focus(ui: &Ui, r: &Response, round: f32) {
    if r.has_focus() {
        ui.painter().rect_stroke(r.rect.expand(2.0), round + 2.0, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
    }
}

fn touch(c: Color32, r: &Response) -> Color32 {
    if r.is_pointer_button_down_on() {
        c.gamma_multiply(0.85)
    } else if r.hovered() && r.enabled() {
        c.lerp_to_gamma(Color32::WHITE, 0.10)
    } else {
        c
    }
}

pub fn text(ui: &mut Ui, s: impl Into<String>, font: FontId, c: Color32) -> Response {
    ui.add(Label::new(RichText::new(s).font(font).color(c)).wrap())
}

/// A text on one line that ends in dots when it does not fit.
pub fn line(ui: &Ui, r: Rect, s: &str, font: FontId, c: Color32, right: bool) {
    let mut j = text::LayoutJob::simple_singleline(s.into(), font, c);
    j.wrap = text::TextWrapping::truncate_at_width(r.width());
    let g = ui.painter().layout_job(j);
    let x = if right { r.right() - g.size().x } else { r.left() };
    ui.painter().galley(pos2(x, r.center().y - g.size().y / 2.0), g, c);
}

pub enum Kind {
    Primary,
    Warn,
    Danger,
    Ghost,
    Plain,
}

pub fn button(ui: &mut Ui, s: &str, k: Kind, size: Vec2, on: bool) -> Response {
    let (fill, edge, fg) = match k {
        Kind::Primary => (ACCENT, Color32::TRANSPARENT, BG),
        Kind::Warn => (WARN, Color32::TRANSPARENT, BG),
        Kind::Danger => (RED, Color32::TRANSPARENT, Color32::WHITE),
        Kind::Ghost => (Color32::TRANSPARENT, EDGE, TEXT),
        Kind::Plain => (Color32::TRANSPARENT, Color32::TRANSPARENT, ACCENT),
    };
    let font = bold(15.5);
    let g = ui.painter().layout_no_wrap(s.into(), font, fg);
    let pad = if matches!(k, Kind::Plain) { 8.0 } else { 24.0 };
    let want = vec2(size.x.max(g.size().x + pad), size.y);
    let (r, resp) = ui.allocate_exact_size(want, if on { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, on, s));
    let (fill, fg) = if on { (touch(fill, &resp), fg) } else { (if fill == Color32::TRANSPARENT { fill } else { GREY }, if fill == Color32::TRANSPARENT { GREY } else { BG }) };
    let fill = if matches!(k, Kind::Ghost) && resp.hovered() && on { PICK } else { fill };
    ui.painter().rect(r, 8.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
    ui.painter().galley_with_override_text_color(r.center() - g.size() / 2.0, g, if matches!(k, Kind::Plain) && resp.hovered() { TEXT } else { fg });
    focus(ui, &resp, 8.0);
    if on { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }
}

/// On and off switch. `off` is the colour when it is off.
pub fn switch(ui: &mut Ui, r: Rect, id: Id, on: bool, enabled: bool, off: Color32, label: &str) -> Response {
    let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, on, label));
    let t = ui.ctx().animate_bool_with_time(id, on, 0.12);
    let track = Rect::from_center_size(pos2(r.left() + 19.0, r.center().y), vec2(38.0, 22.0));
    let mut c = off.lerp_to_gamma(ACCENT, t);
    if !enabled {
        c = c.gamma_multiply(0.5);
    }
    ui.painter().rect_filled(track, 11.0, touch(c, &resp));
    ui.painter().circle_filled(pos2(lerp(track.left() + 11.0..=track.right() - 11.0, t), track.center().y), 8.0, BG);
    if resp.has_focus() {
        ui.painter().rect_stroke(track.expand(3.0), 14.0, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
    }
    if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }
}

/// A full-width line with text on the left and a switch on the right.
pub fn switch_row(ui: &mut Ui, key: impl std::hash::Hash + std::fmt::Debug, title: &str, note: &str, on: bool) -> bool {
    let w = ui.available_width();
    let h = if note.is_empty() { 50.0 } else { 62.0 };
    let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, LINE));
    let t = r.with_max_x(r.right() - 54.0);
    if note.is_empty() {
        line(ui, t, title, medium(15.5), TEXT, false);
    } else {
        line(ui, Rect::from_min_size(t.min + vec2(0.0, 10.0), vec2(t.width(), 22.0)), title, medium(15.5), TEXT, false);
        line(ui, Rect::from_min_size(t.min + vec2(0.0, 32.0), vec2(t.width(), 20.0)), note, body(13.5), DIM, false);
    }
    switch(ui, Rect::from_min_max(pos2(r.right() - 38.0, r.top() + 5.0), r.max), ui.scope_id().with(key), on, true, GREY, title).clicked()
}

/// A group of buttons where one is chosen.
pub fn segments<T: PartialEq + Copy>(ui: &mut Ui, now: Option<T>, items: &[(T, &str)], h: f32, pad: f32, warn: Option<T>) -> Option<T> {
    let mut hit = None;
    let g: Vec<_> = items.iter().map(|(_, s)| ui.painter().layout_no_wrap((*s).into(), bold(15.5), TEXT)).collect();
    let w: f32 = g.iter().map(|g| g.size().x + pad * 2.0 + 4.0).sum::<f32>() + 4.0;
    let (all, base) = ui.allocate_exact_size(vec2(w, h + 8.0), Sense::hover());
    ui.painter().rect_filled(all, 10.0, if pad > 18.0 { CARD } else { SIDE });
    let mut x = all.left() + 4.0;
    for ((v, s), g) in items.iter().zip(g) {
        let on = now == Some(*v);
        let r = Rect::from_min_size(pos2(x, all.top() + 4.0), vec2(g.size().x + pad * 2.0, h));
        x = r.right() + 4.0;
        let resp = ui.interact(r, base.id.with(*s), Sense::click());
        resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, *s));
        let hot = on && warn == Some(*v);
        ui.painter().rect_filled(r, 7.0, if hot { WARN } else if on { RAISE } else if resp.hovered() { PICK } else { Color32::TRANSPARENT });
        ui.painter().galley_with_override_text_color(r.center() - g.size() / 2.0, g, if hot { BG } else if on { Color32::WHITE } else { SOFT });
        focus(ui, &resp, 7.0);
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            hit = Some(*v);
        }
    }
    hit
}

pub fn chip(ui: &mut Ui, s: &str, on: bool) -> bool {
    let g = ui.painter().layout_no_wrap(s.into(), medium(15.5), TEXT);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 28.0, 42.0), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, s));
    ui.painter().rect(r, 8.0, if on { RAISE } else if resp.hovered() { CARD } else { Color32::TRANSPARENT }, Stroke::new(1.0, if on { ACCENT } else { EDGE }), StrokeKind::Inside);
    ui.painter().galley(r.center() - g.size() / 2.0, g, TEXT);
    focus(ui, &resp, 8.0);
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

pub fn card<R>(ui: &mut Ui, pad: Margin, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new().fill(CARD).corner_radius(12).inner_margin(pad).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    }).inner
}

/// The NetHelmet mark, drawn so it is sharp at any size. `back` is the colour behind it.
pub fn helmet(p: &Painter, r: Rect, c: Color32, back: Color32) {
    let u = r.width() / 64.0;
    let at = |x: f32, y: f32| r.min + vec2(x, y) * u;
    let dome: Vec<Pos2> = (0..=40)
        .map(|i| {
            let a = std::f32::consts::PI * (1.0 - i as f32 / 40.0);
            at(32.0 + 23.0 * a.cos(), 40.0 - 25.0 * a.sin())
        })
        .collect();
    p.add(Shape::convex_polygon(dome, c, Stroke::NONE));
    p.rect_filled(Rect::from_min_max(at(5.0, 43.0), at(59.0, 52.0)), 3.0 * u, c);
    p.rect_filled(Rect::from_min_max(at(22.0, 7.0), at(42.0, 32.0)), 6.0 * u, back);
    p.rect_filled(Rect::from_min_max(at(25.0, 10.0), at(39.0, 29.0)), 4.0 * u, c);
}
