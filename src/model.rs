//! What the panel holds (webocu-settings js/settings.js: sections, subsections): the sections of the
//! rail, the pages a level down, their rows, and how each row reads. The rows are tables of option
//! keys (prefs::OPTS holds their kinds, labels and hints), actions and blocks of information; the
//! menu (menu.rs) draws and drives them.
//!
//! Left out of the web panel: Debug, Autostart and the keep-alive, Request privileges and
//! Application type (there is no helper service to elevate, nor a web app's window to change).

use crate::clock;
use crate::prefs::{opt, Kind, Prefs, APP_IDS};
use crate::strings::{t, tf};
use crate::tv::TvData;

/// A section of the rail: its id (the keys `section.<id>`, `.short`, `.sub`), its glyph, whether a
/// fresh install has it off the rail, and whether it is the panel's own section at the rail's foot.
pub struct Section {
    pub id: &'static str,
    pub glyph: &'static str,
    pub off_by_default: bool,
    pub pinned: bool,
}

const fn section(id: &'static str, off_by_default: bool) -> Section {
    Section { id, glyph: id, off_by_default, pinned: false }
}

/// In the web panel's built-in order. Eco, Bluetooth and Tweaks are off the rail until switched on in
/// Settings -> Widgets; the Settings widget is always there, at the foot.
pub static SECTIONS: &[Section] = &[
    section("screen", false),
    section("eco", true),
    section("sound", false),
    section("bluetooth", true),
    section("power", false),
    section("system", false),
    section("tweaks", true),
    Section { id: "app", glyph: "app", off_by_default: false, pinned: true },
];

pub fn find_section(id: &str) -> &'static Section {
    SECTIONS.iter().find(|s| s.id == id).unwrap_or(&SECTIONS[0])
}

/// The sections that can be moved and switched off, in their built-in order.
pub fn movable() -> Vec<&'static str> {
    SECTIONS.iter().filter(|s| !s.pinned).map(|s| s.id).collect()
}

/// Row `i` of Widgets: the movable sections in the user's order.
pub fn widget(prefs: &Prefs, i: usize) -> &'static Section {
    find_section(prefs.widget_order(&movable()).get(i).copied().unwrap_or(""))
}

/// The rail as the user set it up: the sections switched on, in the user's order, then the pinned one.
pub fn rail(prefs: &Prefs) -> Vec<&'static Section> {
    let mut out: Vec<&'static Section> = prefs
        .widget_order(&movable())
        .into_iter()
        .map(find_section)
        .filter(|s| prefs.widget_on(s.id, s.off_by_default))
        .collect();
    out.extend(SECTIONS.iter().filter(|s| s.pinned));
    out
}

/// A level down: the row that opens it (label, hint), the page's title and subtitle, and its rows when
/// they are fixed (the others are built from what the TV said, see `rows`).
pub struct Page {
    pub id: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub title: &'static str,
    pub sub: &'static str,
    rows: &'static [Row],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    ScreenOff,
    /// Eco: one press sets the energy saving level.
    Eco(&'static str),
    PowerOff,
    Restart,
    BtRefresh,
    /// A paired device: connect it, or disconnect it when it is connected.
    Bt(usize),
    Reset,
    /// Switch app ID: install a copy under the chosen ID.
    Clone,
}

/// A block of information read from the TV or about the app.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Info {
    Os,
    Device,
    Net,
    Storage,
    /// Loading, unreadable or empty: what stands in for the device rows.
    BtList,
    BtAdapter,
    /// Where the Settings widget is (Widgets).
    Pinned,
    About,
}

