//! The settings: one table of every option (the web panel's storage key, its kind, default and
//! labels) and the values the user chose, kept as JSON in the app's data folder on the TV
//! (/media/developer is writable from the Developer Mode jail and outlives a reinstall). Two of the
//! options are the TV's own (energySaving, soundOutput): the table keeps the last value read from the
//! TV, so the row has something to show before the TV answers, as the web panel's store does.

use crate::paint::Colour;
use serde_json::{Map, Value};

pub enum Kind {
    Toggle(bool),
    /// The values, the default, and how a value is labelled: the key `<prefix>.<value>`, or "" for
    /// the value itself, or a special the menu fills in: "#time", "#date", "#upper", "#output", "#appid".
    Choice(&'static [&'static str], &'static str, &'static str),
    /// min, max, step, default
    Slider(i64, i64, i64, i64),
}

pub struct Opt {
    pub key: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub kind: Kind,
}

pub const SIZES: &[&str] = &["xs", "s", "m", "l", "xl"];
pub const TIME_FORMATS: &[&str] = &["off", "24h", "24hn", "12h"];
pub const DATE_FORMATS: &[&str] =
    &["off", "wday", "dmy", "mdy", "ymd", "dmon", "dmonwd", "dm", "wdaydm", "wdaynum", "dlong"];
pub const EFFECTS: &[&str] = &["edge", "opposite", "top", "bottom", "fade", "pop", "none"];
/// Tweaks -> Switch app ID: this app's own ID first, then the apps a copy may stand in for (the web
/// panel's list, settings.js buildSwitchAppIdItems).
pub const APP_IDS: &[&str] = &[
    crate::ident::DEFAULT_ID,
    "amazon",
    "netflix",
    "ivi",
    "yota.play",
    "com.685631.3411",
    "com.huawei.app.webos.mts.tv.production",
    "vkvideo",
];

macro_rules! opt {
    ($key:literal, $label:literal, $hint:literal, $kind:expr) => {
        Opt { key: $key, label: $label, hint: $hint, kind: $kind }
    };
}
use Kind::*;

/// The app's languages; `auto` is the TV's (Prefs::language).
pub const LANGUAGES: &[&str] = &["auto", "en", "ru", "de", "es", "fr", "pl", "sr", "uk"];

/// Where Prefs::language keeps the TV's language it found, not an option of its own.
const TV_LANGUAGE: &str = "tvLanguage";

pub static OPTS: &[Opt] = &[
    // The TV's settings (Screen, Sound): read from it and written to it.
    opt!(
        "energySaving",
        "screen.energySaving",
        "screen.energySaving.hint",
        Choice(&["auto", "off", "min", "med", "max"], "auto", "energy")
    ),
    opt!(
        "soundOutput",
        "sound.output",
        "sound.output.hint",
        Choice(&["external_arc", "bt_soundbar", "external_optical", "tv_speaker"], "tv_speaker", "#output")
    ),
    // The panel's own (Settings widget).
    opt!("appLanguage", "app.language", "app.language.hint", Choice(LANGUAGES, "auto", "lang")),
    opt!("appTimeFormat", "app.timeFormat", "app.timeFormat.hint", Choice(TIME_FORMATS, "24h", "#time")),
    opt!("appClockSize", "app.clockSize", "", Choice(SIZES, "m", "#upper")),
    opt!("appDateFormat", "app.dateFormat", "app.dateFormat.hint", Choice(DATE_FORMATS, "wday", "#date")),
    opt!("appDateSize", "app.dateSize", "", Choice(SIZES, "m", "#upper")),
    opt!("appClockColour", "app.clockColour", "app.clockColour.hint", Toggle(true)),
    opt!("appDateColour", "app.dateColour", "app.dateColour.hint", Toggle(true)),
    opt!("appClockBold", "app.clockBold", "app.clockBold.hint", Toggle(true)),
    opt!("appAutoClose", "app.autoClose", "app.autoClose.hint", Choice(&["5", "10", "20", "30", "60"], "30", "")),
    opt!("appDarkMode", "app.darkMode", "app.darkMode.hint", Toggle(true)),
    opt!("appContrast", "app.contrast", "app.contrast.hint", Toggle(false)),
    opt!("appAccent", "app.accent", "app.accent.hint", Choice(ACCENT_NAMES, "magenta", "accent")),
    opt!("appBg", "app.bg", "app.bg.hint", Slider(0, 100, 10, 10)),
    opt!("appBgRail", "app.bgRail", "app.bgRail.hint", Slider(0, 100, 10, 10)),
    opt!("appTransparency", "app.transparency", "app.transparency.hint", Slider(0, 70, 5, 0)),
    // The panel on the screen: the web panel's width (as five sizes), edge and entrance, its height and
    // its offset from the top (the web panel's insets are not here). The panel stands on its edge.
    opt!("appWidth", "app.width", "app.width.hint", Choice(SIZES, "m", "#upper")),
    opt!("appSide", "app.side", "app.side.hint", Toggle(false)),
    opt!("appHeight", "app.height", "app.height.hint", Slider(340, 1080, 10, 830)),
    opt!("appOffsetY", "app.offsetY", "app.offsetY.hint", Slider(0, 740, 10, 0)),
    opt!("appEffect", "app.effect", "app.effect.hint", Choice(EFFECTS, "edge", "app.effect")),
    opt!("appToastTop", "app.toastTop", "app.toastTop.hint", Toggle(true)),
    opt!(
        "appToastAlign",
        "app.toastAlign",
        "app.toastAlign.hint",
        Choice(&["left", "center", "right"], "center", "align")
    ),
    opt!("appRailLabels", "widgets.labels", "widgets.labels.hint", Toggle(true)),
    opt!("appIdSelect", "tweaks.appId", "", Choice(APP_IDS, crate::ident::DEFAULT_ID, "#appid")),
];

