//! The panel (webocu-settings js/menu.js, app.css .menu): a rail of sections with the clock above them
//! and the date below, and the rows of the open section, a level deeper for each submenu row. What the
//! rows are comes from model.rs; the menu draws them, moves the focus, changes the panel's own settings
//! itself and tells the caller what else to do.

use crate::ease::{self, Glide};
use crate::layout::{Geom, HEAD_H, HINT_PX};
use crate::model::{self, Act, Ctx, Info, Line, Page, Row, View};
use crate::prefs::{opt, Kind};
use crate::sdl::FRect;
use crate::strings::t;
use crate::ui::{rect, Ui, W400, W600, W700};
use serde_json::Value;

use Row::*;

/// The TV's own settings: picking a value writes it to the TV.
const TV_KEYS: [&str; 2] = ["energySaving", "soundOutput"];

/// What the caller does after a key or the pointer.
#[derive(Debug, PartialEq)]
pub enum Out {
    None,
    /// Draw again.
    Moved,
    /// One of the panel's own settings changed: apply them all.
    Changed,
    /// One of the TV's settings was picked: write it to the TV.
    Write(&'static str),
    /// Back from the rail, the yellow button, a click beside the panel: the app hides.
    Leave,
    Run(Act),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MKey {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
    Menu,
}

/// An entry of the list on screen: a row, or an option of the open select.
#[derive(Clone, Copy)]
enum Item {
    Row(Row),
    Choice(&'static str, usize),
}

pub struct Menu {
    section: &'static str,
    rail: bool,
    path: Vec<&'static Page>,
    focus: usize,
    expanded: Option<&'static str>,
    held: bool,
    scroll: Glide,
    /// Bring the focused item into view at the next frame.
    reveal: bool,
    content_h: f32,
    bar_at: f32,
    /// Where the panel was last drawn, for the pointer and the wheel.
    geom: Option<Geom>,
    /// Where the pointer can land, as last drawn: a row (its focus index) or a section of the rail.
    targets: Vec<(FRect, Option<usize>, Option<&'static str>)>,
}

/// The rows' metrics that do not change with the width.
const GROUP_H: f32 = 26.0 + 22.0 * 1.3 + 8.0;
const VALUE_PX: f32 = 28.0;

impl Menu {
    pub fn new() -> Menu {
        Menu {
            section: model::SECTIONS[0].id,
            rail: true,
            path: Vec::new(),
            focus: 0,
            expanded: None,
            held: false,
            scroll: Glide::new(0.0),
            reveal: false,
            content_h: 0.0,
            bar_at: -1e9,
            geom: None,
            targets: Vec::new(),
        }
    }

    /// Opened again: on the rail, the section it showed last.
    pub fn reopen(&mut self) {
        let section = self.section;
        *self = Menu::new();
        self.section = section;
    }

    /// What the pane shows.
    pub fn view(&self) -> View {
        match self.path.last() {
            Some(p) => View::Page(p.id),
            None => View::Section(self.section),
        }
    }

    /// The sections on the rail now; the current one is kept on it (a section switched off, or a
    /// reset, moves the panel to the first one).
    fn rail_ids(&mut self, ctx: &Ctx) -> Vec<&'static str> {
        let ids: Vec<&'static str> = model::rail(ctx.prefs).iter().map(|s| s.id).collect();
        if !ids.contains(&self.section) {
            self.enter_section(ids[0]);
        }
        ids
    }

    fn items(&self, ctx: &Ctx) -> Vec<Item> {
        let mut out = Vec::new();
        for r in model::rows(self.view(), ctx) {
            out.push(Item::Row(r));
            if let (Opt(key), Some(open)) = (r, self.expanded) {
                if key == open {
                    if let Kind::Choice(values, _, _) = opt(key).kind {
                        out.extend((0..values.len()).map(|i| Item::Choice(key, i)));
                    }
                }
            }
        }
        out
    }

    fn focusable(i: &Item) -> bool {
        !matches!(i, Item::Row(Group(_)) | Item::Row(Row::Info(_)))
    }

    /// The focused item (an index into items()), if any.
    fn current(&self, items: &[Item]) -> Option<usize> {
        items.iter().enumerate().filter(|(_, i)| Self::focusable(i)).nth(self.focus).map(|(n, _)| n)
    }

    fn focus_on(&mut self, items: &[Item], n: usize) {
        self.focus = items[..n].iter().filter(|i| Self::focusable(i)).count();
    }

    fn enter_section(&mut self, id: &'static str) {
        self.section = id;
        self.path.clear();
        self.expanded = None;
        self.held = false;
        self.focus = 0;
        self.scroll.set(0.0);
    }

    fn rows_h(&self) -> f32 {
        self.geom.map_or(500.0, |g| g.rows_h())
    }

    pub fn key(&mut self, k: MKey, ctx: &mut Ctx, now: f32) -> Out {
        if k == MKey::Menu {
            return Out::Leave;
        }
        if self.rail {
            return match k {
                MKey::Up | MKey::Down => {
                    let ids = self.rail_ids(ctx);
                    let n = ids.len();
                    let at = ids.iter().position(|s| *s == self.section).unwrap_or(0);
                    self.enter_section(ids[(at + if k == MKey::Up { n - 1 } else { 1 }) % n]);
                    Out::Moved
                }
                MKey::Right | MKey::Ok => {
                    self.rail = false;
                    self.focus = 0;
                    self.reveal = true;
                    Out::Moved
                }
                MKey::Back => Out::Leave,
                _ => Out::None,
            };
        }
        let items = self.items(ctx);
        let cur = self.current(&items);
        let count = items.iter().filter(|i| Self::focusable(i)).count();
        // A slider or a section of Widgets picked up with OK.
        if self.held {
            match (cur.map(|n| items[n]), k) {
                (Some(Item::Row(Opt(key))), MKey::Left | MKey::Right) => {
                    if let Kind::Slider(min, max, step, _) = opt(key).kind {
                        let v = ctx.prefs.num(key) + if k == MKey::Left { -step } else { step };
                        ctx.prefs.set(key, Value::from(v.clamp(min, max)));
                        return Out::Changed;
                    }
                }
                (Some(Item::Row(Widget(i))), MKey::Left | MKey::Right) => {
                    let id = model::widget(ctx.prefs, i).id;
                    ctx.prefs.set_widget_on(id, k == MKey::Right);
                    return Out::Changed;
                }
                (Some(Item::Row(Widget(i))), MKey::Up | MKey::Down) => {
                    let mut order = ctx.prefs.widget_order(&model::movable());
                    let to = if k == MKey::Up { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < order.len()) };
                    if let Some(to) = to {
                        order.swap(i, to);
                        ctx.prefs.set_widget_order(&order);
                        self.focus = if k == MKey::Up { self.focus - 1 } else { self.focus + 1 };
                        self.reveal = true;
                        return Out::Changed;
                    }
                    return Out::None;
                }
                (Some(Item::Row(Opt(_))), MKey::Up | MKey::Down) => self.held = false,
                (_, MKey::Ok | MKey::Back) => {
                    self.held = false;
                    return Out::Moved;
                }
                _ => return Out::None,
            }
        }
        match k {
            MKey::Up | MKey::Down => {
                let up = k == MKey::Up;
                if count > 0 && cur.is_some() && ((up && self.focus > 0) || (!up && self.focus + 1 < count)) {
                    self.focus = if up { self.focus - 1 } else { self.focus + 1 };
                    self.reveal = true;
                } else {
                    // Past the ends, or nothing to stand on: the page scrolls by 60% of the view.
                    let view = self.rows_h();
                    let max = (self.content_h - view).max(0.0);
                    let y = (self.scroll.target() + if up { -0.6 } else { 0.6 } * view).clamp(0.0, max);
                    self.scroll.go(y, now, 180.0, ease::ease_out);
                    self.bar_at = now;
                }
                Out::Moved
            }
            MKey::Left | MKey::Back => {
                if k == MKey::Back && self.expanded.take().is_some() {
                    return Out::Moved;
                }
                if let Some(page) = self.path.pop() {
                    // Back to the row that opened this level.
                    self.expanded = None;
                    let items = self.items(ctx);
                    let at = items.iter().position(|i| matches!(i, Item::Row(Page(p)) if std::ptr::eq(*p, page)));
                    self.focus_on(&items, at.unwrap_or(0));
                    self.scroll.set(0.0);
                    self.reveal = true;
                } else {
                    self.rail = true;
                }
                Out::Moved
            }
            MKey::Ok => match cur.map(|n| items[n]) {
                Some(Item::Row(Opt(key))) => match opt(key).kind {
                    Kind::Toggle(_) => {
                        let on = !ctx.prefs.on(key);
                        ctx.prefs.set(key, Value::Bool(on));
                        Out::Changed
                    }
                    Kind::Slider(..) => {
                        self.held = true;
                        Out::Moved
                    }
                    Kind::Choice(..) => {
                        self.expanded = if self.expanded == Some(key) { None } else { Some(key) };
                        self.reveal = true;
                        Out::Moved
                    }
                },
                Some(Item::Choice(key, i)) => {
                    let Kind::Choice(values, _, _) = opt(key).kind else { return Out::None };
                    let before = model::current(key, ctx);
                    ctx.prefs.set(key, Value::String(values[i].to_string()));
                    self.expanded = None;
                    let items = self.items(ctx);
                    let at = items.iter().position(|it| matches!(it, Item::Row(Opt(k)) if *k == key));
                    self.focus_on(&items, at.unwrap_or(0));
                    match TV_KEYS.iter().find(|k| **k == key) {
                        Some(k) if before != values[i] => Out::Write(k),
                        Some(_) => Out::Moved,
                        None => Out::Changed,
                    }
                }
                Some(Item::Row(Page(p))) => {
                    self.path.push(p);
                    self.focus = 0;
                    self.expanded = None;
                    self.scroll.set(0.0);
                    Out::Moved
                }
                Some(Item::Row(Widget(_))) => {
                    self.held = true;
                    Out::Moved
                }
                Some(Item::Row(Act(a))) => Out::Run(a),
                _ => Out::None,
            },
            _ => Out::None,
        }
    }

    /// The pointer over the panel: the focus follows it over the rows and the rail (a section under the
    /// pointer is opened, as menu.js does); a click is OK there, and beside the panel it hides the app
    /// (app.js backdrop).
    pub fn pointer(&mut self, x: f32, y: f32, click: bool, ctx: &mut Ctx, now: f32) -> Out {
        let inside = |r: &FRect| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
        let Some(g) = self.geom else { return Out::None };
        if !inside(&g.panel()) {
            return if click { Out::Leave } else { Out::None };
        }
        let Some(&(_, row, section)) = self.targets.iter().find(|(r, ..)| inside(r)) else { return Out::None };
        let before = (self.rail, self.focus, self.section, self.path.len());
        if let Some(s) = section {
            if s != self.section || !self.path.is_empty() {
                self.enter_section(s);
            }
            self.rail = true;
            if click {
                return self.key(MKey::Right, ctx, now);
            }
            return if (self.rail, self.focus, self.section, self.path.len()) != before {
                Out::Moved
            } else {
                Out::None
            };
        }
        if let Some(f) = row {
            if self.held && f != self.focus {
                self.held = false;
            }
            self.rail = false;
            self.focus = f;
            if click {
                return self.key(MKey::Ok, ctx, now);
            }
        }
        if (self.rail, self.focus, self.section, self.path.len()) != before {
            Out::Moved
        } else {
            Out::None
        }
    }

    /// The wheel scrolls the page by a quarter of the view.
    pub fn wheel(&mut self, dy: i32, now: f32) {
        let view = self.rows_h();
        let max = (self.content_h - view).max(0.0);
        let y = (self.scroll.target() - dy.signum() as f32 * 0.25 * view).clamp(0.0, max);
        self.scroll.go(y, now, 180.0, ease::ease_out);
        self.bar_at = now;
    }

    fn hint(&self, items: &[Item], ctx: &Ctx) -> String {
        let back = format!("   ·   {}", t("hint.back"));
        if self.rail {
            return t("hint.openSection") + &back;
        }
        let Some(n) = self.current(items) else { return t("hint.scroll") + &back };
        let own = match items[n] {
            Item::Row(r) => model::hint(r, ctx),
            Item::Choice(..) => String::new(),
        };
        match (self.held, items[n]) {
            (true, Item::Row(Widget(_))) => t("hint.moveWidget"),
            (true, _) => t("hint.editValue"),
            _ if !own.is_empty() => own,
            (_, Item::Choice(..)) => t("hint.pickOption") + &back,
            _ => t("hint.changeValue") + &back,
        }
    }

    pub fn animating(&self, now: f32) -> bool {
        self.scroll.moving(now) || (now - self.bar_at) < 3400.0
    }

    // ------------------------------------------------------------------ drawing ---

    /// The lines of an information block, and their heights.
    fn info_layout(ui: &Ui, g: &Geom, info: Info, ctx: &Ctx) -> Vec<(Line, f32)> {
        let lh = g.info_px * 1.3;
        model::info_lines(info, ctx)
            .into_iter()
            .map(|line| {
                let h = match &line {
                    Line::Pair(..) => lh,
                    Line::Text(s) => ui.wrap(s, g.info_px, W400, g.x1() - g.x0()).len().max(1) as f32 * lh,
                    Line::Head(_) => GROUP_H,
                };
                (line, h)
            })
            .collect()
    }

    fn height(&self, ui: &Ui, g: &Geom, item: Item, ctx: &Ctx, label_w: f32) -> f32 {
        let lh = g.label_px * 1.3;
        match item {
            Item::Row(Group(_)) => GROUP_H,
            Item::Row(Row::Info(i)) => 24.0 + Self::info_layout(ui, g, i, ctx).iter().map(|l| l.1).sum::<f32>(),
            Item::Choice(..) => g.option_h + 8.0,
            Item::Row(r) => {
                let lines = ui.wrap(&model::label(r, ctx), g.label_px, W400, label_w).len().max(1) as f32;
                if matches!(r, Opt(k) if matches!(opt(k).kind, Kind::Slider(..))) {
                    22.0 + lines * lh + 16.0 + 8.0 + 22.0
                } else {
                    g.row_h.max(lines * lh)
                }
            }
        }
    }

    /// Draws the panel with what the entrance gives it (`alpha`); `clock` and `date` are the rail's.
    pub fn draw(&mut self, ui: &mut Ui, ctx: &Ctx, g: Geom, clock: &str, date: &str, now: f32, k: f32) {
        self.geom = Some(g);
        let pal = ui.cfg.pal;
        let panel = g.panel();
        ui.background(panel, Some(g.rail_w as i32), g.square_sides(), k);
        // The rail's right edge, and the line under the pane's heading (and the clock's, when it is up).
        ui.fill(rect(g.x + g.rail_w, g.y + 1.0, 1.0, g.h - 2.0), pal.line, k);
        let clock_on = ui.cfg.clock > 0.0;
        let line_x = if clock_on { g.x + 1.0 } else { g.pane_x() };
        ui.fill(rect(line_x, g.y + HEAD_H, g.x + g.w - 1.0 - line_x, 1.0), pal.line, k);
        self.draw_rail(ui, ctx, &g, clock, date, k);

        // The heading of the pane.
        let (title, sub) = model::heading(self.view());
        let (x0, x1) = (g.x0(), g.x1());
        let w = x1 - x0;
        let line = ui.ellipsize(&title, g.title_px, W600, w);
        let b = ui.baseline(g.title_px, W600, g.title_px * 1.3);
        ui.put(&line, g.title_px, W600, x0, g.y + 1.0 + 44.0 + b, pal.text, k);
        let line = ui.ellipsize(&sub, g.sub_px, W400, w);
        let b = ui.baseline(g.sub_px, W400, g.sub_px * 1.3);
        ui.put(&line, g.sub_px, W400, x0, g.y + 1.0 + 44.0 + g.title_px * 1.3 + 8.0 + b, pal.mute, k);

        // The rows, scrolled inside their view.
        let (rows_top, rows_h, pane_x, pane_w) = (g.rows_top(), g.rows_h(), g.pane_x(), g.pane_w());
        let items = self.items(ctx);
        let cur = self.current(&items);
        let mut y = 12.0;
        let mut places = Vec::with_capacity(items.len());
        for (n, item) in items.iter().enumerate() {
            let value_w = self.value_width(ui, &g, *item, ctx);
            let h = self.height(ui, &g, *item, ctx, w - value_w);
            places.push((y, h, value_w));
            y += h;
            if matches!(item, Item::Choice(..)) && !matches!(items.get(n + 1), Some(Item::Choice(..))) {
                y += 10.0; // the list's bottom padding is 18: the last option's gap is 8 of it
            }
            if matches!(item, Item::Row(Opt(_))) && matches!(items.get(n + 1), Some(Item::Choice(..))) {
                y += 8.0;
            }
        }
        self.content_h = y + 12.0;
        let max = (self.content_h - rows_h).max(0.0);
        if std::mem::take(&mut self.reveal) {
            if let Some(n) = cur {
                // The focused row (with its open list when it fits) into view, 12px clear of the edges.
                let (top, _, _) = places[n];
                let mut bottom = top + places[n].1;
                let mut last = n;
                while matches!(items.get(last + 1), Some(Item::Choice(..))) && self.expanded.is_some() {
                    last += 1;
                }
                if last > n && places[last].0 + places[last].1 - top + 30.0 <= rows_h {
                    bottom = places[last].0 + places[last].1 + 18.0;
                }
                let mut s = self.scroll.target();
                if top - 12.0 < s {
                    s = top - 12.0;
                } else if bottom + 12.0 > s + rows_h {
                    s = bottom + 12.0 - rows_h;
                }
                let s = s.clamp(0.0, max);
                if (s - self.scroll.target()).abs() > 0.5 {
                    self.scroll.go(s, now, 180.0, ease::ease_out);
                    self.bar_at = now;
                }
            }
        }
        let scroll = self.scroll.at(now, ease::ease_out).min(max);
        ui.clip(Some(rect(pane_x, rows_top, pane_w, rows_h)));
        self.targets.retain(|t| t.2.is_some());
        let mut focus = 0;
        for (n, item) in items.iter().enumerate() {
            let (top, h, value_w) = places[n];
            let ry = rows_top + top - scroll;
            if Self::focusable(item) {
                let y0 = ry.max(rows_top);
                let y1 = (ry + h).min(rows_top + rows_h);
                if y1 > y0 {
                    self.targets.push((rect(pane_x, y0, pane_w, y1 - y0), Some(focus), None));
                }
                focus += 1;
            }
            if ry + h < rows_top || ry > rows_top + rows_h {
                continue;
            }
            let focused = cur == Some(n) && !self.rail;
            self.draw_item(ui, &g, ctx, *item, rect(pane_x, ry, pane_w, h), value_w, focused, k);
        }
        ui.clip(None);
        // The scroll bar: there only while it moves, then gone after 3 s.
        let bar = if now - self.bar_at < 3000.0 { 1.0 } else { 1.0 - ((now - self.bar_at - 3000.0) / 400.0).min(1.0) };
        if max > 0.0 && bar > 0.0 {
            let track = rect(pane_x + pane_w - 12.0, rows_top + 6.0, 6.0, rows_h - 12.0);
            ui.rrect(track, 3.0, 0.0, pal.track, k * bar);
            let share = (rows_h / self.content_h).max(0.1);
            let th = track.h * share;
            let ty = track.y + scroll / max * (track.h - th);
            ui.rrect(rect(track.x, ty, 6.0, th), 3.0, 0.0, pal.mute, k * bar);
        }
        // The hint line.
        let hint = ui.ellipsize(&self.hint(&items, ctx), HINT_PX, W400, w);
        let b = ui.baseline(HINT_PX, W400, HINT_PX * 1.3);
        ui.put(&hint, HINT_PX, W400, x0, rows_top + rows_h + 18.0 + b, pal.mute, k);
    }

    /// The rail (app.css .rail): the clock in the heading band, the sections under it, the Settings
    /// widget at the foot over a line, the date under that. A rail too short for its sections shrinks
    /// them down to an icon and its label (Geom::rail_least); the window is never lower than that holds
    /// whole (Geom::min_height), so the cut below is only a guard.
    fn draw_rail(&mut self, ui: &mut Ui, ctx: &Ctx, g: &Geom, clock: &str, date: &str, k: f32) {
        self.targets.clear();
        let pal = ui.cfg.pal;
        let (x, w) = (g.rail_x(), g.rail_w - 1.0);
        let c = ui.cfg.clone();
        let weight = if c.bold { W700 } else { W400 };
        let mut top = g.y + 1.0;
        if c.clock > 0.0 {
            let px = g.clock_px * c.clock;
            let s = ui.ellipsize(clock, px, weight, w - 16.0);
            let sw = ui.measure(&s, px, weight);
            let colour = if c.clock_accent { pal.accent } else { pal.text };
            let b = ui.baseline(px, weight, HEAD_H - 1.0);
            ui.put(&s, px, weight, x + (w - sw) / 2.0, top + b, colour, k);
            top += HEAD_H;
        }
        let mut bottom = g.y + g.h - 1.0 - crate::layout::FOOT_PAD;
        if c.date > 0.0 {
            let px = g.date_px * c.date;
            let s = ui.ellipsize(date, px, weight, w - 12.0);
            let sw = ui.measure(&s, px, weight);
            let colour = if c.date_accent { pal.accent } else { pal.mute };
            let b = ui.baseline(px, weight, px * 1.3);
            ui.put(&s, px, weight, x + (w - sw) / 2.0, bottom - px * 1.3 + b, colour, k);
            bottom -= 16.0 + px * 1.3;
        }
        // Every item gives way alike, the pinned one too (flex-shrink), down to an icon and its label.
        let item_h = if c.labels { g.item_h } else { 84.0 };
        let least = g.rail_least(c.labels);
        let rail = model::rail(ctx.prefs);
        let (movable, pinned): (Vec<_>, Vec<_>) = rail.into_iter().partition(|s| !s.pinned);
        let items_top = top + 18.0;
        let each = ((bottom - items_top) / (movable.len() + pinned.len()).max(1) as f32).clamp(least, item_h);
        let foot = bottom - pinned.len() as f32 * each;
        ui.fill(rect(x, foot, w, 1.0), pal.line, k);
        let room = foot - items_top;
        let mut places: Vec<(&model::Section, FRect)> =
            movable.iter().enumerate().map(|(i, s)| (*s, rect(x, items_top + i as f32 * each, w, each))).collect();
        places.extend(pinned.iter().enumerate().map(|(i, s)| (*s, rect(x, foot + i as f32 * each, w, each))));
        // Docked left, the marker of the active section sits in the screen's own margin: inset from
        // the overscan.
        let marker_x = if !g.right && g.square_outer { x + 10.0 } else { x };
        for (s, r) in places {
            let cut = !s.pinned && r.y + r.h > foot + 0.5;
            if cut {
                ui.clip(Some(rect(x, items_top, w, room)));
            }
            self.targets.push((r, None, Some(s.id)));
            let active = s.id == self.section;
            let focused = active && self.rail;
            let colour = if focused {
                pal.hot
            } else if active {
                pal.text
            } else {
                pal.mute
            };
            if focused {
                ui.fill(r, pal.hover, k);
            }
            if active {
                let mh = (r.h - 44.0).max(r.h * 0.4);
                ui.rrect(rect(marker_x, r.y + (r.h - mh) / 2.0, 5.0, mh), 2.5, 0.0, pal.accent, k);
            }
            let label_h = if c.labels { 6.0 + g.item_label_px * 1.3 } else { 0.0 };
            let icon_top = r.y + (r.h - (g.icon_px + label_h)) / 2.0;
            ui.glyph(s.glyph, rect(x + (w - g.icon_px) / 2.0, icon_top, g.icon_px, g.icon_px), colour, k);
            if c.labels {
                let lpx = g.item_label_px;
                let label = ui.ellipsize(&t(&format!("section.{}.short", s.id)), lpx, W400, w - 2.0 * g.item_label_pad);
                let lw = ui.measure(&label, lpx, W400);
                let b = ui.baseline(lpx, W400, lpx * 1.3);
                ui.put(&label, lpx, W400, x + (w - lw) / 2.0, icon_top + g.icon_px + 6.0 + b, colour, k);
            }
            if focused {
                // 6px off the section, closer when it is squeezed: the ring stays clear of the label.
                let pad = ((r.h - g.rail_content(c.labels)) / 2.0 - 4.0).clamp(0.0, 6.0);
                ui.rrect(rect(x + 8.0, r.y + pad, w - 16.0, r.h - 2.0 * pad), 14.0, 3.0, pal.focus, k);
            }
            if cut {
                ui.clip(None);
            }
        }
    }

    /// The widest a value at the right of a row may be: 330px, less on a narrow panel.
    fn value_max(g: &Geom) -> f32 {
        330f32.min((g.x1() - g.x0()) * 0.45)
    }

    /// The width the right side of a row takes (value, switch, chevron).
    fn value_width(&self, ui: &Ui, g: &Geom, item: Item, ctx: &Ctx) -> f32 {
        let gap = g.row_gap;
        let max = Self::value_max(g);
        match item {
            Item::Row(Opt(key)) => match opt(key).kind {
                Kind::Toggle(_) => g.toggle_w + gap,
                Kind::Slider(..) => 0.0,
                Kind::Choice(..) => {
                    let v = model::status(Opt(key), ctx).0;
                    let swatch = if key == "appAccent" { 40.0 } else { 0.0 };
                    (ui.measure(&v, VALUE_PX, W400) + swatch).min(max) + gap
                }
            },
            Item::Row(r @ Page(_)) => {
                let s = model::status(r, ctx).0;
                let w = if s.is_empty() { 0.0 } else { ui.measure(&s, VALUE_PX, W400).min(max) + 16.0 };
                w + ui.measure("›", VALUE_PX, W400) + gap
            }
            Item::Row(r @ Act(_)) => {
                let s = model::status(r, ctx).0;
                if s.is_empty() {
                    0.0
                } else {
                    ui.measure(&s, VALUE_PX, W400).min(max) + gap
                }
            }
            Item::Row(Widget(_)) => g.toggle_w + 8.0 + ui.measure("↕", VALUE_PX, W400) + gap,
            _ => 0.0,
        }
    }

    fn switch(ui: &mut Ui, g: &Geom, x: f32, cy: f32, on: bool, alpha: f32) {
        let pal = ui.cfg.pal;
        let (w, h) = (g.toggle_w, g.toggle_h);
        let knob = h - 8.0;
        ui.rrect(rect(x, cy - h / 2.0, w, h), h / 2.0, 0.0, if on { pal.accent } else { pal.track }, alpha);
        let kx = x + 4.0 + if on { w - 8.0 - knob } else { 0.0 };
        ui.rrect(rect(kx, cy - knob / 2.0, knob, knob), knob / 2.0, 0.0, pal.knob, alpha);
    }

    fn draw_info(ui: &mut Ui, g: &Geom, ctx: &Ctx, info: Info, r: FRect, k: f32) {
        let pal = ui.cfg.pal;
        let (x0, x1) = (g.x0(), g.x1());
        let px = g.info_px;
        let lh = px * 1.3;
        let b = ui.baseline(px, W400, lh);
        let mut y = r.y + 12.0;
        for (line, h) in Self::info_layout(ui, g, info, ctx) {
            match line {
                Line::Pair(head, value) => {
                    let head = format!("{head}:");
                    let hw = ui.put(&ui.ellipsize(&head, px, W600, x1 - x0), px, W600, x0, y + b, pal.text, k);
                    let room = x1 - x0 - hw - px * 0.3;
                    if room > px {
                        let v = ui.ellipsize(&value, px, W400, room);
                        ui.put(&v, px, W400, x0 + hw + px * 0.3, y + b, pal.dim, k);
                    }
                }
                Line::Text(text) => {
                    for (n, l) in ui.wrap(&text, px, W400, x1 - x0).iter().enumerate() {
                        ui.put(l, px, W400, x0, y + n as f32 * lh + b, pal.dim, k);
                    }
                }
                Line::Head(text) => {
                    let gb = ui.baseline(22.0, W400, 22.0 * 1.3);
                    ui.put(&text, 22.0, W400, x0, y + 26.0 + gb, pal.mute, k);
                }
            }
            y += h;
        }
    }

    fn draw_item(&self, ui: &mut Ui, g: &Geom, ctx: &Ctx, item: Item, r: FRect, value_w: f32, focused: bool, k: f32) {
        let pal = ui.cfg.pal;
        let held = focused && self.held;
        let (x0, x1) = (g.x0(), g.x1());
        match item {
            Item::Row(Group(key)) => {
                let b = ui.baseline(22.0, W400, 22.0 * 1.3);
                ui.put(&t(key).to_uppercase(), 22.0, W400, x0, r.y + 26.0 + b, pal.mute, k);
                return;
            }
            Item::Row(Row::Info(i)) => return Self::draw_info(ui, g, ctx, i, r, k),
            Item::Choice(key, i) => {
                let Kind::Choice(values, ..) = opt(key).kind else { return };
                let o = rect(x0, r.y, x1 - x0, g.option_h);
                let selected = model::current(key, ctx) == values[i];
                if focused {
                    ui.rrect(o, 12.0, 0.0, pal.hover, k);
                }
                let colour = if focused {
                    pal.hot
                } else if selected {
                    pal.text
                } else {
                    pal.dim
                };
                let mut x = x0 + g.option_pad;
                if key == "appAccent" {
                    Self::swatch(ui, x, o.y + g.option_h / 2.0, values[i], k);
                    x += 26.0 + 14.0;
                }
                let b = ui.baseline(g.option_px, W400, g.option_h);
                let label = ui.ellipsize(&model::value_label(key, values[i]), g.option_px, W400, x1 - x - 70.0);
                ui.put(&label, g.option_px, W400, x, o.y + b, colour, k);
                if selected {
                    let check = if focused && pal.contrast { pal.hot } else { pal.accent };
                    let cw = ui.measure("✓", 26.0, W400);
                    let cb = ui.baseline(26.0, W400, g.option_h);
                    ui.put("✓", 26.0, W400, x1 - g.option_pad - cw, o.y + cb, check, k);
                }
                if focused {
                    ui.rrect(o, 12.0, 3.0, pal.focus, k);
                }
                return;
            }
            Item::Row(_) => {}
        }
        let Item::Row(row) = item else { return };
        if focused {
            ui.fill(r, pal.hover_soft, k);
        }
        let text_colour = if focused && pal.contrast { pal.hot } else { pal.text };
        let label = model::label(row, ctx);
        let off = matches!(row, Widget(i) if {
            let s = model::widget(ctx.prefs, i);
            !ctx.prefs.widget_on(s.id, s.off_by_default)
        });
        let dim = if off { 0.5 } else { 1.0 };
        let lh = g.label_px * 1.3;
        let lines = ui.wrap(&label, g.label_px, W400, x1 - x0 - value_w);
        let slider = matches!(row, Opt(key) if matches!(opt(key).kind, Kind::Slider(..)));
        let block = lines.len().max(1) as f32 * lh;
        let top = if slider { r.y + 22.0 } else { r.y + (r.h - block) / 2.0 };
        let b = ui.baseline(g.label_px, W400, lh);
        for (n, line) in lines.iter().enumerate() {
            ui.put(line, g.label_px, W400, x0, top + n as f32 * lh + b, text_colour, k * dim);
        }
        let cy = r.y + r.h / 2.0;
        let value_colour = if focused { text_colour } else { pal.dim };
        let vb = ui.baseline(VALUE_PX, W400, VALUE_PX * 1.3);
        let max = Self::value_max(g);
        let right_text = |ui: &mut Ui, s: &str, right: f32, colour, alpha| {
            let s = ui.ellipsize(s, VALUE_PX, W400, max);
            let w = ui.measure(&s, VALUE_PX, W400);
            ui.put(&s, VALUE_PX, W400, right - w, cy - VALUE_PX * 1.3 / 2.0 + vb, colour, alpha);
            w
        };
        match row {
            Opt(key) => match opt(key).kind {
                Kind::Toggle(_) => Self::switch(ui, g, x1 - g.toggle_w, cy, ctx.prefs.on(key), k),
                Kind::Slider(min, max, _, _) => {
                    let ratio = (ctx.prefs.num(key) - min) as f32 / (max - min) as f32;
                    let track = rect(x0, top + block + 16.0, x1 - x0, 8.0);
                    ui.rrect(track, 4.0, 0.0, if held { pal.track_hot } else { pal.track }, k);
                    ui.rrect(rect(track.x, track.y, track.w * ratio, 8.0), 4.0, 0.0, pal.accent, k);
                    let d = if held { 32.5 } else { 26.0 };
                    let kx = track.x + track.w * ratio;
                    ui.rrect(rect(kx - d / 2.0, track.y + 4.0 - d / 2.0, d, d), d / 2.0, 0.0, pal.knob, k);
                }
                Kind::Choice(..) => {
                    let s = model::status(row, ctx).0;
                    let w = right_text(ui, &s, x1, value_colour, k);
                    if key == "appAccent" {
                        Self::swatch(ui, x1 - w - 14.0 - 26.0, cy, ctx.prefs.choice(key), k);
                    }
                }
            },
            Page(_) => {
                let chevron = ui.measure("›", VALUE_PX, W400);
                let colour = if focused { pal.text } else { pal.mute };
                ui.put("›", VALUE_PX, W400, x1 - chevron, cy - VALUE_PX * 1.3 / 2.0 + vb, colour, k);
                let s = model::status(row, ctx).0;
                if !s.is_empty() {
                    right_text(ui, &s, x1 - chevron - 16.0, value_colour, k);
                }
            }
            Act(_) => {
                let (s, on) = model::status(row, ctx);
                if !s.is_empty() {
                    right_text(ui, &s, x1, if on { pal.accent } else { value_colour }, k);
                }
            }
            Widget(i) => {
                let arrows = ui.measure("↕", VALUE_PX, W400);
                let colour = if held { pal.accent } else { pal.mute };
                ui.put("↕", VALUE_PX, W400, x1 - arrows, cy - VALUE_PX * 1.3 / 2.0 + vb, colour, k * dim);
                let s = model::widget(ctx.prefs, i);
                let on = ctx.prefs.widget_on(s.id, s.off_by_default);
                Self::switch(ui, g, x1 - arrows - 8.0 - g.toggle_w, cy, on, k);
            }
            _ => {}
        }
        if focused {
            let ring = if held { pal.accent } else { pal.focus };
            let inset = g.pane_pad - 16.0;
            ui.rrect(rect(g.pane_x() + inset, r.y + 6.0, g.pane_w() - 2.0 * inset, r.h - 12.0), 14.0, 3.0, ring, k);
        }
    }

    fn swatch(ui: &mut Ui, x: f32, cy: f32, accent: &str, k: f32) {
        let c = crate::prefs::accent_rgb(accent);
        let r = rect(x, cy - 13.0, 26.0, 26.0);
        ui.rrect(r, 13.0, 0.0, c, k);
        ui.rrect(r, 13.0, 1.0, ui.cfg.pal.line, k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::{Prefs, ACCENT_NAMES};
    use crate::tv::TvData;

    fn ctx<'a>(prefs: &'a mut Prefs, tv: &'a TvData) -> Ctx<'a> {
        Ctx { now: crate::clock::parts_at(0, 0), prefs, tv, app_id: crate::ident::DEFAULT_ID, version: "0", sim: true }
    }

    /// Walks the rail to section `id`.
    fn to_section(m: &mut Menu, c: &mut Ctx, id: &str) {
        for _ in 0..10 {
            if m.section == id {
                return;
            }
            m.key(MKey::Down, c, 0.0);
        }
        panic!("no section {id} on the rail");
    }

    #[test]
    fn rail_rows_and_back() {
        let (mut p, tv) = (Prefs::load(None), TvData::default());
        let mut c = ctx(&mut p, &tv);
        let mut m = Menu::new();
        assert_eq!(m.view(), View::Section("screen"));
        assert_eq!(m.key(MKey::Down, &mut c, 0.0), Out::Moved);
        assert_eq!(m.section, "sound", "eco is off the rail on a fresh install");
        assert_eq!(m.key(MKey::Up, &mut c, 0.0), Out::Moved);
        assert_eq!(m.key(MKey::Up, &mut c, 0.0), Out::Moved, "the rail wraps");
        assert_eq!(m.section, "app");
        assert_eq!(m.key(MKey::Back, &mut c, 0.0), Out::Leave, "Back on the rail leaves");
        assert_eq!(m.key(MKey::Menu, &mut c, 0.0), Out::Leave);
    }

    #[test]
    fn toggles_choices_and_pages() {
        let (mut p, tv) = (Prefs::load(None), TvData::default());
        let mut c = ctx(&mut p, &tv);
        let mut m = Menu::new();
        to_section(&mut m, &mut c, "app");
        m.key(MKey::Right, &mut c, 0.0);
        m.key(MKey::Down, &mut c, 0.0);
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Moved, "Theme opens");
        assert_eq!(m.view(), View::Page("theme"));
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Changed, "Dark mode flips");
        assert!(!c.prefs.on("appDarkMode"));
        m.key(MKey::Down, &mut c, 0.0);
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Moved, "Accent opens its list");
        m.key(MKey::Down, &mut c, 0.0); // the first colour
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Changed);
        assert_eq!(c.prefs.choice("appAccent"), ACCENT_NAMES[0]);
        assert!(m.expanded.is_none());
        assert_eq!(m.key(MKey::Back, &mut c, 0.0), Out::Moved, "back to the Settings widget");
        assert_eq!(m.view(), View::Section("app"));
        assert_eq!(m.focus, 2, "on the row that opened the page");
        assert_eq!(m.key(MKey::Left, &mut c, 0.0), Out::Moved);
        assert!(m.rail);
    }

