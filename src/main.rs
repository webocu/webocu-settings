//! WebOCU Settings: the settings panel of webocu-settings drawn by a native webOS app (Rust +
//! SDL2) instead of the web runtime. A Developer Mode app: what the TV refuses it goes again as root
//! through the Homebrew Channel, and without root the panel says so. The process stays up: Back and
//! the idle timeout hide the window, and launching the app again (the app manager's relaunch) brings it
//! back.
//!
//!   webocu-settings [params-json]                    on the TV (the app manager passes them)
//!   webocu-settings --sim <fixtures|sample> [--noroot] [--prefs file.json]   desktop simulator
//!   webocu-settings --sim ... --shot out.png [KEYS]                          one frame to a PNG
//!
//! Launch params (and env): windowType popup (default)|overlay|card (SETTINGS_WINDOW_TYPE), hide
//! minimize|window|none (SETTINGS_HIDE), probe true (SETTINGS_PROBE=1).

// Drawing helpers take a position, a size, a colour and an opacity each: more than clippy's seven.
#![allow(clippy::too_many_arguments)]

#[macro_use]
mod log;
mod clock;
#[cfg(target_arch = "arm")]
mod compat;
mod ease;
mod ident;
mod layout;
mod luna;
mod menu;
mod model;
mod paint;
mod prefs;
mod sdl;
mod strings;
mod text;
mod tv;
mod ui;

use ident::Ident;
use layout::Geom;
use menu::{MKey, Menu, Out};
use model::{Act, Ctx, View};
use prefs::Prefs;
use serde_json::Value;
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use strings::{t, tf};
use tv::{Fail, Msg, Source, SysPart, TvData};
use ui::{Cfg, Dialog, Ui, NO_TF};

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// How long the first start waits for the TV's language (as the app, then as root); English after.
const LOCALE_BUDGET: Duration = Duration::from_millis(1500);
/// The toast of Turn screen off is read before the picture goes (settings.js TOAST_READ_MS): a
/// notification raised after the panel is off wakes the backlight again on some firmwares.
const SCREEN_OFF_MS: f32 = 700.0;

#[derive(Debug, Default)]
struct Opts {
    sim: Option<String>,
    noroot: bool,
    shot: Option<(String, Vec<String>)>,
    prefs: Option<String>,
    probe: bool,
    window_type: String,
    hide: String,
}

fn parse_opts() -> Opts {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut o = Opts::default();
    let mut i = 0;
    while i < args.len() {
        let next = args.get(i + 1).cloned();
        match args[i].as_str() {
            "--sim" => {
                o.sim = Some(next.unwrap_or_else(|| "sample".into()));
                i += 1;
            }
            "--noroot" => o.noroot = true,
            "--prefs" => {
                o.prefs = next;
                i += 1;
            }
            "--shot" => {
                o.shot = Some((next.unwrap_or_else(|| "shot.png".into()), args[(i + 2).min(args.len())..].to_vec()));
                break;
            }
            "--probe" => o.probe = true,
            a if a.trim_start().starts_with('{') => {
                if let Ok(v) = serde_json::from_str::<Value>(a) {
                    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string);
                    o.probe |= v.get("probe").and_then(|x| x.as_bool()).unwrap_or(false);
                    o.window_type = s("windowType").unwrap_or(o.window_type);
                    o.hide = s("hide").unwrap_or(o.hide);
                }
            }
            _ => {}
        }
        i += 1;
    }
    o.window_type = std::env::var("SETTINGS_WINDOW_TYPE").unwrap_or(o.window_type);
    o.hide = std::env::var("SETTINGS_HIDE").unwrap_or(o.hide);
    o.probe |= std::env::var("SETTINGS_PROBE").is_ok_and(|v| v == "1");
    // A popup, as the web panel's appinfo asks for: over the app below, which keeps playing (a card
    // would take the screen and send that app to the background).
    if o.window_type.is_empty() {
        o.window_type = "popup".into();
    }
    if o.hide.is_empty() {
        o.hide = if o.window_type == "card" { "minimize" } else { "window" }.into();
    }
    o
}

/// The value of _WEBOS_WINDOW_TYPE for a short name ("card" leaves the compositor's default).
fn window_type_property(t: &str) -> Option<String> {
    match t {
        "" | "card" => None,
        s if s.starts_with("_WEBOS_") => Some(s.to_string()),
        s => Some(format!("_WEBOS_WINDOW_TYPE_{}", s.to_ascii_uppercase())),
    }
}

/// The wall clock: at the TV's offset from UTC; a fixed moment in screenshots.
fn wall_clock(fake: bool, offset: Option<i32>) -> clock::Parts {
    if fake {
        clock::parts_at(1_796_042_096, 0)
    } else {
        clock::now(offset)
    }
}

