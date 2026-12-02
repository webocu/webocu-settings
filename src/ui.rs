//! Drawing: textures cached by what they show, the panel's background and entrance, the toast and
//! the dialog (webocu-settings source/css/app.css). The panel's rail and rows (menu.rs) draw with the
//! same primitives.

use crate::ease::{self, Glide};
use crate::layout::{self as l, Geom};
use crate::paint::{self, Colour, Layer, Rgba};
use crate::prefs::{Palette, Prefs, DANGER};
use crate::sdl::{self, FRect, Renderer, Tex};
use crate::strings::t;
use crate::text::Fonts;
use std::collections::HashMap;

/// A baked background: width, height, kind (bit 0: with the rail, bit 1: the dialog, bits 2 and 3:
/// the left and the right side square), settings generation.
pub type BackKey = (i32, i32, u8, u32);

pub const W400: usize = 0;
pub const W600: usize = 1;
pub const W700: usize = 2;

/// The panel's entrance: transform 240ms cubic-bezier(0.22, 0.61, 0.36, 1), opacity 200ms linear.
const ENTER_MS: f32 = 240.0;
const FADE_MS: f32 = 200.0;
const SPIN_MS: f32 = 900.0;
const TOAST_MS: f32 = 160.0;
const TOAST_HOLD_MS: f32 = 2000.0;
pub const WHITE: Colour = [255, 255, 255, 255];
pub const NO_TF: [f32; 5] = [0.0, 0.0, 1.0, 0.0, 0.0];

/// The settings as drawing needs them.
#[derive(Clone, Debug, PartialEq)]
pub struct Cfg {
    pub pal: Palette,
    pub effect: &'static str,
    pub bg: f32,
    pub bg_rail: f32,
    /// The whole layer's opacity (Background -> Transparency).
    pub opacity: f32,
    /// The scales of the clock and the date in the rail, 0 when off.
    pub clock: f32,
    pub date: f32,
    pub clock_accent: bool,
    pub date_accent: bool,
    pub bold: bool,
    pub labels: bool,
    pub toast_top: bool,
    pub toast_align: &'static str,
}

fn size_scale(s: &str) -> f32 {
    match s {
        "xs" => 0.8,
        "s" => 0.9,
        "l" => 1.1,
        "xl" => 1.25,
        _ => 1.0,
    }
}

impl Cfg {
    pub fn new(p: &Prefs) -> Cfg {
        let band = |format: &str, size: &str| if p.choice(format) == "off" { 0.0 } else { size_scale(p.choice(size)) };
        Cfg {
            pal: p.palette(),
            effect: p.choice("appEffect"),
            bg: p.num("appBg") as f32 / 100.0,
            bg_rail: p.num("appBgRail") as f32 / 100.0,
            opacity: (100 - p.num("appTransparency")) as f32 / 100.0,
            clock: band("appTimeFormat", "appClockSize"),
            date: band("appDateFormat", "appDateSize"),
            clock_accent: p.on("appClockColour"),
            date_accent: p.on("appDateColour"),
            bold: p.on("appClockBold"),
            labels: p.on("appRailLabels"),
            toast_top: p.on("appToastTop"),
            toast_align: p.choice("appToastAlign"),
        }
    }
}

struct Text {
    tex: Tex,
    baseline: i32,
    left: i32,
    advance: f32,
}

pub struct Toast {
    pub text: String,
    pub busy: bool,
    pub hide_at: Option<f32>,
    shown: Glide,
}

/// A question with Cancel and a red Confirm (dialog.js).
pub struct Dialog {
    pub text: String,
    pub confirm: String,
    pub on_confirm: bool,
    pub opened: f32,
}