#[derive(Clone, Copy)]
pub enum Row {
    Group(&'static str),
    Opt(&'static str),
    Page(&'static Page),
    Act(Act),
    /// Section `i` of the movable ones in the user's order (Widgets): a switch and a place (`widget`).
    Widget(usize),
    Info(Info),
}

use Row::*;

pub static BT: Page =
    Page { id: "bt", label: "sound.bt", hint: "sound.bt.hint", title: "bt.title", sub: "bt.sub", rows: &[] };
pub static SWITCH_ID: Page = Page {
    id: "switchAppId",
    label: "tweaks.switchAppId",
    hint: "tweaks.switchAppId.hint",
    title: "tweaks.switchAppId.title",
    sub: "tweaks.switchAppId.sub",
    rows: &[Opt("appIdSelect"), Act(Act::Clone)],
};
pub static CLOCK: Page = Page {
    id: "clock",
    label: "app.clock",
    hint: "app.clock.hint",
    title: "clock.title",
    sub: "clock.sub",
    rows: &[
        Opt("appTimeFormat"),
        Opt("appClockSize"),
        Opt("appDateFormat"),
        Opt("appDateSize"),
        Opt("appClockColour"),
        Opt("appDateColour"),
        Opt("appClockBold"),
    ],
};
pub static THEME: Page = Page {
    id: "theme",
    label: "app.theme",
    hint: "app.theme.hint",
    title: "theme.title",
    sub: "theme.sub",
    rows: &[Opt("appDarkMode"), Opt("appContrast"), Opt("appAccent")],
};
pub static BACKGROUND: Page = Page {
    id: "bg",
    label: "app.background",
    hint: "app.background.hint",
    title: "background.title",
    sub: "background.sub",
    rows: &[Opt("appBg"), Opt("appBgRail"), Opt("appTransparency")],
};
pub static PANEL: Page = Page {
    id: "panel",
    label: "app.panel",
    hint: "app.panel.hint",
    title: "panel.title",
    sub: "panel.sub",
    rows: &[Opt("appWidth"), Opt("appSide"), Opt("appHeight"), Opt("appOffsetY"), Opt("appEffect")],
};
pub static WIDGETS: Page = Page {
    id: "widgets",
    label: "app.widgets",
    hint: "app.widgets.hint",
    title: "widgets.title",
    sub: "widgets.sub",
    rows: &[],
};
pub static TOASTS: Page = Page {
    id: "toasts",
    label: "app.toasts",
    hint: "app.toasts.hint",
    title: "toasts.title",
    sub: "toasts.sub",
    rows: &[Opt("appToastTop"), Opt("appToastAlign")],
};
pub static ABOUT: Page = Page {
    id: "about",
    label: "app.about",
    hint: "app.about.hint",
    title: "about.title",
    sub: "about.sub",
    rows: &[Info(Info::About)],
};

/// What the panel shows: a section of the rail, or a page a level down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    Section(&'static str),
    Page(&'static str),
}

/// What the rows need to know about the rest of the app.
pub struct Ctx<'a> {
    /// The wall clock as the rail shows it (the TV's UTC offset).
    pub now: clock::Parts,
    pub prefs: &'a mut Prefs,
    pub tv: &'a TvData,
    /// The ID the app runs under (a copy has its own).
    pub app_id: &'a str,
    pub version: &'static str,
    pub sim: bool,
}

/// The rows of a section of the rail, or of a page.
pub fn rows(view: View, ctx: &Ctx) -> Vec<Row> {
    match view {
        View::Page("bt") => bt_rows(ctx),
        View::Page("widgets") => {
            let mut v = vec![Opt("appRailLabels")];
            v.extend((0..movable().len()).map(Widget));
            v.push(Info(Info::Pinned));
            v
        }
        View::Page(id) => page(id).map_or_else(Vec::new, |p| p.rows.to_vec()),
        View::Section(id) => match id {
            "screen" => vec![Opt("energySaving"), Act(Act::ScreenOff)],
            "eco" => {
                let mut v: Vec<Row> = ["off", "min", "med", "max"].into_iter().map(|l| Act(Act::Eco(l))).collect();
                v.push(Act(Act::ScreenOff));
                v
            }
            "sound" => vec![Opt("soundOutput"), Page(&BT)],
            "bluetooth" => bt_rows(ctx),
            "power" => vec![Act(Act::PowerOff), Act(Act::Restart)],
            "system" => vec![
                Group("system.os"),
                Info(Info::Os),
                Group("system.device"),
                Info(Info::Device),
                Group("system.network"),
                Info(Info::Net),
                Group("system.storage"),
                Info(Info::Storage),
            ],
            "tweaks" => vec![Group("tweaks.appId"), Page(&SWITCH_ID)],
            _ => vec![
                Opt("appLanguage"),
                Page(&CLOCK),
                Page(&THEME),
                Page(&BACKGROUND),
                Opt("appAutoClose"),
                Page(&PANEL),
                Page(&WIDGETS),
                Page(&TOASTS),
                Act(Act::Reset),
                Group("app.info"),
                Page(&ABOUT),
            ],
        },
    }
}

pub fn page(id: &str) -> Option<&'static Page> {
    [&BT, &SWITCH_ID, &CLOCK, &THEME, &BACKGROUND, &PANEL, &WIDGETS, &TOASTS, &ABOUT].into_iter().find(|p| p.id == id)
}

/// The Bluetooth rows, the same for Sound -> Bluetooth devices and the Bluetooth section (settings.js
/// buildBtItems): refresh, the devices or what stands in for them, the adapter.
fn bt_rows(ctx: &Ctx) -> Vec<Row> {
    let mut v = vec![Act(Act::BtRefresh), Group("bt.devices")];
    match &ctx.tv.bt.devices {
        Some(list) if !ctx.tv.bt.failed && !list.is_empty() => v.extend((0..list.len()).map(|i| Act(Act::Bt(i)))),
        _ => v.push(Info(Info::BtList)),
    }
    v.push(Info(Info::BtAdapter));
    v
}

/// The title and the subtitle of what the pane shows.
pub fn heading(view: View) -> (String, String) {
    match view {
        View::Page(id) => page(id).map_or_else(Default::default, |p| (t(p.title), t(p.sub))),
        View::Section(id) => (t(&format!("section.{id}")), t(&format!("section.{id}.sub"))),
    }
}

/// The value a choice shows: the stored one; for the app ID, the ID the app runs under until one is
/// picked.
pub fn current(key: &str, ctx: &Ctx) -> &'static str {
    if key == "appIdSelect" {
        if let Some(v) = ctx.prefs.stored_choice(key) {
            return v;
        }
        return APP_IDS.iter().copied().find(|id| *id == ctx.app_id).unwrap_or(APP_IDS[0]);
    }
    ctx.prefs.choice(key)
}