/// What a confirmed dialog does.
#[derive(Clone, Copy)]
enum Then {
    Reset,
    Power { restart: bool },
    Clone(&'static str),
}

/// What the rows need, out of Main's own fields (so that the menu and the drawing can be borrowed
/// beside it).
macro_rules! ctx {
    ($m:ident) => {
        Ctx {
            now: wall_clock($m.fake_clock, $m.offset),
            prefs: &mut $m.prefs,
            tv: &$m.tv,
            app_id: &$m.ident.id,
            version: VERSION,
            sim: $m.source.is_sim(),
        }
    };
}

/// One loader of each kind at a time (the rail passes the sections faster than the TV answers).
#[derive(Default, Clone)]
struct Busy {
    bt: Arc<AtomicBool>,
    system: Arc<AtomicBool>,
    energy: Arc<AtomicBool>,
    output: Arc<AtomicBool>,
}

struct Main {
    win: *mut sdl::Window,
    ren: *mut sdl::Renderer,
    ui: Ui,
    menu: Menu,
    source: Source,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    opts: Opts,
    ident: Ident,
    start: Instant,
    prefs: Prefs,
    geom: Geom,
    lang: &'static str,
    tv: TvData,
    busy: Busy,
    dialog: Option<(Dialog, Then)>,
    /// The window is up and the panel drawn: not minimised, not hidden.
    visible: bool,
    /// We hid the window ourselves (hide=window); a relaunch shows it again.
    window_hidden: bool,
    /// When Back asked the compositor to minimise the window (hide=minimize).
    minimize_asked: Option<f32>,
    /// Turn screen off: when the picture goes (after its toast), and whether it is off now. While it
    /// is, nothing is drawn and any key wakes it.
    screen_off_at: Option<f32>,
    screen_off: bool,
    /// The pointer moves no focus until it has really moved since the panel came up.
    pointer_guard: bool,
    guard_at: Option<(i32, i32)>,
    offset: Option<i32>,
    /// The view whose data was last read from the TV.
    loaded: Option<View>,
    last_input: f32,
    save_at: Option<f32>,
    dirty: bool,
    shown_clock: String,
    fake_clock: bool,
    frames: u64,
}

impl Main {
    fn now(&self) -> f32 {
        self.start.elapsed().as_secs_f32() * 1000.0
    }

    fn texts(&self) -> (String, String) {
        let p = wall_clock(self.fake_clock, self.offset);
        (
            clock::time_text(&p, self.prefs.choice("appTimeFormat")),
            clock::date_text(&p, self.prefs.choice("appDateFormat")),
        )
    }

    /// The settings into every part: the language, the look, where the panel stands. Saved a moment
    /// later.
    fn apply_prefs(&mut self) {
        let lang = self.prefs.language(|| luna::tv_locale(LOCALE_BUDGET));
        strings::set_language(lang);
        if lang != self.lang {
            self.lang = lang;
            self.ui.forget_texts();
        }
        let cfg = Cfg::new(&self.prefs);
        // The window no lower than the rail needs to hold every section whole: a slider moved under it
        // comes back, and more sections, the captions, the clock or the date raise it.
        let (width, left) = (self.prefs.choice("appWidth"), self.prefs.on("appSide"));
        let least = Geom::new(width, left, layout::LAYOUT_H, 0.0).min_height(
            model::rail(&self.prefs).len(),
            cfg.labels,
            cfg.clock,
            cfg.date,
        ) as i64;
        if self.prefs.num("appHeight") < least {
            self.prefs.set("appHeight", Value::from(least));
        }
        self.ui.set_cfg(cfg);
        let p = &self.prefs;
        self.geom = Geom::new(width, left, p.num("appHeight") as f32, p.num("appOffsetY") as f32);
        self.schedule_save();
        self.dirty = true;
    }

    fn schedule_save(&mut self) {
        if self.prefs.dirty && self.save_at.is_none() {
            self.save_at = Some(self.now() + 500.0);
        }
    }

    fn spawn(&self, job: impl FnOnce(&Source, &Sender<Msg>) + Send + 'static) {
        let (source, tx) = (self.source.clone(), self.tx.clone());
        std::thread::spawn(move || job(&source, &tx));
    }

    /// Reads what the view shows from the TV, when it changed (settings.js refresh / load): a section's
    /// settings, the Bluetooth devices, the System section.
    fn load_view(&mut self) {
        let view = self.menu.view();
        if self.loaded == Some(view) {
            return;
        }
        self.loaded = Some(view);
        let busy = self.busy.clone();
        match view {
            View::Section("screen") => _ = self.spawn_once(&busy.energy, |s, tx| s.read_setting("energySaving", tx)),
            View::Section("sound") => _ = self.spawn_once(&busy.output, |s, tx| s.read_setting("soundOutput", tx)),
            View::Section("bluetooth") | View::Page("bt") => self.bt_poll(false),
            View::Section("system") => _ = self.spawn_once(&busy.system, |s, tx| s.system(tx)),
            _ => {}
        }
    }

    /// A worker, unless the one before it under `flag` is still at work.
    fn spawn_once(&self, flag: &Arc<AtomicBool>, job: impl FnOnce(&Source, &Sender<Msg>) + Send + 'static) -> bool {
        if flag.swap(true, Ordering::SeqCst) {
            return false;
        }
        let flag = flag.clone();
        self.spawn(move |s, tx| {
            job(s, tx);
            flag.store(false, Ordering::SeqCst);
        });
        true
    }

    fn bt_poll(&mut self, announce: bool) {
        let flag = self.busy.bt.clone();
        if self.spawn_once(&flag, move |s, tx| s.bt_poll(announce, tx)) {
            self.tv.bt.loading = true;
            self.tv.bt.failed = false;
        }
    }

    /// What a failed request says: root was missing, or the TV said no.
    fn report(&mut self, fail: &Fail) {
        let now = self.now();
        log!("failed: {fail:?}");
        let key = match fail {
            Fail::NeedRoot(_) => "toast.needRoot",
            Fail::Exists => "toast.appExistsRemoveManually",
            Fail::Failed(_) => "toast.failed",
        };
        self.ui.toast(&t(key), false, now);
    }