pub struct Ui {
    ren: *mut Renderer,
    fonts: Fonts,
    pub cfg: Cfg,
    texts: HashMap<(String, u32, usize), Text>,
    shapes: HashMap<(i32, i32, i32, i32), Tex>,
    glyphs: HashMap<&'static str, Option<Tex>>,
    pics: HashMap<&'static str, Rgba>,
    backs: HashMap<BackKey, Tex>,
    /// Counts the settings that change the backgrounds, so a bake for older ones is not used.
    generation: u32,
    /// When the entrance started; None while the panel rests (hidden).
    pub open_at: Option<f32>,
    pub toast: Option<Toast>,
    /// Translation, scale and the scale's origin of what is drawn now.
    tf: [f32; 5],
    pub backdrop: Option<Tex>,
    /// The dialog's Cancel and Confirm where the last frame put them, for the pointer.
    pub dialog_btns: Option<[FRect; 2]>,
}

fn tex(ren: *mut Renderer, img: &Rgba) -> Tex {
    Tex::from_rgba(ren, img.w, img.h, &img.px).unwrap_or_else(|| {
        crate::log!("texture {}x{} failed: {}", img.w, img.h, sdl::error());
        std::process::abort()
    })
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> FRect {
    FRect { x, y, w, h }
}

/// The glyphs of the sections (tools/glyphs.sh, from the web panel's img/).
fn glyph_png(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "app" => include_bytes!("../assets/icon-app.png"),
        "bluetooth" => include_bytes!("../assets/icon-bluetooth.png"),
        "eco" => include_bytes!("../assets/icon-eco.png"),
        "power" => include_bytes!("../assets/icon-power.png"),
        "screen" => include_bytes!("../assets/icon-screen.png"),
        "sound" => include_bytes!("../assets/icon-sound.png"),
        "system" => include_bytes!("../assets/icon-system.png"),
        "tweaks" => include_bytes!("../assets/icon-tweaks.png"),
        _ => return None,
    })
}

fn pic_png(name: &str) -> &'static [u8] {
    match name {
        "pane-light" => include_bytes!("../assets/pane-light.png"),
        "rail-dark" => include_bytes!("../assets/rail-dark.png"),
        "rail-light" => include_bytes!("../assets/rail-light.png"),
        _ => include_bytes!("../assets/pane-dark.png"),
    }
}

impl Ui {
    pub fn new(ren: *mut Renderer, fonts: Fonts, cfg: Cfg) -> Ui {
        Ui {
            ren,
            fonts,
            cfg,
            texts: HashMap::new(),
            shapes: HashMap::new(),
            glyphs: HashMap::new(),
            pics: HashMap::new(),
            backs: HashMap::new(),
            generation: 0,
            open_at: None,
            toast: None,
            tf: NO_TF,
            backdrop: None,
            dialog_btns: None,
        }
    }

    /// New settings: what was baked from the old ones goes.
    pub fn set_cfg(&mut self, cfg: Cfg) {
        if cfg.pal != self.cfg.pal || cfg.bg != self.cfg.bg || cfg.bg_rail != self.cfg.bg_rail {
            self.backs.clear();
            self.generation += 1;
        }
        self.cfg = cfg;
    }

    /// The language changed: every text is drawn again.
    pub fn forget_texts(&mut self) {
        self.texts.clear();
    }

    // ---------------------------------------------------------------- primitives ---

    /// Translation, scale and the scale's origin for what is drawn next (the panel's entrance).
    pub fn set_tf(&mut self, tf: [f32; 5]) {
        self.tf = tf;
    }

    fn place(&self, r: FRect) -> FRect {
        let [dx, dy, s, ox, oy] = self.tf;
        FRect { x: ox + (r.x - ox) * s + dx, y: oy + (r.y - oy) * s + dy, w: r.w * s, h: r.h * s }
    }

    fn draw(&self, t: &Tex, r: FRect, c: Colour, alpha: f32) {
        t.draw(self.ren, self.place(r), [c[0], c[1], c[2]], c[3] as f32 / 255.0 * alpha * self.cfg.opacity);
    }

