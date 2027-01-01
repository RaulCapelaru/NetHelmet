//! The Live page: apps on the left, the helmet in the middle, countries on the right.
use super::*;
use crate::geo;
use std::collections::BTreeMap;

struct Row {
    key: String,
    name: String,
    path: String,
    say: String,
    count: usize,
    blocked: bool,
    to: BTreeMap<String, usize>,
}

fn curve(a: Pos2, b: Pos2) -> [Pos2; 4] {
    let d = (b.x - a.x) * 0.5;
    [a, pos2(a.x + d, a.y), pos2(b.x - d, b.y), b]
}

fn along(c: &[Pos2; 4], t: f32) -> Pos2 {
    let u = 1.0 - t;
    let v = c[0].to_vec2() * (u * u * u) + c[1].to_vec2() * (3.0 * u * u * t) + c[2].to_vec2() * (3.0 * u * t * t) + c[3].to_vec2() * (t * t * t);
    v.to_pos2()
}

fn width(n: usize) -> f32 {
    (2.0 + (n as f32).ln() * 2.0).min(8.0)
}

impl App {
    fn rows(&self, max: usize) -> Vec<Row> {
        let l = self.l;
        let mut on: BTreeMap<&str, Row> = BTreeMap::new();
        for c in &self.snap.conns {
            let Some(k) = &c.key else { continue };
            let r = on.entry(k).or_insert_with(|| Row { key: k.clone(), name: c.app.clone(), path: c.exe.clone(), say: explain::short(&c.exe, c.port, l).into(), count: 0, blocked: false, to: BTreeMap::new() });
            r.count += 1;
            *r.to.entry(c.cc.clone()).or_default() += 1;
        }
        // Blocked apps that tried to go online come first, newest attempt on top.
        let tried = |p: &str| self.snap.events.iter().position(|e| matches!(e.kind, EventKind::BlockedOut { .. }) && e.exe.eq_ignore_ascii_case(p)).unwrap_or(usize::MAX);
        let mut off: Vec<&AppView> = self.snap.apps.iter().filter(|a| !a.out && !on.contains_key(a.key.as_str())).collect();
        off.sort_by_key(|a| tried(&a.path));
        let mut v: Vec<Row> = on.into_values().collect();
        v.sort_by(|a, b| b.count.cmp(&a.count).then(a.name.cmp(&b.name)));
        let room = off.len().min(max.saturating_sub(v.len()).max(if max > 4 { 2 } else { 1 }));
        v.truncate(max - room);
        // By name, so rows do not jump around while the numbers change.
        v.sort_by_key(|r| r.name.to_lowercase());
        v.extend(off.into_iter().take(room).map(|a| Row {
            key: a.key.clone(),
            name: a.name.clone(),
            path: a.path.clone(),
            say: match a.why {
                Why::Profile => l.t("Blocked by profile", "Blocată de profil"),
                Why::Schedule => l.t("Blocked by schedule", "Blocată de program"),
                _ => l.t("Blocked by you", "Blocată de tine"),
            }
            .into(),
            count: 0,
            blocked: true,
            to: BTreeMap::new(),
        }));
        v
    }