/// Brand names of Switch app ID's list (settings.js: brands, not translated).
fn app_label(id: &str) -> &str {
    match id {
        crate::ident::DEFAULT_ID => "WebOCU Settings",
        "amazon" => "Amazon Prime Video",
        "netflix" => "Netflix",
        "yota.play" => "Okko",
        "com.685631.3411" => "Kinopoisk",
        "com.huawei.app.webos.mts.tv.production" => "KION",
        "vkvideo" => "VK Video",
        other => other,
    }
}

/// How a choice's value reads (the option's label prefix, or a special).
pub fn value_label(key: &str, value: &str) -> String {
    let Kind::Choice(_, _, prefix) = opt(key).kind else { return String::new() };
    // A sample moment for the formats: Monday 30 November 2026, 14:05.
    let sample = clock::parts_at(1_796_042_096 - 12 * 3600 + 14 * 3600 + 5 * 60 - 34 * 60, 0);
    match prefix {
        "" => value.to_string(),
        "#upper" => value.to_uppercase(),
        "#time" | "#date" if value == "off" => t("value.empty"),
        "#time" => clock::time_text(&sample, value),
        "#date" => clock::date_text(&sample, value),
        "#output" => t(match value {
            "external_arc" => "output.arc",
            "bt_soundbar" => "output.bt",
            "external_optical" => "output.optical",
            _ => "output.tv",
        }),
        "#appid" => app_label(value).to_string(),
        p => t(&format!("{p}.{value}")),
    }
}