    pub fn fill(&self, r: FRect, c: Colour, alpha: f32) {
        let a = (c[3] as f32 * alpha * self.cfg.opacity).round().clamp(0.0, 255.0) as u8;
        if a > 0 {
            unsafe {
                sdl::SDL_SetRenderDrawColor(self.ren, c[0], c[1], c[2], a);
                sdl::SDL_RenderFillRectF(self.ren, &self.place(r));
            }
        }
    }

    /// A rounded rectangle in colour `c`: filled (`border` 0), or its border inside the edge.
    pub fn rrect(&mut self, r: FRect, radius: f32, border: f32, c: Colour, alpha: f32) {
        if radius <= 0.0 && border <= 0.0 {
            return self.fill(r, c, alpha);
        }
        let (w, h) = (r.w.round().max(1.0) as i32, r.h.round().max(1.0) as i32);
        let key = (w, h, (radius * 4.0) as i32, (border * 4.0) as i32);
        if !self.shapes.contains_key(&key) {
            let img = if border > 0.0 {
                paint::ring(w, h, radius, border, WHITE)
            } else {
                paint::rounded(w, h, radius, WHITE)
            };
            self.shapes.insert(key, tex(self.ren, &img));
        }
        self.draw(&self.shapes[&key], r, c, alpha);
    }

    /// The spinner: a 3px ring in `ring`, its top quarter in `top` turning once in 900ms (`turn`).
    pub fn spinner(&mut self, r: FRect, ring: Colour, top: Colour, alpha: f32, now: f32, turn: bool) {
        let s = (r.w * 2.0).round() as i32;
        let angle = if turn { ((now % SPIN_MS) / SPIN_MS * 360.0) as f64 } else { 0.0 };
        for (arc, c) in [(false, ring), (true, top)] {
            let key = (s, s, if arc { -2 } else { -1 }, 6);
            if !self.shapes.contains_key(&key) {
                let img =
                    if arc { paint::spinner(s, 6.0, [0; 4], WHITE) } else { paint::spinner(s, 6.0, WHITE, WHITE) };
                self.shapes.insert(key, tex(self.ren, &img));
            }
            let a = c[3] as f32 / 255.0 * alpha * self.cfg.opacity;
            self.shapes[&key].draw_rotated(self.ren, self.place(r), [c[0], c[1], c[2]], a, angle);
        }
    }

    fn text_tex(&mut self, s: &str, px: f32, weight: usize) -> (String, u32, usize) {
        let key = (s.to_string(), (px * 4.0) as u32, weight);
        if !self.texts.contains_key(&key) {
            if self.texts.len() > 600 {
                self.texts.clear();
            }
            let line = self.fonts.faces[weight].line(s, px);
            let t =
                Text { tex: tex(self.ren, &line.img), baseline: line.baseline, left: line.left, advance: line.advance };
            self.texts.insert(key.clone(), t);
        }
        key
    }

    pub fn measure(&self, s: &str, px: f32, weight: usize) -> f32 {
        self.fonts.faces[weight].measure(s, px)
    }

    /// Where the baseline sits in a line box `line_h` tall.
    pub fn baseline(&self, px: f32, weight: usize, line_h: f32) -> f32 {
        self.fonts.faces[weight].baseline_in(px, line_h)
    }

    /// A line of text with its pen at `x` and its baseline at `base`; returns its width.
    pub fn put(&mut self, s: &str, px: f32, weight: usize, x: f32, base: f32, c: Colour, alpha: f32) -> f32 {
        if s.is_empty() {
            return 0.0;
        }
        let key = self.text_tex(s, px, weight);
        let t = &self.texts[&key];
        let r = rect((x - t.left as f32).round(), (base - t.baseline as f32).round(), t.tex.w as f32, t.tex.h as f32);
        self.draw(&t.tex, r, c, alpha);
        t.advance
    }

    /// `s` cut with an ellipsis to fit `max` pixels (CSS text-overflow: ellipsis).
    pub fn ellipsize(&self, s: &str, px: f32, weight: usize, max: f32) -> String {
        if self.measure(s, px, weight) <= max {
            return s.to_string();
        }
        let mut cut: String = s.to_string();
        while !cut.is_empty() && self.measure(&format!("{cut}…"), px, weight) > max {
            cut.pop();
        }
        format!("{}…", cut.trim_end())
    }