    fn handle_msg(&mut self, m: Msg) {
        let now = self.now();
        match m {
            Msg::Setting(key, value) => {
                log!("{key} = {value}");
                if self.prefs.choice(key) != value.as_str() {
                    self.prefs.set(key, Value::String(value));
                    self.schedule_save();
                }
            }
            Msg::Wrote { key, value, eco, result } => match result {
                Ok(()) => {
                    log!("{key} := {value}");
                    self.prefs.set(key, Value::String(value));
                    self.schedule_save();
                    self.ui.toast(&t(if eco { "toast.energySavingSet" } else { "toast.applied" }), false, now);
                }
                Err(e) => {
                    self.report(&e);
                    // What the TV has now, rather than what was asked for.
                    self.spawn(move |s, tx| s.read_setting(key, tx));
                }
            },
            Msg::ScreenOff(Ok(())) => log!("screen off"),
            Msg::ScreenOff(Err(e)) => {
                self.screen_off = false;
                self.open_panel();
                self.report(&e);
            }
            Msg::Power(Ok(())) => {}
            Msg::Power(Err(e)) => self.report(&e),
            Msg::Bt { devices, adapter, announce } => {
                let bt = &mut self.tv.bt;
                bt.loading = false;
                bt.failed = devices.is_none();
                if devices.is_some() || bt.devices.is_none() {
                    bt.devices = devices.or(Some(Vec::new()));
                }
                bt.adapter = adapter.or(bt.adapter.take());
                if announce {
                    let list = self.tv.bt.devices.as_deref().unwrap_or(&[]);
                    let text = if self.tv.bt.failed {
                        t("toast.btFailed")
                    } else if list.is_empty() {
                        t("toast.btNone")
                    } else {
                        let (n, c) = (list.len().to_string(), list.iter().filter(|d| d.connected).count().to_string());
                        format!("{}: {}", t("toast.btUpdated"), tf("value.btCount", &[("n", &n), ("c", &c)]))
                    };
                    self.ui.toast(&text, false, now);
                }
            }
            Msg::BtToggled(result) => {
                if let Err(e) = result {
                    self.report(&e);
                }
                self.bt_poll(false);
            }
            Msg::System(part) => {
                let s = &mut self.tv.system;
                match part {
                    SysPart::Os(os) => s.os = Some(os),
                    SysPart::Device { model, firmware, uhd } => {
                        s.model = model;
                        s.firmware = firmware;
                        s.uhd = uhd;
                    }
                    SysPart::Serial(v) => s.serial = Some(v),
                    SysPart::Uptime(v) => s.uptime = Some((v, Instant::now())),
                    SysPart::Net { wifi, wired } => {
                        s.wifi = Some(wifi);
                        s.wired = Some(wired);
                    }
                    SysPart::Macs { wifi, wired } => {
                        s.wifi_mac = wifi;
                        s.wired_mac = wired;
                    }
                    SysPart::BtMac(v) => s.bt_mac = Some(v),
                    SysPart::Storage(v) => s.storage = Some(v),
                }
            }
            Msg::Offset(min) => {
                log!("UTC offset {min} min (localtime_r says {})", clock::libc_offset());
                self.offset = Some(min);
            }
            Msg::Cloned(Ok(id)) => {
                log!("installed a copy as {id}");
                self.ui.toast(&t("toast.appIdSwitchedRebootNeeded"), false, now);
            }
            Msg::Cloned(Err(Fail::Failed(why))) => {
                log!("clone failed: {why}");
                self.ui.toast(&t("toast.appIdFailed"), false, now);
            }
            Msg::Cloned(Err(e)) => self.report(&e),
        }
        self.dirty = true;
    }

    fn drain(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            self.handle_msg(m);
        }
    }

    /// Back, the yellow button, idle, a click beside the panel: the panel goes, the process stays.
    fn hide(&mut self) {
        log!("hide ({})", self.opts.hide);
        match self.opts.hide.as_str() {
            "window" => {
                unsafe { sdl::SDL_HideWindow(self.win) };
                self.window_hidden = true;
                self.background("hide");
            }
            // The compositor answers with the minimised state; until it does the panel stays drawn,
            // so a compositor that refuses leaves a working panel rather than a frozen one.
            "minimize" if !self.source.is_sim() => {
                unsafe { sdl::SDL_MinimizeWindow(self.win) };
                self.minimize_asked = Some(self.now());
            }
            "minimize" => self.background("simulator: hidden"),
            _ => {}
        }
    }

    fn background(&mut self, why: &str) {
        self.minimize_asked = None;
        if self.visible {
            log!("background ({why})");
        }
        self.visible = false;
        self.dialog = None;
        self.screen_off_at = None;
        self.ui.rest();
        if self.prefs.dirty {
            self.prefs.save();
        }
    }

    fn foreground(&mut self, why: &str) {
        if self.visible && self.ui.open_at.is_some() {
            return;
        }
        log!("foreground ({why})");
        self.visible = true;
        self.menu.reopen();
        self.open_panel();
        self.loaded = None;
        self.load_view();
        self.spawn(|s, tx| s.offset(tx));
    }

    /// The panel comes out with its entrance.
    fn open_panel(&mut self) {
        let now = self.now();
        self.pointer_guard = true;
        self.guard_at = None;
        self.last_input = now;
        self.ui.open(now);
        self.dirty = true;
    }