    pub(super) fn live(&mut self, ui: &mut Ui) {
        let l = self.l;
        let full = ui.available_rect_before_wrap();
        let foot = 92.0;
        let board = full.with_max_y(full.bottom() - foot - 14.0);
        ui.painter().rect_filled(board, 20.0, CARD);
        let inner = board.shrink2(vec2(22.0, 16.0));

        line(ui, Rect::from_min_size(inner.min, vec2(inner.width() * 0.6, 32.0)), l.t("What is online now", "Ce este online acum"), head(30.0), TEXT, false);
        let note = self.profile_note();
        let nr = Rect::from_min_size(inner.min + vec2(0.0, 32.0), vec2(inner.width() - 200.0, 22.0));
        line(ui, nr, &note, body(15.5), SOFT, false);
        ui.interact(nr, ui.scope_id().with("note"), Sense::hover()).on_hover_text(&note);
        let mut top = ui.new_child(UiBuilder::new().max_rect(inner.with_max_y(inner.top() + 44.0)).layout(Layout::right_to_left(Align::Center)).id_salt("all"));
        if button(&mut top, l.t("All connections", "Toate conexiunile"), Kind::Ghost, vec2(0.0, 42.0), true).clicked() {
            self.page = Page::Connections;
        }

        let area = inner.with_min_y(inner.top() + 66.0);
        let max = ((area.height() + 8.0) / 58.0).floor().clamp(3.0, 9.0) as usize;
        let rows = self.rows(max);
        let lw = (area.width() * 0.27).clamp(250.0, 330.0);
        let rw = (area.width() * 0.18).clamp(150.0, 220.0);
        let hub = pos2((area.left() + lw + area.right() - rw) / 2.0, area.center().y);
        let radius = (area.height() * 0.23).clamp(52.0, 84.0);

        // Places, biggest first, with the rest in one line.
        let mut sum: BTreeMap<String, usize> = BTreeMap::new();
        for (cc, n) in rows.iter().flat_map(|r| &r.to) {
            *sum.entry(cc.clone()).or_default() += n;
        }
        let mut places: Vec<(Vec<String>, String, usize)> = sum
            .into_iter()
            .map(|(cc, n)| {
                let name = match cc.as_str() {
                    "LAN" => l.t("Your network", "Rețeaua ta"),
                    "" => l.t("Unknown place", "Loc necunoscut"),
                    c => geo::country(c, l.0).unwrap_or(l.t("Unknown place", "Loc necunoscut")),
                };
                (vec![cc.clone()], name.strip_prefix("the ").unwrap_or(name).to_string(), n)
            })
            .collect();
        places.sort_by(|a, b| b.2.cmp(&a.2).then(a.1.cmp(&b.1)));
        let most = ((area.height() / 62.0).floor() as usize).clamp(2, 6);
        if places.len() > most {
            let rest = places.split_off(most - 1);
            places.push((rest.iter().flat_map(|p| p.0.clone()).collect(), format!("{} {}", rest.len(), l.t("other places", "alte locuri")), rest.iter().map(|p| p.2).sum()));
        }

        let gap = 8.0;
        let rh = ((area.height() + gap) / rows.len().max(1) as f32 - gap).min(62.0);
        let tall = rows.len() as f32 * (rh + gap) - gap;
        let y0 = area.center().y - tall / 2.0;
        let rects: Vec<Rect> = (0..rows.len()).map(|i| Rect::from_min_size(pos2(area.left(), y0 + i as f32 * (rh + gap)), vec2(lw, rh))).collect();
        let resp: Vec<Response> = rows.iter().zip(&rects).map(|(r, b)| ui.interact(*b, ui.scope_id().with(("live", &r.key)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand)).collect();
        let hot = resp.iter().position(|r| r.hovered() || r.has_focus());

        let px = area.right() - rw;
        let ph = area.height() / places.len().max(1) as f32;
        let py = |i: usize| area.top() + ph * (i as f32 + 0.5);
        // Nothing moves while another window is in use, to save power.
        let moving = self.motion && (cfg!(not(windows)) || ui.input(|i| i.focused));
        let time = ui.input(|i| i.time) as f32;
        let p = ui.painter().clone();
        let pulse = |c: &[Pos2; 4], n: usize, seed: f32, late: f32, a: f32| {
            for k in 0..n.min(3) {
                let t = (time * 0.28 + seed + k as f32 / n.min(3) as f32 + late).fract();
                p.circle_filled(along(c, t), 3.6, Color32::WHITE.gamma_multiply(a));
            }
        };
        for (i, (r, b)) in rows.iter().zip(&rects).enumerate() {
            let c = curve(pos2(b.right(), b.center().y), hub);
            let a = if hot.is_none_or(|h| h == i) { 1.0 } else { 0.2 };
            if r.blocked {
                let pts: Vec<Pos2> = (0..=60).map(|k| along(&c, k as f32 / 60.0)).take_while(|q| q.distance(hub) > radius + 16.0).collect();
                p.extend(Shape::dashed_line(&pts, Stroke::new(2.5, WARN.gamma_multiply(a)), 7.0, 7.0));
                if let Some(e) = pts.last() {
                    for d in [vec2(5.0, 5.0), vec2(5.0, -5.0)] {
                        p.line_segment([*e - d, *e + d], Stroke::new(3.0, WARN.gamma_multiply(a)));
                    }
                }
            } else {
                p.add(epaint::CubicBezierShape::from_points_stroke(c, false, Color32::TRANSPARENT, Stroke::new(width(r.count), ACCENT.gamma_multiply(0.85 * a))));
                if moving {
                    pulse(&c, r.count, i as f32 * 0.37, 0.0, a);
                }
            }
        }
        for (i, (ccs, name, n)) in places.iter().enumerate() {
            let c = curve(hub, pos2(px, py(i)));
            let a = if hot.is_none_or(|h| ccs.iter().any(|cc| rows[h].to.contains_key(cc))) { 1.0 } else { 0.2 };
            p.add(epaint::CubicBezierShape::from_points_stroke(c, false, Color32::TRANSPARENT, Stroke::new(width(*n), ACCENT.gamma_multiply(0.85 * a))));
            if moving {
                pulse(&c, *n, i as f32 * 0.43, 0.5, a);
            }
            let t = Rect::from_center_size(pos2(px + 14.0 + (rw - 14.0) / 2.0, py(i)), vec2(rw - 14.0, 46.0));
            line(ui, t.with_max_y(t.top() + 25.0), name, bold(18.0), TEXT.gamma_multiply(a.max(0.45)), false);
            let s = if *n == 1 { l.t("1 connection", "1 conexiune").to_string() } else { format!("{n} {}", if l.0 && n % 100 >= 20 || l.0 && *n != 0 && n % 100 == 0 { "de conexiuni" } else { l.t("connections", "conexiuni") }) };
            line(ui, t.with_min_y(t.top() + 25.0), &s, body(15.0), SOFT.gamma_multiply(a.max(0.45)), false);
        }
        let ring = if self.snap.profile == Profile::Lockdown || !self.snap.firewall_on { WARN } else { ACCENT };
        p.circle(hub, radius, BG, Stroke::new(4.0, ring));
        helmet(&p, Rect::from_center_size(hub + vec2(0.0, radius * 0.04), Vec2::splat(radius * 1.35)), ring, BG);

        for ((r, b), resp) in rows.iter().zip(&rects).zip(resp) {
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{}, {}", r.name, r.say)));
            let fill = match (r.blocked, resp.hovered() || resp.has_focus()) {
                (true, false) => Color32::from_rgb(66, 40, 34),
                (true, true) => Color32::from_rgb(84, 50, 42),
                (_, true) => RAISE,
                _ => PICK,
            };
            p.rect_filled(*b, 12.0, fill);
            let ic = Rect::from_center_size(pos2(b.left() + 30.0, b.center().y), Vec2::splat(36.0));
            self.app_icon(ui, ic, &r.path, &r.name);
            let t = Rect::from_min_max(pos2(ic.right() + 12.0, b.center().y - 21.0), pos2(b.right() - if r.blocked { 12.0 } else { 44.0 }, b.center().y + 21.0));
            line(ui, t.with_max_y(b.center().y + 1.0), &r.name, bold(16.0), TEXT, false);
            line(ui, t.with_min_y(b.center().y + 1.0), &r.say, body(14.0), if r.blocked { WARN } else { SOFT }, false);
            if !r.blocked {
                line(ui, b.with_max_x(b.right() - 14.0).with_min_x(b.right() - 46.0), &r.count.to_string(), bold(17.0), ACCENT, true);
            }
            if resp.clicked() {
                self.sel = Some(r.key.clone());
                self.find.clear();
                self.filter = Filter::All;
                self.page = Page::Apps;
            }
        }
        if rows.iter().all(|r| r.blocked) {
            let t = Rect::from_min_max(pos2(px - 40.0, area.center().y - 12.0), pos2(area.right(), area.center().y + 12.0));
            line(ui, t, l.t("Nothing is online", "Nimic nu e online"), bold(17.0), SOFT, true);
        }
        if moving && rows.iter().any(|r| !r.blocked) {
            ui.ctx().request_repaint_after_secs(1.0 / 30.0);
        }

        self.cards(ui, full.with_min_y(full.bottom() - foot));
    }

    /// Score and the two most useful fixes.
    fn cards(&mut self, ui: &mut Ui, r: Rect) {
        let l = self.l;
        let gap = 14.0;
        let first = (r.width() * 0.3).clamp(280.0, 360.0);
        let rest = (r.width() - first - gap * 2.0) / 2.0;
        let a = Rect::from_min_size(r.min, vec2(first, r.height()));
        let s = self.snap.score;
        let open = ui.interact(a, ui.scope_id().with("score"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        open.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{} {s}", l.t("Safety score", "Scor de siguranță"))));
        ui.painter().rect_filled(a, 16.0, if open.hovered() || open.has_focus() { PICK } else { CARD });
        let c = if s < 70 { WARN } else { ACCENT };
        let g = ui.painter().layout_no_wrap(s.to_string(), head(64.0), c);
        let x = a.left() + 20.0 + g.size().x + 16.0;
        ui.painter().galley(pos2(a.left() + 20.0, a.center().y - g.size().y / 2.0), g, c);
        let t = Rect::from_min_max(pos2(x, a.center().y - 23.0), pos2(a.right() - 12.0, a.center().y + 23.0));
        line(ui, t.with_max_y(a.center().y), l.t("Safety score", "Scor de siguranță"), bold(16.5), TEXT, false);
        let n = self.snap.issues.len();
        let more = match n {
            0 => l.t("Well protected", "Bine protejat").to_string(),
            1 => l.t("See the last fix", "Vezi ultima remediere").into(),
            n => format!("{} {n} {}", l.t("See all", "Vezi toate cele"), l.t("fixes", "remedieri")),
        };
        line(ui, t.with_min_y(a.center().y), &more, body(15.0), SOFT, false);
        if open.clicked() {
            self.page = Page::Overview;
        }
        for (i, (_, issue)) in self.snap.issues.clone().into_iter().take(2).enumerate() {
            let b = Rect::from_min_size(pos2(a.right() + gap + i as f32 * (rest + gap), r.top()), vec2(rest, r.height()));
            ui.painter().rect_filled(b, 16.0, CARD);
            self.issue_card(ui, b, i, issue);
        }
        if n < 2 {
            let b = Rect::from_min_max(pos2(a.right() + gap + n as f32 * (rest + gap), r.top()), r.max);
            ui.painter().rect_filled(b, 16.0, CARD);
            let last = self.snap.events.first().map(|e| format!("{} {}: {}", explain::clock(e.at), e.app, explain::event(e, l)));
            let t = b.shrink2(vec2(20.0, 22.0));
            line(ui, t.with_max_y(t.center().y), l.t("Latest activity", "Activitate recentă"), bold(16.5), TEXT, false);
            line(ui, t.with_min_y(t.center().y), last.as_deref().unwrap_or(l.t("Nothing has happened yet.", "Încă nu s-a întâmplat nimic.")), body(15.0), SOFT, false);
        }
    }
}