    pub fn wrap(&self, s: &str, px: f32, weight: usize, max: f32) -> Vec<String> {
        s.split('\n').flat_map(|p| self.fonts.faces[weight].wrap(p, px, max)).collect()
    }

    /// A glyph of a command or a section (a 24-unit SVG rendered at 80px), tinted.
    pub fn glyph(&mut self, name: &'static str, r: FRect, c: Colour, alpha: f32) {
        if !self.glyphs.contains_key(name) {
            let t = glyph_png(name).and_then(|b| paint::decode_png(b).ok()).map(|img| tex(self.ren, &img));
            self.glyphs.insert(name, t);
        }
        if let Some(Some(t)) = self.glyphs.get(name) {
            self.draw(t, r, c, alpha);
        }
    }

    pub fn clip(&self, r: Option<FRect>) {
        let r = r.map(|r| self.place(r)).map(|r| {
            let (x, y) = (r.x.floor(), r.y.floor());
            let (w, h) = ((r.x + r.w - x).ceil().max(0.0), (r.y + r.h - y).ceil().max(0.0));
            sdl::Rect { x: x as i32, y: y as i32, w: w as i32, h: h as i32 }
        });
        unsafe {
            sdl::SDL_RenderSetClipRect(self.ren, r.as_ref().map_or(std::ptr::null(), |r| r as *const _));
        }
    }

    fn pic(&mut self, name: &'static str) -> Rgba {
        self.pics.entry(name).or_insert_with(|| paint::decode_png(pic_png(name)).unwrap_or_default()).clone()
    }

    /// The work of baking a panel's background (with a `rail` width, the settings panel: the rail's
    /// colour and picture, then the pane's), to run here or on a worker: its key and what makes the
    /// pixels. `square`: the left and the right side stand on the screen's edge.
    pub fn background_job(
        &mut self,
        w: i32,
        h: i32,
        rail: Option<i32>,
        square: (bool, bool),
    ) -> (BackKey, impl FnOnce() -> Rgba + Send) {
        let dark = self.cfg.pal.dark;
        let pane = self.pic(if dark { "pane-dark" } else { "pane-light" });
        let rail_pic = self.pic(if dark { "rail-dark" } else { "rail-light" });
        let (pal, bg, bg_rail) = (self.cfg.pal, self.cfg.bg, self.cfg.bg_rail);
        let job = move || {
            let pane_layer = |x0| Layer { x0, x1: w - 1, fill: None, pic: Some(&pane), alpha: bg };
            let layers = match rail {
                Some(rw) => {
                    vec![
                        Layer { x0: 1, x1: rw, fill: Some(pal.rail), pic: Some(&rail_pic), alpha: bg_rail },
                        pane_layer(rw + 1),
                    ]
                }
                None => vec![pane_layer(1)],
            };
            let t0 = std::time::Instant::now();
            let img = paint::panel_sides(w, h, l::RADIUS, square, pal.panel1, pal.panel2, pal.line, &layers);
            crate::log!("baked a {w}x{h} background in {} ms", t0.elapsed().as_millis());
            img
        };
        (Self::back_key(w, h, rail.is_some(), square, self.generation), job)
    }

    fn back_key(w: i32, h: i32, rail: bool, square: (bool, bool), generation: u32) -> BackKey {
        (w, h, rail as u8 | (square.0 as u8) << 2 | (square.1 as u8) << 3, generation)
    }

    /// A background baked elsewhere; one baked for older settings is dropped.
    pub fn put_background(&mut self, key: BackKey, img: &Rgba) {
        if key.3 == self.generation {
            self.backs.insert(key, tex(self.ren, img));
        }
    }