/// The name of a paired device, or "Audio device N" when it has none.
pub fn device_name(ctx: &Ctx, i: usize) -> String {
    let dev = ctx.tv.bt.devices.as_ref().and_then(|l| l.get(i));
    match dev {
        Some(d) if !d.name.is_empty() => d.name.clone(),
        _ => format!("{} {}", t("bt.unnamed"), i + 1),
    }
}

pub fn label(row: Row, ctx: &Ctx) -> String {
    match row {
        Group(k) => t(k).to_uppercase(),
        Opt(k) => t(opt(k).label),
        Page(p) => t(p.label),
        Act(a) => match a {
            Act::ScreenOff => t("screen.turnOff"),
            Act::Eco(level) => t(&format!("energy.{level}")),
            Act::PowerOff => t("power.off"),
            Act::Restart => t("power.restart"),
            Act::BtRefresh => t("bt.refresh"),
            Act::Bt(i) => device_name(ctx, i),
            Act::Reset => t("app.reset"),
            Act::Clone => t("tweaks.applyAppId"),
        },
        Widget(i) => t(&format!("section.{}", widget(ctx.prefs, i).id)),
        Info(_) => String::new(),
    }
}

/// The hint of a row, when it has its own.
pub fn hint(row: Row, ctx: &Ctx) -> String {
    let key = match row {
        Opt(k) => opt(k).hint,
        Page(p) => p.hint,
        Act(Act::ScreenOff) => "screen.turnOff.hint",
        Act(Act::PowerOff) => "power.off.hint",
        Act(Act::Restart) => "power.restart.hint",
        Act(Act::BtRefresh) => "bt.refresh.hint",
        Act(Act::Bt(i)) => {
            let on = ctx.tv.bt.devices.as_ref().and_then(|l| l.get(i)).is_some_and(|d| d.connected);
            if on {
                "bt.hint.disconnect"
            } else {
                "bt.hint.connect"
            }
        }
        Act(Act::Reset) => "app.reset.hint",
        Act(Act::Clone) => "tweaks.applyAppId.hint",
        Widget(_) => "widgets.hint.grab",
        _ => "",
    };
    if key.is_empty() {
        String::new()
    } else {
        t(key)
    }
}

/// The question an action asks before it runs (settings.js confirmKey).
pub fn confirm(act: Act) -> Option<&'static str> {
    match act {
        Act::PowerOff => Some("power.confirmOff"),
        Act::Restart => Some("power.confirmRestart"),
        Act::Reset => Some("app.confirmReset"),
        _ => None,
    }
}

/// The text at the right of a row (a choice's value, a level's summary, a device's state), and
/// whether it is a state that is on (drawn in the accent).
pub fn status(row: Row, ctx: &Ctx) -> (String, bool) {
    let p = &*ctx.prefs;
    match row {
        Opt(key) if matches!(opt(key).kind, Kind::Choice(..)) => (value_label(key, current(key, ctx)), false),
        Page(pg) if std::ptr::eq(pg, &CLOCK) => {
            let now = &ctx.now;
            let parts =
                [clock::time_text(now, p.choice("appTimeFormat")), clock::date_text(now, p.choice("appDateFormat"))];
            (parts.iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · "), false)
        }
        Page(pg) if std::ptr::eq(pg, &THEME) => (t(&format!("accent.{}", p.choice("appAccent"))), false),
        Page(pg) if std::ptr::eq(pg, &BT) => (bt_summary(ctx), false),
        Page(pg) if std::ptr::eq(pg, &SWITCH_ID) => (ctx.app_id.to_string(), false),
        Act(Act::Bt(i)) => {
            let on = ctx.tv.bt.devices.as_ref().and_then(|l| l.get(i)).is_some_and(|d| d.connected);
            (t(if on { "bt.connected" } else { "bt.paired" }), on)
        }
        _ => (String::new(), false),
    }
}

/// Sound -> Bluetooth devices: the connected device, "nothing connected", or nothing before a poll.
fn bt_summary(ctx: &Ctx) -> String {
    let Some(list) = &ctx.tv.bt.devices else { return String::new() };
    match list.iter().position(|d| d.connected) {
        Some(i) => device_name(ctx, i),
        None if !list.is_empty() => t("value.btNone"),
        None => String::new(),
    }
}

/// A line of an information block.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// "Heading: value".
    Pair(String, String),
    /// A paragraph.
    Text(String),
    /// A subheading (About).
    Head(String),
}