    /// The app manager launched us again (make tv-launch, the launcher, a key bound to the app).
    fn relaunch(&mut self) {
        log!("relaunch");
        unsafe {
            if self.window_hidden {
                sdl::SDL_ShowWindow(self.win);
                self.window_hidden = false;
            }
            sdl::SDL_RaiseWindow(self.win);
        }
        if self.screen_off {
            self.wake_screen();
        }
        self.foreground("relaunch");
    }

    /// Any key, or a click, turns the picture back on (app.js wakeScreen).
    fn wake_screen(&mut self) {
        log!("wake the screen");
        self.screen_off = false;
        self.spawn(|s, tx| s.screen(true, tx));
        self.open_panel();
    }

    fn key(&mut self, sym: i32, scancode: i32, repeat: bool) {
        let sim = self.source.is_sim();
        if sim && sym == sdl::K_R {
            self.relaunch();
            return;
        }
        if !self.visible {
            return;
        }
        self.last_input = self.now();
        if self.screen_off {
            if !repeat {
                self.wake_screen();
            }
            return;
        }
        if self.screen_off_at.is_some() {
            return;
        }
        let k = match sym {
            sdl::K_UP => MKey::Up,
            sdl::K_DOWN => MKey::Down,
            sdl::K_LEFT => MKey::Left,
            sdl::K_RIGHT => MKey::Right,
            sdl::K_RETURN | sdl::K_KP_ENTER => MKey::Ok,
            sdl::K_AC_BACK | sdl::K_ESCAPE | sdl::K_BACKSPACE => MKey::Back,
            sdl::K_M if sim => MKey::Menu,
            _ if scancode == sdl::SCANCODE_WEBOS_BACK => MKey::Back,
            _ if scancode == sdl::SCANCODE_WEBOS_YELLOW => MKey::Menu,
            _ => return,
        };
        if repeat && matches!(k, MKey::Ok | MKey::Back | MKey::Menu) {
            return;
        }
        if self.dialog.is_some() {
            self.dialog_key(k);
        } else {
            let now = self.now();
            let out = self.menu.key(k, &mut ctx!(self), now);
            self.menu_out(out);
        }
        self.dirty = true;
    }

    fn menu_pointer(&mut self, x: i32, y: i32, click: bool) {
        let now = self.now();
        let out = self.menu.pointer(x as f32, y as f32, click, &mut ctx!(self), now);
        self.menu_out(out);
    }

    /// What the panel asked for after a key or the pointer.
    fn menu_out(&mut self, out: Out) {
        self.dirty = true;
        match out {
            Out::None | Out::Moved => {}
            Out::Changed => self.apply_prefs(),
            Out::Write(key) => {
                let value = self.prefs.choice(key).to_string();
                log!("write {key} = {value}");
                self.spawn(move |s, tx| s.write_setting(key, &value, false, tx));
            }
            Out::Leave => self.hide(),
            Out::Run(act) => self.run_act(act),
        }
        self.load_view();
    }

    fn run_act(&mut self, act: Act) {
        let now = self.now();
        log!("run {act:?}");
        if let Some(question) = model::confirm(act) {
            let then = match act {
                Act::PowerOff => Then::Power { restart: false },
                Act::Restart => Then::Power { restart: true },
                _ => Then::Reset,
            };
            return self.ask(t(question), then);
        }
        match act {
            Act::ScreenOff => {
                self.ui.toast(&t("toast.screenOff"), false, now);
                self.screen_off_at = Some(now + SCREEN_OFF_MS);
            }
            Act::Eco(level) => self.spawn(move |s, tx| s.write_setting("energySaving", level, true, tx)),
            Act::BtRefresh => self.bt_poll(true),
            Act::Bt(i) => {
                let Some(dev) = self.tv.bt.devices.as_ref().and_then(|l| l.get(i)).cloned() else { return };
                self.ui.toast(
                    &t(if dev.connected { "toast.btDisconnecting" } else { "toast.btConnecting" }),
                    false,
                    now,
                );
                self.spawn(move |s, tx| s.bt_toggle(&dev, tx));
            }
            Act::Clone => {
                let id = model::current("appIdSelect", &ctx!(self));
                if id == self.ident.id {
                    self.ui.toast(&t("toast.appIdAlreadyCurrent"), false, now);
                } else {
                    self.ask(tf("tweaks.confirmSwitchAppId", &[("id", id)]), Then::Clone(id));
                }
            }
            Act::PowerOff | Act::Restart | Act::Reset => {}
        }
    }

    /// A question with Cancel (focused) and Confirm (dialog.js).
    fn ask(&mut self, text: String, then: Then) {
        let d = Dialog { text, confirm: t("dialog.confirm"), on_confirm: false, opened: self.now() };
        self.ui.dialog_btns = None;
        self.dialog = Some((d, then));
    }

    /// The dialog has every key while it is up: ◀ Cancel, ▶ Confirm, OK takes the focused one, Back
    /// cancels (dialog.js).
    fn dialog_key(&mut self, k: MKey) {
        let Some((d, then)) = &mut self.dialog else { return };
        match k {
            MKey::Left => d.on_confirm = false,
            MKey::Right => d.on_confirm = true,
            MKey::Ok => {
                let (yes, then) = (d.on_confirm, *then);
                self.dialog = None;
                if yes {
                    self.confirm(then);
                }
            }
            MKey::Back => self.dialog = None,
            _ => {}
        }
    }