    /// A panel's background, baked here when it was not baked ahead.
    pub fn background(&mut self, r: FRect, rail: Option<i32>, square: (bool, bool), alpha: f32) {
        let (w, h) = (r.w.round() as i32, r.h.round() as i32);
        let key = Self::back_key(w, h, rail.is_some(), square, self.generation);
        if !self.backs.contains_key(&key) {
            let (key, job) = self.background_job(w, h, rail, square);
            let img = job();
            self.put_background(key, &img);
        }
        self.draw(&self.backs[&key], r, WHITE, alpha);
    }

    /// The dialog's box: the gradient of --dialog-1 to --dialog-2, radius 24, the --line border.
    fn dialog_box(&mut self, r: FRect, alpha: f32) {
        let (w, h) = (r.w.round() as i32, r.h.round() as i32);
        let key = (w, h, 2, self.generation);
        if !self.backs.contains_key(&key) {
            let pal = self.cfg.pal;
            let img = paint::panel(w, h, 24.0, pal.dialog1, pal.dialog2, pal.line, &[]);
            self.backs.insert(key, tex(self.ren, &img));
        }
        self.draw(&self.backs[&key], r, WHITE, alpha);
    }

    pub fn clear(&self) {
        unsafe {
            sdl::SDL_SetRenderDrawColor(self.ren, 0, 0, 0, 0);
            sdl::SDL_RenderClear(self.ren);
        }
        if let Some(b) = &self.backdrop {
            b.draw(self.ren, rect(0.0, 0.0, l::LAYOUT_W, l::LAYOUT_H), [255, 255, 255], 1.0);
        }
    }

    // ------------------------------------------------------------------- state ---

    /// Shows a balloon (menu.js toast / busy): a busy one stays, with the spinner, until replaced.
    pub fn toast(&mut self, text: &str, busy: bool, now: f32) {
        let mut shown = self.toast.as_ref().map(|t| t.shown).unwrap_or(Glide::new(0.0));
        shown.go(1.0, now, TOAST_MS, ease::ease_out);
        let hide_at = (!busy).then_some(now + TOAST_HOLD_MS);
        self.toast = Some(Toast { text: text.to_string(), busy, hide_at, shown });
    }

    pub fn hide_toast(&mut self, now: f32) {
        if let Some(t) = &mut self.toast {
            t.shown.go(0.0, now, TOAST_MS, ease::ease_out);
            t.hide_at = None;
            t.busy = false;
        }
    }

    pub fn busy(&self) -> bool {
        self.toast.as_ref().is_some_and(|t| t.busy)
    }

    /// The panel comes out (the entrance plays), or goes away at once (menu.js playIn / rest).
    pub fn open(&mut self, now: f32) {
        self.open_at = Some(now);
    }

    pub fn rest(&mut self) {
        self.open_at = None;
    }

    /// Where the entrance has the panel now (app.css .menu__panel, data-panel-effect): translation,
    /// scale and the scale's origin, and its opacity. The panel comes from behind the edge it stands at
    /// by default; from the other edge, the top or the bottom; or fades, or grows a little from its
    /// edge.
    pub fn entrance(&self, g: &Geom, now: f32) -> ([f32; 5], f32) {
        let Some(t0) = self.open_at else { return (NO_TF, 0.0) };
        let effect = self.cfg.effect;
        if effect == "none" {
            return (NO_TF, 1.0);
        }
        let k = 1.0 - ease::out_quart(((now - t0) / ENTER_MS).clamp(0.0, 1.0));
        let alpha = ((now - t0) / FADE_MS).clamp(0.0, 1.0);
        let (left, right) = (g.x, l::LAYOUT_W - g.x - g.w);
        let out = if g.right { 1.0 } else { -1.0 };
        let tf = match effect {
            "opposite" => [-out * (g.w + if g.right { left } else { right }) * k, 0.0, 1.0, 0.0, 0.0],
            "top" => [0.0, -(g.h + g.y) * k, 1.0, 0.0, 0.0],
            "bottom" => [0.0, (l::LAYOUT_H - g.y) * k, 1.0, 0.0, 0.0],
            "fade" => NO_TF,
            "pop" => [0.0, 0.0, 1.0 - 0.15 * k, if g.right { g.x + g.w } else { g.x }, g.y + g.h / 2.0],
            _ => [out * (g.w + if g.right { right } else { left }) * k, 0.0, 1.0, 0.0, 0.0],
        };
        (tf, alpha)
    }