const DASH: &str = "—";

fn or(v: &Option<String>) -> String {
    v.clone().unwrap_or_else(|| DASH.into())
}

/// "3 d 4 h 12 min": the seconds are left out, they would only flicker (settings.js formatUptime).
pub fn uptime_text(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return DASH.into();
    }
    let total = seconds as u64;
    let (days, hours, minutes) = (total / 86_400, total % 86_400 / 3600, total % 3600 / 60);
    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{days} {}", t("unit.day")));
    }
    if days > 0 || hours > 0 {
        parts.push(format!("{hours} {}", t("unit.hour")));
    }
    parts.push(format!("{minutes} {}", t("unit.min")));
    parts.join(" ")
}

/// "connected · Home network", or the state alone.
fn link_state(link: &Option<crate::tv::Link>) -> String {
    let Some(l) = link else { return DASH.into() };
    let state = t(if l.connected { "value.netUp" } else { "value.netDown" });
    match (&l.ssid, l.connected) {
        (Some(ssid), true) => format!("{state} · {ssid}"),
        _ => state,
    }
}

fn mac(v: &Option<String>) -> String {
    v.as_ref().map_or_else(|| DASH.into(), |s| s.to_uppercase())
}

/// The lines of an information block.
pub fn info_lines(info: Info, ctx: &Ctx) -> Vec<Line> {
    let s = &ctx.tv.system;
    let pair = |k: &str, v: String| Line::Pair(t(k), v);
    match info {
        Info::Os => {
            let os = s.os.clone().unwrap_or_default();
            let platform = if ctx.sim { t("info.simulator") } else { "webOS TV".into() };
            let up = s.uptime.map_or_else(|| DASH.into(), |(secs, at)| uptime_text(secs + at.elapsed().as_secs_f64()));
            vec![
                pair("info.platform", platform),
                pair("info.os", or(&os.name)),
                pair("info.osRelease", or(&os.release)),
                pair("info.osBuild", or(&os.build)),
                pair("info.kernel", or(&os.kernel)),
                pair("info.uptime", up),
            ]
        }
        Info::Device => vec![
            pair("info.model", or(&s.model)),
            pair("info.serial", or(&s.serial)),
            pair("info.firmware", or(&s.firmware)),
            pair("info.resolution", format!("{}{}", s.resolution, if s.uhd { " (UHD)" } else { "" })),
        ],
        Info::Net => vec![
            pair("info.wifi", link_state(&s.wifi)),
            pair("info.wifiIp", or(&s.wifi.as_ref().and_then(|l| l.address.clone()))),
            pair("info.wifiMac", mac(&s.wifi_mac)),
            pair("info.ethernet", link_state(&s.wired)),
            pair("info.ethernetIp", or(&s.wired.as_ref().and_then(|l| l.address.clone()))),
            pair("info.ethernetMac", mac(&s.wired_mac)),
            pair("info.btMac", mac(&s.bt_mac)),
        ],
        Info::Storage => {
            let st = s.storage.as_ref();
            vec![
                pair("info.storageMount", st.map_or_else(|| "/media/developer/apps".into(), |s| s.mount.clone())),
                pair("info.storageSize", st.map_or_else(|| DASH.into(), |s| s.size.clone())),
                pair("info.storageUsed", st.map_or_else(|| DASH.into(), |s| format!("{} ({})", s.used, s.percent))),
                pair("info.storageFree", st.map_or_else(|| DASH.into(), |s| s.free.clone())),
            ]
        }
        Info::BtList => {
            let bt = &ctx.tv.bt;
            if bt.devices.is_none() && !bt.failed {
                vec![pair("bt.devices", t("bt.loading"))]
            } else if bt.failed {
                vec![Line::Text(t("bt.failed"))]
            } else {
                vec![Line::Text(t("bt.empty"))]
            }
        }
        Info::BtAdapter => {
            let bt = &ctx.tv.bt;
            let state = match &bt.adapter {
                Some(a) => t(if a.powered { "value.btOn" } else { "value.btOff" }),
                None => t("value.btUnknown"),
            };
            let list = bt.devices.as_deref().unwrap_or(&[]);
            let (n, c) = (list.len().to_string(), list.iter().filter(|d| d.connected).count().to_string());
            vec![pair("info.btAdapter", state), pair("info.btDevices", tf("value.btCount", &[("n", &n), ("c", &c)]))]
        }
        Info::Pinned => vec![pair("section.app", t("widgets.pinned"))],
        Info::About => about(ctx),
    }
}