    fn confirm(&mut self, then: Then) {
        let now = self.now();
        match then {
            Then::Reset => {
                self.prefs.reset();
                self.apply_prefs();
                self.ui.toast(&t("toast.reset"), false, now);
                // The cached values of the TV's settings went too: read them again.
                self.loaded = None;
                self.load_view();
            }
            Then::Power { restart } => {
                // The TV needs a few seconds before the picture goes: the balloon stays until then.
                self.ui.toast(&t(if restart { "toast.rebooting" } else { "toast.poweringOff" }), true, now);
                self.spawn(move |s, tx| s.power(restart, tx));
            }
            Then::Clone(id) => {
                // The data folder made by the app itself before root writes its log there (clone.sh).
                self.prefs.save();
                self.ui.toast(&t("toast.switchingAppId"), true, now);
                self.spawn(move |s, tx| s.clone_app(id, tx));
            }
        }
    }

    /// The pointer moved to (`x`, `y`) in the layout. A pointer that was on the screen when the panel
    /// came up moves nothing until it is moved by 4px: the TV shows it by itself over whatever row it
    /// happens to be.
    fn pointer_moved(&mut self, x: i32, y: i32) {
        if !self.visible || self.screen_off {
            return;
        }
        self.last_input = self.now();
        if self.dialog.is_some() {
            return self.dialog_pointer(x, y, false);
        }
        if self.pointer_guard {
            match self.guard_at {
                None => return self.guard_at = Some((x, y)),
                Some((gx, gy)) if (x - gx).abs() + (y - gy).abs() < 4 => return,
                _ => self.pointer_guard = false,
            }
        }
        self.menu_pointer(x, y, false);
    }

    /// A click: OK on a row, a section of the rail opened, the picture beside the panel hides the app.
    fn click(&mut self, x: i32, y: i32) {
        if !self.visible {
            return;
        }
        self.last_input = self.now();
        if self.screen_off {
            return self.wake_screen();
        }
        if self.dialog.is_some() {
            return self.dialog_pointer(x, y, true);
        }
        self.pointer_guard = false;
        log!("click {x},{y}");
        self.menu_pointer(x, y, true);
    }

    /// The pointer over the dialog: hovering a button focuses it, a click presses it, the rest of the
    /// screen does nothing.
    fn dialog_pointer(&mut self, x: i32, y: i32, click: bool) {
        let Some(confirm) = self.ui.dialog_hit(x as f32, y as f32) else { return };
        self.dialog_key(if confirm { MKey::Right } else { MKey::Left });
        if click {
            self.dialog_key(MKey::Ok);
        }
        self.dirty = true;
    }

    fn wheel(&mut self, dy: i32) {
        if !self.visible || self.dialog.is_some() || dy == 0 {
            return;
        }
        self.last_input = self.now();
        self.menu.wheel(dy, self.now());
        self.dirty = true;
    }

    fn event(&mut self, e: &sdl::Event) -> bool {
        if self.opts.probe {
            let (k, w, s, sc, c) = (e.kind(), e.window_event(), e.key_sym(), e.key_scancode(), e.user_code());
            log!("event 0x{k:x} win={w} key={s}/{sc} code={c}");
        }
        match e.kind() {
            sdl::QUIT => {
                log!("quit");
                return false;
            }
            sdl::KEYDOWN => {
                if !self.opts.probe {
                    let repeat = if e.key_repeat() { " (repeat)" } else { "" };
                    log!("key {} / scancode {}{repeat}", e.key_sym(), e.key_scancode());
                }
                self.key(e.key_sym(), e.key_scancode(), e.key_repeat());
            }
            sdl::MOUSEMOTION => self.pointer_moved(e.mouse_x(), e.mouse_y()),
            sdl::MOUSEBUTTONDOWN if e.mouse_button() == 1 => self.click(e.mouse_x(), e.mouse_y()),
            sdl::MOUSEWHEEL => self.wheel(e.wheel_y()),
            sdl::WINDOWEVENT => match e.window_event() {
                sdl::WINDOWEVENT_MINIMIZED => self.background("minimized"),
                sdl::WINDOWEVENT_RESTORED => self.foreground("restored"),
                _ => self.dirty = true,
            },
            sdl::APP_DIDENTERBACKGROUND => self.background("app background"),
            sdl::APP_DIDENTERFOREGROUND => self.foreground("app foreground"),
            sdl::USEREVENT if e.user_code() == sdl::CODE_RELAUNCH => self.relaunch(),
            sdl::WAKE => self.drain(),
            _ => {}
        }
        true
    }

    fn draw(&mut self, now: f32) {
        self.ui.tick(now);
        let (clock, date) = self.texts();
        self.ui.clear();
        if !self.screen_off {
            if self.ui.open_at.is_some() {
                let (tf, alpha) = self.ui.entrance(&self.geom, now);
                self.ui.set_tf(tf);
                self.menu.draw(&mut self.ui, &ctx!(self), self.geom, &clock, &date, now, alpha);
                self.ui.set_tf(NO_TF);
                self.ui.clip(None);
            }
            if let Some((d, _)) = &self.dialog {
                self.ui.draw_dialog(d, now);
            }
            self.ui.draw_toast(now);
        }
        if self.opts.probe {
            unsafe {
                sdl::SDL_SetRenderDrawColor(self.ren, 255, 0, 0, 90);
                sdl::SDL_RenderFillRectF(self.ren, &ui::rect(660.0, 390.0, 600.0, 300.0));
            }
        }
        self.shown_clock = clock + &date;
    }