    /// Whether a transition is running (the loop then draws every frame).
    pub fn animating(&self, now: f32) -> bool {
        let entrance = self.open_at.is_some_and(|t| now < t + ENTER_MS);
        let toast = self.toast.as_ref().is_some_and(|t| t.busy || t.shown.moving(now) || t.hide_at.is_some());
        entrance || toast
    }

    pub fn tick(&mut self, now: f32) {
        if let Some(t) = &mut self.toast {
            if t.hide_at.is_some_and(|h| now >= h) {
                t.hide_at = None;
                t.shown.go(0.0, now, TOAST_MS, ease::ease_out);
            }
            if t.shown.target() == 0.0 && !t.shown.moving(now) {
                self.toast = None;
            }
        }
    }

    /// The toast's box: --toast-bg with a 1px --line border.
    fn balloon(&mut self, r: FRect, radius: f32, alpha: f32) {
        let pal = self.cfg.pal;
        self.rrect(r, radius, 0.0, pal.toast, alpha);
        self.rrect(r, radius, 1.0, pal.line, alpha);
    }

    /// The balloon at the top or the bottom of the screen (#toast), with the spinner when busy.
    pub fn draw_toast(&mut self, now: f32) {
        let Some(t) = &self.toast else { return };
        let shown = t.shown.at(now, ease::ease_out);
        if shown <= 0.0 {
            return;
        }
        let (busy, text) = (t.busy, t.text.clone());
        let (px, lh) = (28.0f32, 28.0f32 * 1.3);
        let lead = if busy { 26.0 + 16.0 } else { 0.0 };
        let w = (self.measure(&text, px, W400) + lead + 2.0 * 34.0 + 2.0).ceil();
        let h = (lh + 2.0 * 18.0 + 2.0).round();
        let x = match self.cfg.toast_align {
            "left" => l::SAFE,
            "right" => l::LAYOUT_W - l::SAFE - w,
            _ => ((l::LAYOUT_W - w) / 2.0).round(),
        };
        let y = if self.cfg.toast_top {
            l::SAFE - 20.0 * (1.0 - shown)
        } else {
            l::LAYOUT_H - l::SAFE - h + 20.0 * (1.0 - shown)
        };
        self.balloon(rect(x, y, w, h), h / 2.0, shown);
        let pal = self.cfg.pal;
        let base = y + 1.0 + 18.0 + self.baseline(px, W400, lh);
        let mut pen = x + 1.0 + 34.0;
        if busy {
            // inline-block, 26px, its bottom 4px under the baseline (margin-bottom: -4px)
            self.spinner(rect(pen, base + 4.0 - 26.0, 26.0, 26.0), pal.track, pal.accent, shown, now, true);
            pen += lead;
        }
        self.put(&text, px, W400, pen, base, pal.text, shown);
    }