/// The About level (the web panel's about.html, which is kept the same in every language).
fn about(ctx: &Ctx) -> Vec<Line> {
    let mut v = vec![
        Line::Pair(t("info.app"), t("app.title")),
        Line::Pair(t("info.version"), ctx.version.into()),
        Line::Text(
            "WebOCU — WebOS Custom UI. An overlay settings panel for webOS TV, drawn natively (Rust, SDL2).".into(),
        ),
    ];
    for (head, lines) in [
        ("Author", &["etix"][..]),
        ("License", &["MIT License — free to use, modify and distribute, with attribution"]),
        ("Project GitHub", &["https://github.com/webocu/webocu-settings"]),
        ("Homebrew Channel", &["https://webocu.github.io"]),
        ("Related project", &["https://github.com/webocu/webocu-dock"]),
        ("Community", &["4pda.to/forum", "webos-forums.ru", "webosbrew.org"]),
        (
            "Uses",
            &["SDL-webOS 2.30 (zlib), the png, ab_glyph and serde_json crates (MIT/Apache-2.0), Lucide icons (ISC), the TV's LG Smart UI fonts"],
        ),
    ] {
        v.push(Line::Head(head.to_uppercase()));
        v.extend(lines.iter().map(|l| Line::Text(l.to_string())));
    }
    v.push(Line::Head("APPLICATION ID".into()));
    v.push(Line::Text(ctx.app_id.to_string()));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tv::BtDevice;
    use serde_json::Value;

    fn ctx<'a>(prefs: &'a mut Prefs, tv: &'a TvData) -> Ctx<'a> {
        Ctx { now: clock::parts_at(0, 0), prefs, tv, app_id: crate::ident::DEFAULT_ID, version: "0", sim: true }
    }

    #[test]
    fn the_rail_follows_the_widgets() {
        let mut p = Prefs::load(None);
        let ids = |p: &Prefs| rail(p).iter().map(|s| s.id).collect::<Vec<_>>();
        assert_eq!(ids(&p), ["screen", "sound", "power", "system", "app"], "a fresh install");
        p.set_widget_on("eco", true);
        p.set_widget_on("system", false);
        p.set_widget_order(&["power", "eco"]);
        assert_eq!(ids(&p), ["power", "eco", "screen", "sound", "app"]);
    }

    #[test]
    fn bluetooth_rows_are_the_same_in_both_places() {
        let mut p = Prefs::load(None);
        let mut tv = TvData::default();
        let names = |rows: Vec<Row>, c: &Ctx| rows.into_iter().map(|r| label(r, c)).collect::<Vec<_>>();
        {
            let c = ctx(&mut p, &tv);
            assert_eq!(names(rows(View::Section("bluetooth"), &c), &c), names(rows(View::Page("bt"), &c), &c));
            assert!(matches!(rows(View::Page("bt"), &c)[2], Info(Info::BtList)), "loading");
            assert_eq!(info_lines(Info::BtList, &c), [Line::Pair(t("bt.devices"), t("bt.loading"))]);
        }
        tv.bt.devices = Some(vec![
            BtDevice { address: "00:11:22:33:44:55".into(), name: "Bar".into(), connected: false },
            BtDevice { address: "66:77:88:99:AA:BB".into(), name: String::new(), connected: true },
        ]);
        let c = ctx(&mut p, &tv);
        let r = rows(View::Section("bluetooth"), &c);
        assert_eq!(names(r.clone(), &c), names(rows(View::Page("bt"), &c), &c));
        assert!(matches!(r[2], Act(Act::Bt(0))) && matches!(r[3], Act(Act::Bt(1))));
        crate::strings::set_language("en");
        assert_eq!(label(r[3], &c), "Audio device 2");
        assert_eq!(status(r[3], &c), ("connected".into(), true));
        assert_eq!(status(Page(&BT), &c).0, "Audio device 2", "Sound shows the connected device");
    }

    #[test]
    fn every_row_has_words() {
        crate::strings::set_language("en");
        let mut p = Prefs::load(None);
        let tv = TvData::default();
        let c = ctx(&mut p, &tv);
        let mut views: Vec<View> = SECTIONS.iter().map(|s| View::Section(s.id)).collect();
        views.extend(
            ["bt", "switchAppId", "clock", "theme", "bg", "panel", "widgets", "toasts", "about"].map(View::Page),
        );
        let missing = |s: &str| s.is_empty() || (s.contains('.') && !s.contains(' ') && !s.contains("://"));
        for v in views {
            let (title, sub) = heading(v);
            assert!(!missing(&title) && !missing(&sub), "{v:?}: {title} / {sub}");
            for r in rows(v, &c) {
                if !matches!(r, Info(_)) {
                    let l = label(r, &c);
                    assert!(!missing(&l), "{v:?}: label {l}");
                }
                let h = hint(r, &c);
                assert!(h.is_empty() || !missing(&h), "{v:?}: hint {h}");
                if let Opt(k) = r {
                    if let Kind::Choice(values, ..) = opt(k).kind {
                        for value in values {
                            let l = value_label(k, value);
                            assert!(!l.is_empty() && !l.starts_with(&format!("{k}.")), "{k} {value}: {l}");
                        }
                    }
                }
                if let Info(i) = r {
                    assert!(!info_lines(i, &c).is_empty());
                }
            }
        }
        for s in SECTIONS {
            for suffix in ["", ".short", ".sub"] {
                assert!(!missing(&t(&format!("section.{}{suffix}", s.id))), "{}{suffix}", s.id);
            }
        }
    }

    #[test]
    fn choices_read() {
        crate::strings::set_language("en");
        assert_eq!(value_label("appEffect", "opposite"), "Slide from the opposite side");
        assert_eq!(value_label("appAutoClose", "30"), "30");
        assert_eq!(value_label("appWidth", "xl"), "XL");
        assert_eq!(value_label("appTimeFormat", "12h"), "2:05 PM");
        assert_eq!(value_label("appTimeFormat", "off"), "Empty");
        assert_eq!(value_label("soundOutput", "bt_soundbar"), "Bluetooth");
        assert_eq!(value_label("energySaving", "med"), "Medium");
        assert_eq!(value_label("appIdSelect", "yota.play"), "Okko");
        assert_eq!(value_label("appToastAlign", "center"), "Centre");
        let mut p = Prefs::load(None);
        let tv = TvData::default();
        let mut c = ctx(&mut p, &tv);
        c.app_id = "ivi";
        assert_eq!(current("appIdSelect", &c), "ivi", "a copy shows its own ID");
        c.prefs.set("appIdSelect", Value::String("netflix".into()));
        assert_eq!(current("appIdSelect", &c), "netflix");
    }

    #[test]
    fn uptime_reads() {
        crate::strings::set_language("en");
        assert_eq!(uptime_text(59.0), "0 min");
        assert_eq!(uptime_text(3.0 * 86_400.0 + 4.0 * 3600.0 + 12.0 * 60.0 + 5.0), "3 d 4 h 12 min");
        assert_eq!(uptime_text(-1.0), "—");
    }
}