    #[test]
    fn a_tv_setting_is_written() {
        let (mut p, tv) = (Prefs::load(None), TvData::default());
        let mut c = ctx(&mut p, &tv);
        let mut m = Menu::new();
        m.key(MKey::Right, &mut c, 0.0);
        m.key(MKey::Ok, &mut c, 0.0); // Energy saving opens its list: auto off min med max
        m.key(MKey::Down, &mut c, 0.0);
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Write("energySaving"));
        assert_eq!(c.prefs.choice("energySaving"), "off");
        m.key(MKey::Ok, &mut c, 0.0);
        m.key(MKey::Down, &mut c, 0.0);
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Moved, "the same value again: nothing to write");
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Run(Act::ScreenOff));
    }

    #[test]
    fn sliders_and_widgets() {
        let (mut p, tv) = (Prefs::load(None), TvData::default());
        let mut c = ctx(&mut p, &tv);
        let mut m = Menu::new();
        to_section(&mut m, &mut c, "app");
        m.key(MKey::Right, &mut c, 0.0);
        for _ in 0..3 {
            m.key(MKey::Down, &mut c, 0.0);
        }
        m.key(MKey::Ok, &mut c, 0.0); // Background
        assert_eq!(m.view(), View::Page("bg"));
        m.key(MKey::Ok, &mut c, 0.0); // pick up the slider
        assert_eq!(m.key(MKey::Right, &mut c, 0.0), Out::Changed);
        assert_eq!(c.prefs.num("appBg"), 20);
        m.key(MKey::Ok, &mut c, 0.0);
        assert!(!m.held);
        m.key(MKey::Back, &mut c, 0.0);
        m.key(MKey::Down, &mut c, 0.0); // Close when idle
        m.key(MKey::Down, &mut c, 0.0); // Panel
        m.key(MKey::Down, &mut c, 0.0); // Widgets
        m.key(MKey::Ok, &mut c, 0.0);
        assert_eq!(m.view(), View::Page("widgets"));
        // Captions, then the sections in their order: screen, eco...
        m.key(MKey::Down, &mut c, 0.0);
        m.key(MKey::Down, &mut c, 0.0);
        m.key(MKey::Ok, &mut c, 0.0);
        assert!(m.held);
        assert_eq!(m.key(MKey::Right, &mut c, 0.0), Out::Changed, "eco onto the rail");
        assert!(c.prefs.widget_on("eco", true));
        assert_eq!(m.key(MKey::Up, &mut c, 0.0), Out::Changed, "eco before screen");
        assert_eq!(c.prefs.widget_order(&model::movable())[..2], ["eco", "screen"]);
        assert_eq!(m.focus, 1, "the focus moves with the section");
        assert_eq!(m.key(MKey::Up, &mut c, 0.0), Out::None, "first already");
        let rail: Vec<&str> = model::rail(c.prefs).iter().map(|s| s.id).collect();
        assert_eq!(rail, ["eco", "screen", "sound", "power", "system", "app"]);
    }

    #[test]
    fn a_section_switched_off_is_left() {
        let (mut p, tv) = (Prefs::load(None), TvData::default());
        let mut c = ctx(&mut p, &tv);
        let mut m = Menu::new();
        to_section(&mut m, &mut c, "power");
        c.prefs.set_widget_on("power", false);
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(m.section, "sound", "back to the first section, then on from there");
    }
}