    /// The confirmation over everything (app.css .dialog): a scrim, a box of 860px, Cancel and a red
    /// Confirm; it comes in over 160ms.
    pub fn draw_dialog(&mut self, d: &Dialog, now: f32) {
        let pal = self.cfg.pal;
        let k = ((now - d.opened) / 160.0).clamp(0.0, 1.0);
        self.fill(rect(0.0, 0.0, l::LAYOUT_W, l::LAYOUT_H), pal.scrim, k);
        let (bw, px, lh) = (860.0, 38.0, 38.0 * 1.3);
        let lines = self.wrap(&d.text, px, W400, bw - 120.0 - 2.0);
        let (bpx, bh) = (30.0, (30.0f32 * 1.3 + 48.0).round());
        let cancel = t("dialog.cancel");
        let cw = (self.measure(&cancel, bpx, W400) + 80.0).max(260.0).ceil();
        let fw = (self.measure(&d.confirm, bpx, W400) + 80.0).max(260.0).ceil();
        let h = (57.0 + lines.len() as f32 * lh + 44.0 + bh + 45.0f32).round();
        let (x, y) = (((l::LAYOUT_W - bw) / 2.0).round(), ((l::LAYOUT_H - h) / 2.0).round());
        self.tf = [0.0, 0.0, 0.96 + 0.04 * ease::ease_out(k), x + bw / 2.0, y + h / 2.0];
        self.dialog_box(rect(x, y, bw, h), k);
        let base = self.baseline(px, W400, lh);
        for (i, s) in lines.iter().enumerate() {
            let w = self.measure(s, px, W400);
            self.put(s, px, W400, x + (bw - w) / 2.0, y + 57.0 + i as f32 * lh + base, pal.text, k);
        }
        let by = y + 57.0 + lines.len() as f32 * lh + 44.0;
        let mut bx = x + (bw - cw - 24.0 - fw) / 2.0;
        let bb = self.baseline(bpx, W400, 30.0 * 1.3);
        let mut btns = [rect(0.0, 0.0, 0.0, 0.0); 2];
        for (i, (label, w)) in [(cancel.as_str(), cw), (d.confirm.as_str(), fw)].into_iter().enumerate() {
            let b = rect(bx, by, w, bh);
            let (bg, fg, ring) =
                if i == 0 { (pal.hover, pal.text, pal.focus) } else { (pal.danger_bg, pal.danger_text, DANGER) };
            self.rrect(b, 14.0, 0.0, bg, k);
            let tw = self.measure(label, bpx, W400);
            self.put(label, bpx, W400, bx + (w - tw) / 2.0, by + 24.0 + bb, fg, k);
            if (i == 1) == d.on_confirm {
                self.rrect(b, 14.0, 3.0, ring, k);
            }
            btns[i] = b;
            bx += w + 24.0;
        }
        self.tf = NO_TF;
        self.dialog_btns = Some(btns);
    }

    /// The dialog's button under the pointer: Some(false) Cancel, Some(true) Confirm.
    pub fn dialog_hit(&self, x: f32, y: f32) -> Option<bool> {
        let inside = |r: &FRect| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
        self.dialog_btns?.iter().position(inside).map(|i| i == 1)
    }
}

/// The simulator's stand-in for the picture under the panel: warm glows over diagonal bands, as the
/// web panel paints its backdrop in a desktop browser (app.css html[data-platform="browser"]).
pub fn backdrop() -> Rgba {
    let (w, h) = (480, 270);
    let mut img = Rgba::new(w, h);
    let glows: [(f32, f32, [u8; 3], f32, f32); 3] = [
        (0.26, 0.32, [255, 148, 42], 0.38, 0.46),
        (0.68, 0.72, [214, 74, 46], 0.32, 0.44),
        (0.84, 0.14, [247, 196, 122], 0.22, 0.38),
    ];
    let diag = ((w * w + h * h) as f32).sqrt() / std::f32::consts::SQRT_2;
    for y in 0..h {
        for x in 0..w {
            let band = (((x + y) as f32 * 1920.0 / w as f32 / std::f32::consts::SQRT_2) / 40.0) as i32 % 2 == 0;
            img.set(x, y, if band { [0x24, 0x1a, 0x13, 255] } else { [0x17, 0x10, 0x0b, 255] });
            for (gx, gy, c, a, r) in glows.iter().rev() {
                let d = ((x as f32 - gx * w as f32).powi(2) + (y as f32 - gy * h as f32).powi(2)).sqrt() / diag;
                img.over(x, y, [c[0], c[1], c[2], 255], a * (1.0 - d / r).clamp(0.0, 1.0));
            }
        }
    }
    img
}