    fn frame(&mut self) {
        let now = self.now();
        self.draw(now);
        unsafe { sdl::SDL_RenderPresent(self.ren) };
        if self.frames == 0 {
            log!("first frame");
        }
        self.frames += 1;
        self.dirty = false;
    }

    fn animating(&self, now: f32) -> bool {
        let dialog = self.dialog.as_ref().is_some_and(|(d, _)| now < d.opened + 160.0);
        self.visible && !self.screen_off && (self.menu.animating(now) || dialog || self.ui.animating(now))
    }

    /// Close when idle: no key nor pointer for that long hides the app; never while a dialog or a busy
    /// balloon is up, or while the screen is off (app.js armIdle).
    fn idle_left(&self, now: f32) -> Option<f32> {
        let waiting = self.dialog.is_some() || self.ui.busy() || self.screen_off || self.screen_off_at.is_some();
        if !self.visible || waiting || self.ui.open_at.is_none() {
            return None;
        }
        Some(self.last_input + self.prefs.choice_f32("appAutoClose") * 1000.0 - now)
    }

    /// Turn screen off, once its toast was read: everything of ours off the screen, then the call
    /// (while an overlay is painted the firmware keeps the backlight on).
    fn tick_screen_off(&mut self, now: f32) {
        if self.screen_off_at.is_some_and(|t| now >= t) {
            self.screen_off_at = None;
            self.screen_off = true;
            self.ui.hide_toast(now);
            self.ui.toast = None;
            self.dirty = true;
            self.spawn(|s, tx| s.screen(false, tx));
        }
    }

    fn run(&mut self) {
        let mut e = sdl::Event::zeroed();
        loop {
            let now = self.now();
            if self.save_at.is_some_and(|t| now >= t) {
                self.save_at = None;
                self.prefs.save();
            }
            if self.idle_left(now).is_some_and(|left| left <= 0.0) {
                log!("idle");
                self.hide();
                self.last_input = now;
            }
            self.tick_screen_off(now);
            let (clock, date) = self.texts();
            if self.visible && clock + &date != self.shown_clock {
                self.dirty = true;
            }
            if self.visible && (self.animating(now) || self.dirty) {
                self.frame();
                while unsafe { sdl::SDL_PollEvent(&mut e) } != 0 {
                    if !self.event(&e) {
                        return;
                    }
                }
                continue;
            }
            // Idle: sleep until an event, a worker's result, the clock's next second, the idle hide or
            // the screen going off.
            let mut wait = if self.visible { clock::ms_to_next_second().max(10) } else { 5000 };
            for at in [self.idle_left(now).map(|l| now + l), self.save_at, self.screen_off_at].into_iter().flatten() {
                wait = wait.min((at - now).max(10.0) as i32);
            }
            if unsafe { sdl::SDL_WaitEventTimeout(&mut e, wait) } != 0 {
                if !self.event(&e) {
                    return;
                }
                while unsafe { sdl::SDL_PollEvent(&mut e) } != 0 {
                    if !self.event(&e) {
                        return;
                    }
                }
            }
            self.drain();
            if self.minimize_asked.is_some_and(|t| self.now() - t > 1500.0) {
                log!("the compositor did not minimise the window");
                self.minimize_asked = None;
            }
        }
    }

    /// The workers' answers that are due (the simulator answers at once): taken before a frame of a
    /// screenshot.
    fn settle(&mut self, wait: Duration) {
        while let Ok(m) = self.rx.recv_timeout(wait) {
            self.handle_msg(m);
        }
    }

    /// --shot: the keys (U D L R, O = OK, B = Back, Y = the yellow button, W = wait for the TV,
    /// M<x>,<y> = the pointer, C = a click), then one frame with every transition finished, or
    /// `T<ms>` after the last key, saved as a PNG.
    fn shot(&mut self, out: &str, keys: &[String]) {
        let mut at = 0.0;
        self.ui.open(0.0);
        let mut capture = None;
        let mut pointer = (0, 0);
        let set_clock = |m: &mut Main, at: f32| m.start = Instant::now() - Duration::from_millis(at as u64);
        self.settle(Duration::from_millis(300));
        for k in keys {
            // A frame between the keys, as on the TV (the panel learns where its rows are from one).
            self.draw(at + 999.0);
            at += 1000.0;
            set_clock(self, at);
            let sym = match k.as_str() {
                "U" => sdl::K_UP,
                "D" => sdl::K_DOWN,
                "L" => sdl::K_LEFT,
                "R" => sdl::K_RIGHT,
                "O" => sdl::K_RETURN,
                "B" => sdl::K_ESCAPE,
                "Y" => sdl::K_M,
                "W" => {
                    self.settle(Duration::from_millis(1500));
                    continue;
                }
                t if t.starts_with('T') => {
                    capture = t[1..].parse::<f32>().ok();
                    continue;
                }
                t if t.starts_with('M') => {
                    if let Some((x, y)) = t[1..].split_once(',') {
                        self.pointer_guard = false;
                        pointer = (x.parse().unwrap_or(0), y.parse().unwrap_or(0));
                        self.pointer_moved(pointer.0, pointer.1);
                    }
                    continue;
                }
                "C" => {
                    self.click(pointer.0, pointer.1);
                    self.settle(Duration::from_millis(300));
                    continue;
                }
                _ => continue,
            };
            self.key(sym, 0, false);
            self.settle(Duration::from_millis(300));
            self.tick_screen_off(self.now() + SCREEN_OFF_MS);
        }
        // One frame starts what the keys asked for (the panel scrolls to its focus on a frame), the
        // next shows it done, or `T<ms>` into it.
        self.draw(at);
        set_clock(self, at + capture.unwrap_or(10_000.0));
        let now = self.now();
        self.draw(now);
        let (w, h) = (layout::LAYOUT_W as i32, layout::LAYOUT_H as i32);
        let mut img = paint::Rgba::new(w, h);
        let px = img.px.as_mut_ptr() as *mut _;
        if unsafe { sdl::SDL_RenderReadPixels(self.ren, std::ptr::null(), sdl::PIXELFORMAT_RGBA32, px, w * 4) } != 0 {
            log!("read pixels: {}", sdl::error());
            std::process::exit(1);
        }
        for p in img.px.chunks_mut(4) {
            p[3] = 255;
        }
        match paint::encode_png(&img).map(|b| std::fs::write(out, b)) {
            Ok(Ok(())) => log!("wrote {out}"),
            Ok(Err(e)) => log!("{out}: {e}"),
            Err(e) => log!("{out}: {e}"),
        }
    }
}