pub fn opt(key: &str) -> &'static Opt {
    OPTS.iter().find(|o| o.key == key).unwrap_or_else(|| panic!("no option {key}"))
}

pub const ACCENT_NAMES: &[&str] = &[
    "red", "orange", "amber", "yellow", "lime", "green", "emerald", "teal", "cyan", "azure", "blue", "violet",
    "purple", "orchid", "magenta", "pink", "gray", "silver", "slate", "white", "black", "crimson", "gold", "mint",
    "sky", "indigo", "rose", "coral",
];
const ACCENT_RGB: [u32; 28] = [
    0xff3b30, 0xff7a1a, 0xffab00, 0xffd400, 0xc6e300, 0x3ddc57, 0x00c88a, 0x00bfae, 0x00d5ff, 0x1f8dff, 0x4560ff,
    0x7a5cff, 0xa855f7, 0xd946ef, 0xf21b9c, 0xff5c8a, 0x9ca3af, 0xd1d5db, 0x64748b, 0xf5f5f5, 0x1f1f1f, 0xdc2626,
    0xf59e0b, 0x10b981, 0x0ea5e9, 0x6366f1, 0xf43f5e, 0xfb7185,
];

pub fn accent_rgb(name: &str) -> Colour {
    let i = ACCENT_NAMES.iter().position(|n| *n == name).unwrap_or(14);
    let v = ACCENT_RGB[i];
    [(v >> 16) as u8, (v >> 8) as u8, v as u8, 255]
}

/// The colours of a theme (the web panel's CSS variables, the same as the web dock's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub panel1: Colour,
    pub panel2: Colour,
    pub rail: Colour,
    pub text: Colour,
    pub dim: Colour,
    pub mute: Colour,
    pub hot: Colour,
    pub line: Colour,
    pub focus: Colour,
    pub hover: Colour,
    pub hover_soft: Colour,
    pub track: Colour,
    pub track_hot: Colour,
    pub knob: Colour,
    pub dialog1: Colour,
    pub dialog2: Colour,
    pub scrim: Colour,
    pub toast: Colour,
    pub hint_soft: Colour,
    pub danger_bg: Colour,
    pub danger_text: Colour,
    pub accent: Colour,
    pub dark: bool,
    pub contrast: bool,
}

pub const DANGER: Colour = [0xe0, 0x57, 0x4d, 255];

const fn a(r: u8, g: u8, b: u8, alpha: f32) -> Colour {
    [r, g, b, (alpha * 255.0 + 0.5) as u8]
}

impl Palette {
    pub fn new(dark: bool, contrast: bool, accent: Colour) -> Palette {
        let (k, w) = ([0, 0, 0, 255], [255, 255, 255, 255]);
        let mut p = match (dark, contrast) {
            (true, false) => Palette {
                panel1: a(16, 20, 28, 0.94),
                panel2: a(10, 13, 19, 0.97),
                rail: a(8, 10, 15, 0.6),
                text: [0xf2, 0xf5, 0xf9, 255],
                dim: [0x9a, 0xa4, 0xb4, 255],
                mute: [0x66, 0x70, 0x7f, 255],
                hot: w,
                line: a(255, 255, 255, 0.08),
                focus: w,
                hover: a(255, 255, 255, 0.1),
                hover_soft: a(255, 255, 255, 0.08),
                track: a(255, 255, 255, 0.2),
                track_hot: a(255, 255, 255, 0.32),
                knob: w,
                dialog1: [0x15, 0x1a, 0x24, 255],
                dialog2: [0x0d, 0x11, 0x17, 255],
                scrim: a(3, 5, 8, 0.62),
                toast: a(5, 7, 11, 0.88),
                hint_soft: a(5, 7, 11, 0.55),
                danger_bg: a(224, 87, 77, 0.22),
                danger_text: [0xff, 0xd9, 0xd5, 255],
                accent,
                dark,
                contrast,
            },
            (false, false) => Palette {
                panel1: a(245, 247, 250, 0.95),
                panel2: a(232, 236, 242, 0.97),
                rail: a(216, 222, 232, 0.72),
                text: [0x10, 0x16, 0x20, 255],
                dim: [0x46, 0x50, 0x5f, 255],
                mute: [0x6b, 0x74, 0x80, 255],
                hot: k,
                line: a(16, 22, 32, 0.12),
                focus: [0x10, 0x16, 0x1f, 255],
                hover: a(16, 22, 32, 0.1),
                hover_soft: a(16, 22, 32, 0.07),
                track: a(16, 22, 32, 0.22),
                track_hot: a(16, 22, 32, 0.34),
                knob: w,
                dialog1: [0xf7, 0xf9, 0xfc, 255],
                dialog2: [0xe6, 0xea, 0xf1, 255],
                scrim: a(16, 22, 32, 0.42),
                toast: a(247, 249, 252, 0.94),
                hint_soft: a(247, 249, 252, 0.6),
                danger_bg: a(224, 87, 77, 0.18),
                danger_text: [0x7d, 0x1a, 0x12, 255],
                accent,
                dark,
                contrast,
            },
            // High contrast: black on white or white on black, the focus filled with the accent.
            _ => {
                let (bg, fg) = if dark { (k, w) } else { (w, k) };
                Palette {
                    panel1: bg,
                    panel2: bg,
                    rail: bg,
                    text: fg,
                    dim: fg,
                    mute: if dark { [0xd0, 0xd0, 0xd0, 255] } else { [0x30, 0x30, 0x30, 255] },
                    hot: k,
                    line: if dark { a(255, 255, 255, 0.4) } else { a(0, 0, 0, 0.55) },
                    focus: accent,
                    hover: accent,
                    hover_soft: accent,
                    track: if dark { a(255, 255, 255, 0.45) } else { a(0, 0, 0, 0.5) },
                    track_hot: if dark { a(255, 255, 255, 0.7) } else { a(0, 0, 0, 0.75) },
                    knob: if dark { w } else { k },
                    dialog1: bg,
                    dialog2: bg,
                    scrim: if dark { a(0, 0, 0, 0.8) } else { a(255, 255, 255, 0.8) },
                    toast: bg,
                    hint_soft: if dark { a(0, 0, 0, 0.7) } else { a(255, 255, 255, 0.75) },
                    danger_bg: [0x7d, 0x1a, 0x12, 255],
                    danger_text: w,
                    accent,
                    dark,
                    contrast,
                }
            }
        };
        p.accent = accent;
        p
    }
}

pub struct Prefs {
    map: Map<String, Value>,
    path: Option<String>,
    /// Changed since the last save.
    pub dirty: bool,
}

impl Prefs {
    /// The settings in `path` (none: defaults that are never saved, as in screenshots).
    pub fn load(path: Option<String>) -> Prefs {
        let map = path
            .as_deref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        Prefs { map, path, dirty: false }
    }