/// --probe: what the jail, the bus and the TV allow, into the log.
fn probe(ident: &Ident, ren: *mut sdl::Renderer, opts: &Opts) {
    let mut info = sdl::RendererInfo {
        name: std::ptr::null(),
        flags: 0,
        num_texture_formats: 0,
        texture_formats: [0; 16],
        max_texture_width: 0,
        max_texture_height: 0,
    };
    let (mut ow, mut oh) = (0, 0);
    unsafe {
        sdl::SDL_GetRendererInfo(ren, &mut info);
        sdl::SDL_GetRendererOutputSize(ren, &mut ow, &mut oh);
    }
    let name = if info.name.is_null() {
        String::new()
    } else {
        unsafe { std::ffi::CStr::from_ptr(info.name).to_string_lossy().into_owned() }
    };
    log!(
        "probe: SDL {} driver {} renderer {name} flags 0x{:x} max texture {} output {ow}x{oh} windowType {} hide {}",
        sdl::version(),
        sdl::video_driver(),
        info.flags,
        info.max_texture_width,
        opts.window_type,
        opts.hide
    );
    unsafe {
        log!("probe: uid {} gid {} pid {}", libc::getuid(), libc::getgid(), libc::getpid());
    }
    for k in ["APPID", "HOME", "XDG_RUNTIME_DIR", "WAYLAND_DISPLAY", "LD_LIBRARY_PATH", "PWD", "TZ"] {
        log!("probe: env {k}={}", std::env::var(k).unwrap_or_default());
    }
    log!("probe: exe {:?} cwd {:?} ident {ident:?}", std::env::current_exe(), std::env::current_dir());
    std::thread::spawn(move || {
        let t = Duration::from_secs(8);
        let short = |r: Result<String, String>| match r {
            Ok(s) => s.chars().take(300).collect::<String>(),
            Err(e) => format!("error: {e}"),
        };
        log!("probe: hbchannel id: {:?}", luna::root_exec("id; date; date +%z", t));
        for (uri, payload) in [
            ("luna://com.webos.settingsservice/getSystemSettings", r#"{"category":"picture","keys":["energySaving"]}"#),
            ("luna://com.webos.settingsservice/getSystemSettings", r#"{"category":"sound","keys":["soundOutput"]}"#),
            ("luna://com.webos.service.bluetooth2/adapter/getStatus", "{}"),
            ("luna://com.webos.service.systemservice/osInfo/query", r#"{"parameters":["webos_name"]}"#),
            ("luna://com.webos.service.connectionmanager/getStatus", "{}"),
        ] {
            log!("probe: {uri} {payload}: {}", short(luna::call(uri, payload, t)));
        }
        log!("probe: done");
    });
}

fn main() {
    let opts = parse_opts();
    let on_tv = opts.sim.is_none();
    let ident = if on_tv { Ident::on_tv() } else { Ident::new(ident::DEFAULT_ID.into(), ident::exe_dir()) };
    if on_tv {
        log::to_file(&ident.log);
    }
    log!(
        "WebOCU Settings {VERSION} as {} pid {} args {:?}",
        ident.id,
        std::process::id(),
        std::env::args().skip(1).collect::<Vec<_>>()
    );

    let source = match on_tv {
        true => Source::Tv { root_dir: ident.root_dir.clone(), jail_dir: ident.jail_dir.clone() },
        false => Source::sim(!opts.noroot),
    };
    if on_tv {
        // SDL-webOS registers the app with the app manager under APPID: a copy's own.
        if std::env::var_os("APPID").is_none() {
            std::env::set_var("APPID", &ident.id);
        }
        if std::env::var_os("XDG_RUNTIME_DIR").is_none() {
            std::env::set_var("XDG_RUNTIME_DIR", "/tmp/xdg");
        }
    }
    let prefs = Prefs::load(if on_tv { Some(ident.prefs.clone()) } else { opts.prefs.clone() });

    sdl::set_hint("SDL_RENDER_SCALE_QUALITY", "1");
    sdl::set_hint("SDL_WEBOS_ACCESS_POLICY_KEYS_BACK", "true");
    sdl::set_hint("SDL_VIDEO_EGL_ALLOW_TRANSPARENCY", "1");
    if let Some(prop) = window_type_property(&opts.window_type) {
        sdl::set_hint("SDL_WEBOS_WINDOW_TYPE", &prop);
        log!("window type {prop}");
    }
    if unsafe { sdl::SDL_Init(sdl::INIT_VIDEO | sdl::INIT_EVENTS) } != 0 {
        log!("SDL_Init: {}", sdl::error());
        std::process::exit(1);
    }
    // An alpha channel in the window's surface: the transparent pixels show what is under the panel.
    unsafe { sdl::SDL_GL_SetAttribute(sdl::GL_ALPHA_SIZE, 8) };
    let shot = opts.shot.is_some();
    let (w, h, flags) = match (on_tv, shot) {
        (true, _) => (1920, 1080, sdl::WINDOW_FULLSCREEN),
        (_, true) => (1920, 1080, 0),
        _ => (1280, 720, sdl::WINDOW_RESIZABLE),
    };
    let title = CString::new("WebOCU Settings").unwrap();
    let win = unsafe { sdl::SDL_CreateWindow(title.as_ptr(), 0, 0, w, h, flags) };
    if win.is_null() {
        log!("SDL_CreateWindow: {}", sdl::error());
        std::process::exit(1);
    }
    let rflags = if shot { sdl::RENDERER_SOFTWARE } else { sdl::RENDERER_ACCELERATED | sdl::RENDERER_PRESENTVSYNC };
    let mut ren = unsafe { sdl::SDL_CreateRenderer(win, -1, rflags) };
    if ren.is_null() && !shot {
        log!("accelerated renderer: {}; trying any", sdl::error());
        ren = unsafe { sdl::SDL_CreateRenderer(win, -1, 0) };
    }
    if ren.is_null() {
        log!("SDL_CreateRenderer: {}", sdl::error());
        std::process::exit(1);
    }
    let (mut ow, mut oh) = (0, 0);
    unsafe {
        sdl::SDL_RenderSetLogicalSize(ren, layout::LAYOUT_W as i32, layout::LAYOUT_H as i32);
        sdl::SDL_SetRenderDrawBlendMode(ren, sdl::BLENDMODE_BLEND);
        sdl::SDL_GetRendererOutputSize(ren, &mut ow, &mut oh);
    }
    let mut alpha = -1;
    unsafe { sdl::SDL_GL_GetAttribute(sdl::GL_ALPHA_SIZE, &mut alpha) };
    log!("SDL {} video {} window {w}x{h} alpha {alpha} type {}", sdl::version(), sdl::video_driver(), opts.window_type);

    let font_dirs: Vec<String> = match &opts.sim {
        None => vec!["/usr/share/fonts".into()],
        Some(d) => {
            vec![
                format!("{d}/fs/usr/share/fonts"),
                "/usr/share/fonts/truetype/dejavu".into(),
                "/usr/share/fonts".into(),
            ]
        }
    };
    let Some(fonts) = text::Fonts::find(&font_dirs) else {
        log!("no font in {font_dirs:?}");
        std::process::exit(1);
    };
    log!("fonts: {}", fonts.faces.iter().map(|f| f.path.as_str()).collect::<Vec<_>>().join(" / "));

    let mut ui = Ui::new(ren, fonts, Cfg::new(&prefs));
    if !on_tv {
        let b = ui::backdrop();
        ui.backdrop = sdl::Tex::from_rgba(ren, b.w, b.h, &b.px);
    }
    let (tx, rx) = channel();
    let mut tv = TvData::default();
    tv.system.resolution = format!("{ow}×{oh}");
    let mut m = Main {
        win,
        ren,
        ui,
        menu: Menu::new(),
        source,
        tx,
        rx,
        opts,
        ident,
        start: Instant::now(),
        prefs,
        geom: Geom::new("m", false, layout::DEFAULT_H, 0.0),
        lang: "",
        tv,
        busy: Busy::default(),
        dialog: None,
        visible: true,
        window_hidden: false,
        minimize_asked: None,
        screen_off_at: None,
        screen_off: false,
        pointer_guard: true,
        guard_at: None,
        offset: None,
        loaded: None,
        last_input: 0.0,
        save_at: None,
        dirty: true,
        shown_clock: String::new(),
        fake_clock: shot,
        frames: 0,
    };
    m.apply_prefs();
    m.prefs.dirty = false;
    m.save_at = None;
    if m.opts.probe {
        probe(&m.ident, ren, &m.opts);
        let text = format!("probe: windowType {} / hide {}", m.opts.window_type, m.opts.hide);
        m.ui.toast(&text, false, 0.0);
        if let Some(t) = &mut m.ui.toast {
            t.hide_at = None;
        }
    }
    m.load_view();
    if let Some((out, keys)) = m.opts.shot.clone() {
        m.shot(&out, &keys);
        return;
    }
    m.spawn(|s, tx| s.offset(tx));
    m.open_panel();
    m.run();
    log!("exit");
    if m.prefs.dirty {
        m.prefs.save();
    }
    // Textures first, while their renderer is alive: SDL_Quit destroys the renderer and frees every
    // texture it holds, and a Tex dropped after that frees one twice (it crashed in
    // GLES2_DestroyTexture on the TV).
    drop(m);
    unsafe {
        sdl::SDL_DestroyRenderer(ren);
        sdl::SDL_DestroyWindow(win);
        sdl::SDL_Quit();
    }
}