    /// Writes the file whole (a new file renamed over the old one).
    pub fn save(&mut self) {
        self.dirty = false;
        let Some(path) = &self.path else { return };
        if let Some(dir) = std::path::Path::new(path).parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = format!("{path}.new");
        let text = Value::Object(self.map.clone()).to_string();
        if let Err(e) = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)) {
            crate::log!("settings {path}: {e}");
        }
    }

    pub fn set(&mut self, key: &str, v: Value) {
        self.map.insert(key.to_string(), v);
        self.dirty = true;
    }

    /// Everything back to the defaults, the rail's sections and their order too (the web panel's
    /// Store.reset). The TV itself is not touched: its two settings are read again from it.
    pub fn reset(&mut self) {
        self.map.clear();
        self.dirty = true;
    }

    /// The language to show: the chosen one, or for "TV settings" (`auto`) the TV's, asked once
    /// (`detect`: the first start, after a reset, or when the choice comes back to it) and kept under
    /// `tvLanguage`, English when the TV could not tell quickly. Saved at once, as the first start's
    /// settings are not otherwise.
    pub fn language(&mut self, detect: impl FnOnce() -> Result<String, String>) -> &'static str {
        let choice = self.choice("appLanguage");
        if choice != "auto" {
            if self.map.remove(TV_LANGUAGE).is_some() {
                self.dirty = true;
            }
            return choice;
        }
        let kept = self.map.get(TV_LANGUAGE).and_then(Value::as_str);
        if let Some(code) = kept.and_then(|k| crate::strings::LANGS.iter().copied().find(|l| *l == k)) {
            return code;
        }
        let code = match detect() {
            Ok(tag) => {
                crate::log!("TV language {tag}");
                crate::strings::from_locale(&tag)
            }
            Err(e) => {
                crate::log!("TV language unknown, English: {e}");
                "en"
            }
        };
        self.map.insert(TV_LANGUAGE.into(), code.into());
        self.save();
        code
    }

    pub fn on(&self, key: &str) -> bool {
        let def = matches!(opt(key).kind, Toggle(true));
        self.map.get(key).and_then(Value::as_bool).unwrap_or(def)
    }

    /// The stored value when it is one of the option's, else None.
    pub fn stored_choice(&self, key: &str) -> Option<&'static str> {
        let Choice(values, _, _) = opt(key).kind else { panic!("{key} is no choice") };
        let stored = self.map.get(key).map(|v| match v {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        });
        stored.and_then(|s| values.iter().copied().find(|v| *v == s))
    }

    /// The stored value when it is one of the option's, else its default.
    pub fn choice(&self, key: &str) -> &'static str {
        let Choice(_, def, _) = opt(key).kind else { panic!("{key} is no choice") };
        self.stored_choice(key).unwrap_or(def)
    }

    /// The stored number held to the slider's range and steps.
    pub fn num(&self, key: &str) -> i64 {
        let Slider(min, max, step, def) = opt(key).kind else { panic!("{key} is no slider") };
        match self.map.get(key).and_then(Value::as_f64) {
            Some(v) => {
                let snapped = min + ((v - min as f64) / step as f64).round() as i64 * step;
                snapped.clamp(min, max)
            }
            None => def,
        }
    }

    /// A choice as a number ("30" seconds).
    pub fn choice_f32(&self, key: &str) -> f32 {
        self.choice(key).parse().unwrap_or(0.0)
    }

    pub fn palette(&self) -> Palette {
        Palette::new(self.on("appDarkMode"), self.on("appContrast"), accent_rgb(self.choice("appAccent")))
    }

    /// Whether the rail carries a section (`widget:<id>`, settings.js widgetOff): on unless it is one
    /// that starts off, until it is switched either way.
    pub fn widget_on(&self, id: &str, off_by_default: bool) -> bool {
        self.map.get(&format!("widget:{id}")).and_then(Value::as_bool).unwrap_or(!off_by_default)
    }

    pub fn set_widget_on(&mut self, id: &str, on: bool) {
        self.set(&format!("widget:{id}"), Value::Bool(on));
    }

    /// The movable sections in the user's order (`appWidgets`, ids separated by commas): the stored
    /// list repaired, an unknown or doubled id dropped, a missing one at its built-in place at the end
    /// (settings.js widgetOrder).
    pub fn widget_order(&self, known: &[&'static str]) -> Vec<&'static str> {
        let raw = self.map.get("appWidgets").and_then(Value::as_str).unwrap_or("");
        let mut out: Vec<&'static str> = Vec::new();
        for id in raw.split(',').map(str::trim) {
            if let Some(k) = known.iter().find(|k| **k == id) {
                if !out.contains(k) {
                    out.push(k);
                }
            }
        }
        for k in known {
            if !out.contains(k) {
                out.push(k);
            }
        }
        out
    }

    pub fn set_widget_order(&mut self, ids: &[&str]) {
        self.set("appWidgets", Value::String(ids.join(",")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_from_the_tv_once() {
        let mut p = Prefs::load(None);
        assert_eq!(p.choice("appLanguage"), "auto");
        assert_eq!(p.language(|| Ok("uk-UA".into())), "uk");
        assert_eq!(p.language(|| panic!("asked again")), "uk", "kept");
        p.set("appLanguage", "de".into());
        assert_eq!(p.language(|| panic!("not asked for a chosen language")), "de");
        p.set("appLanguage", "auto".into());
        assert_eq!(p.language(|| Ok("sr-Latn-RS".into())), "sr", "asked again on the way back");
        p.reset();
        assert_eq!(p.language(|| Err("no reply".into())), "en", "English when the TV cannot tell");
        p.set("appLanguage", "ru".into());
        assert_eq!(p.language(|| panic!()), "ru", "an old en/ru setting stays");
    }

    #[test]
    fn defaults_and_validation() {
        let mut p = Prefs::load(None);
        assert_eq!(p.choice("appWidth"), "m");
        assert_eq!(p.choice("appDateFormat"), "wday", "the web panel's default date");
        assert_eq!(p.num("appBg"), 10);
        assert!(p.on("appClockBold"));
        assert!(!p.on("appSide"), "the panel stands at the right edge");
        p.set("appEffect", Value::String("spin".into()));
        assert_eq!(p.choice("appEffect"), "edge", "an unknown value is the default");
        p.set("appAutoClose", serde_json::json!(10));
        assert_eq!(p.choice("appAutoClose"), "10", "a number stored for a choice still counts");
        assert_eq!(p.stored_choice("appIdSelect"), None);
        assert_eq!(p.num("appHeight"), 830);
        p.set("appOffsetY", serde_json::json!(1234.0));
        assert_eq!(p.num("appOffsetY"), 740);
        p.set("appHeight", serde_json::json!(100));
        assert_eq!(p.num("appHeight"), 340);
        p.set("appTransparency", serde_json::json!(12));
        assert_eq!(p.num("appTransparency"), 10);
        p.reset();
        assert_eq!(p.num("appTransparency"), 0);
        assert_eq!(p.choice("appAutoClose"), "30");
    }

    #[test]
    fn widgets_order_and_visibility() {
        let mut p = Prefs::load(None);
        let known = ["screen", "eco", "sound", "power"];
        assert_eq!(p.widget_order(&known), known);
        p.set("appWidgets", Value::String("power, nope,screen,power".into()));
        assert_eq!(p.widget_order(&known), ["power", "screen", "eco", "sound"], "repaired, then the rest");
        p.set_widget_order(&["sound", "eco"]);
        assert_eq!(p.widget_order(&known), ["sound", "eco", "screen", "power"]);
        assert!(p.widget_on("screen", false));
        assert!(!p.widget_on("eco", true), "eco starts off the rail");
        p.set_widget_on("eco", true);
        assert!(p.widget_on("eco", true));
        p.set_widget_on("screen", false);
        assert!(!p.widget_on("screen", false));
    }

    #[test]
    fn save_and_load() {
        let path = std::env::temp_dir().join(format!("settings-prefs-{}.json", std::process::id()));
        let path = path.to_string_lossy().into_owned();
        let mut p = Prefs::load(Some(path.clone()));
        p.set("appAccent", Value::String("teal".into()));
        p.save();
        let q = Prefs::load(Some(path.clone()));
        assert_eq!(q.choice("appAccent"), "teal");
        assert_eq!(q.palette().accent, [0x00, 0xbf, 0xae, 255]);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn every_option_has_a_valid_default() {
        for o in OPTS {
            match o.kind {
                Choice(values, def, _) => assert!(values.contains(&def), "{}", o.key),
                Slider(min, max, step, def) => {
                    assert!(min <= def && def <= max && (def - min) % step == 0, "{}", o.key)
                }
                Toggle(_) => {}
            }
        }
    }
}
