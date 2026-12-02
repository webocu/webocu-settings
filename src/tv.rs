//! The TV: its two settings, the screen and the power, Bluetooth audio, what it reports about itself,
//! and the root helper that installs a copy of the app (clone.sh). Every call runs on a worker thread
//! and answers through a Msg.
//!
//! Each request goes the way the web panel's luna.js goes, without its helper service: the TV's
//! endpoint as the app itself (a Developer Mode app in its jail), and when the TV refuses, the same
//! request as root through the Homebrew Channel (luna-send run by its exec). When root is not to be
//! had (no Homebrew Channel, or it refuses us) the answer says so, and the panel shows "Root
//! privileges required". Service names and setting categories moved between firmwares, so several are
//! tried in turn (luna.js SETTINGS, PICTURE_CATEGORIES, SOUND_CATEGORIES).
//!
//! The simulator has no bus: Source::Sim answers like a TV, with or without root (--noroot).

use crate::luna::{self, Exec};
use serde_json::{json, Value};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CALL: Duration = Duration::from_secs(5);
const ROOT: Duration = Duration::from_secs(20);
const CLONE: Duration = Duration::from_secs(120);

const SETTINGS: [&str; 2] = ["luna://com.webos.settingsservice", "luna://com.webos.service.settings"];
const SYSSERVICE: &str = "luna://com.webos.service.systemservice";
const SYSPROP: &str = "luna://com.webos.service.tv.systemproperty";
const TVPOWER: &str = "luna://com.webos.service.tvpower";
const POWER: &str = "luna://com.webos.service.power";
/// Restarting is not tvpower's job: its power/reboot shuts the TV down instead (luna.js SLEEP).
const SLEEP: &str = "luna://com.webos.service.sleep";
const BT: &str = "luna://com.webos.service.bluetooth";
const BT2: &str = "luna://com.webos.service.bluetooth2";
const NETWORK: &str = "luna://com.webos.service.connectionmanager";
/// The firmware matches the reason against its own list (luna.js REASON).
const REASON: &str = r#"{"reason":"remoteKey"}"#;

/// Why a request did not happen.
#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    /// The TV refused the app, and root was not to be had either.
    NeedRoot(String),
    /// Asked (as root, or as the app), and the TV said no.
    Failed(String),
    /// Switch app ID: the ID is taken.
    Exists,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BtDevice {
    pub address: String,
    pub name: String,
    pub connected: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Adapter {
    pub powered: bool,
    pub address: Option<String>,
}

/// The paired audio devices (Sound -> Bluetooth devices, and the Bluetooth section).
#[derive(Clone, Debug, Default)]
pub struct Bt {
    /// None until the first poll answers.
    pub devices: Option<Vec<BtDevice>>,
    pub adapter: Option<Adapter>,
    pub loading: bool,
    pub failed: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Os {
    pub name: Option<String>,
    pub release: Option<String>,
    pub build: Option<String>,
    pub kernel: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Link {
    pub connected: bool,
    pub address: Option<String>,
    pub ssid: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Storage {
    pub mount: String,
    pub size: String,
    pub used: String,
    pub percent: String,
    pub free: String,
}

/// What the System section shows; each part arrives on its own.
#[derive(Clone, Debug, Default)]
pub struct System {
    pub os: Option<Os>,
    pub model: Option<String>,
    pub firmware: Option<String>,
    pub uhd: bool,
    pub serial: Option<String>,
    /// Seconds since boot, and when that was read.
    pub uptime: Option<(f64, Instant)>,
    pub wifi: Option<Link>,
    pub wired: Option<Link>,
    pub wifi_mac: Option<String>,
    pub wired_mac: Option<String>,
    pub bt_mac: Option<String>,
    pub storage: Option<Storage>,
    /// The window's size in pixels (the renderer's output).
    pub resolution: String,
}

/// Everything read from the TV that the panel shows.
#[derive(Clone, Debug, Default)]
pub struct TvData {
    pub bt: Bt,
    pub system: System,
}

pub enum SysPart {
    Os(Os),
    Device { model: Option<String>, firmware: Option<String>, uhd: bool },
    Serial(String),
    Uptime(f64),
    Net { wifi: Link, wired: Link },
    Macs { wifi: Option<String>, wired: Option<String> },
    BtMac(String),
    Storage(Storage),
}

pub enum Msg {
    /// A setting of the TV as read from it.
    Setting(&'static str, String),
    /// A setting written (or not). `eco`: from the Eco section, which says so in its own words.
    Wrote {
        key: &'static str,
        value: String,
        eco: bool,
        result: Result<(), Fail>,
    },
    ScreenOff(Result<(), Fail>),
    Power(Result<(), Fail>),
    Bt {
        devices: Option<Vec<BtDevice>>,
        adapter: Option<Adapter>,
        announce: bool,
    },
    BtToggled(Result<(), Fail>),
    System(SysPart),
    /// The TV's offset from UTC, minutes.
    Offset(i32),
    /// Switch app ID: the new copy's ID.
    Cloned(Result<String, Fail>),
}

/// The simulator's TV: the two settings, two paired devices, root or not.
pub struct SimTv {
    pub root: bool,
    energy: String,
    output: String,
    devices: Vec<BtDevice>,
}

#[derive(Clone)]
pub enum Source {
    Tv { root_dir: String, jail_dir: String },
    Sim(Arc<Mutex<SimTv>>),
}

fn send(tx: &Sender<Msg>, m: Msg) {
    let _ = tx.send(m);
    crate::sdl::wake();
}

/// A request: the URI and its payload.
type Cand = (String, String);

fn cand(uri: impl Into<String>, payload: Value) -> Cand {
    (uri.into(), payload.to_string())
}

/// The setting categories a key lives in, by firmware (settings.js PICTURE_CATEGORIES, SOUND_CATEGORIES).
pub fn categories(key: &str) -> &'static [&'static str] {
    match key {
        "soundOutput" => &["sound", "aiSound", "other"],
        _ => &["picture", "aiPicture", "other"],
    }
}

/// Every (service name, category) pair, in the order they are tried.
fn setting_cands(key: &str, payload: impl Fn(&str) -> Value, method: &str) -> Vec<Cand> {
    SETTINGS
        .iter()
        .flat_map(|s| categories(key).iter().map(move |c| (s, c)))
        .map(|(s, c)| cand(format!("{s}/{method}"), payload(c)))
        .collect()
}

/// The bus as the app has it, and root through the Homebrew Channel: the two ways a request goes
/// (replaced in the tests).
pub struct Bus<'a> {
    pub direct: &'a dyn Fn(&str, &str) -> Result<Value, String>,
    pub root: &'a dyn Fn(&str) -> Result<Exec, String>,
}

fn tv_direct(uri: &str, payload: &str) -> Result<Value, String> {
    luna::call(uri, payload, CALL).and_then(|r| luna::ok(&r))
}

fn tv_root(command: &str) -> Result<Exec, String> {
    luna::root_exec(command, ROOT)
}

const TV_BUS: Bus = Bus { direct: &tv_direct, root: &tv_root };

impl Bus<'_> {
    /// The candidates through luna-send as root, in one exec: the replies one per line, as far as the
    /// first that says returnValue true when `stop` (a write is made once). Err when there is no root.
    fn as_root(&self, cands: &[Cand], stop: bool) -> Result<Vec<Value>, Fail> {
        let mut script = String::new();
        for (uri, payload) in cands {
            script += &format!(
                "r=$(luna-send -n 1 {} {} </dev/null 2>&1); printf '%s' \"$r\" | tr -d '\\n'; echo; ",
                luna::quote(uri),
                luna::quote(payload)
            );
            if stop {
                script += "case \"$r\" in *'\"returnValue\":true'*|*'\"returnValue\": true'*) exit 0;; esac; ";
            }
        }
        script += "true";
        let out = (self.root)(&script).map_err(Fail::NeedRoot)?;
        Ok(out.stdout.lines().filter_map(|l| l.find('{').and_then(|i| serde_json::from_str(&l[i..]).ok())).collect())
    }

    /// The first reply `pick` takes something from: each candidate as the app, then all of them as root.
    pub fn read<T>(&self, cands: &[Cand], pick: impl Fn(&Value) -> Option<T>) -> Result<T, Fail> {
        let mut why = String::from("no reply");
        for (uri, payload) in cands {
            match (self.direct)(uri, payload) {
                Ok(v) => match pick(&v) {
                    Some(t) => return Ok(t),
                    None => why = format!("{uri}: nothing in the reply"),
                },
                Err(e) => why = format!("{uri}: {e}"),
            }
        }
        crate::log!("read as the app failed ({why}); as root");
        let replies = self.as_root(cands, false)?;
        replies.iter().filter(|v| luna_ok(v)).find_map(&pick).ok_or(Fail::Failed(why))
    }

    /// The first candidate that takes the request: as the app, then as root.
    pub fn write(&self, cands: &[Cand]) -> Result<(), Fail> {
        let mut why = String::from("no reply");
        for (uri, payload) in cands {
            match (self.direct)(uri, payload) {
                Ok(_) => {
                    crate::log!("{uri}: ok");
                    return Ok(());
                }
                Err(e) => why = format!("{uri}: {e}"),
            }
        }
        crate::log!("write as the app failed ({why}); as root");
        let replies = self.as_root(cands, true)?;
        if replies.iter().any(luna_ok) {
            crate::log!("{}: ok as root", cands.first().map_or("", |c| c.0.as_str()));
            return Ok(());
        }
        let text = replies.last().and_then(|v| v.get("errorText")).and_then(Value::as_str);
        Err(Fail::Failed(text.map_or(why, str::to_string)))
    }
}

fn luna_ok(v: &Value) -> bool {
    v.get("returnValue").and_then(Value::as_bool) == Some(true)
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

/// A value of a setting in a getSystemSettings reply (a number is taken as its text).
fn pick_setting(v: &Value, key: &str) -> Option<String> {
    match v.get("settings")?.get(key)? {
        Value::String(s) => Some(s.clone()),
        Value::Null => None,
        other => Some(other.to_string()),
    }
}

fn is_mac(s: &str) -> bool {
    let parts: Vec<&str> = s.split(':').collect();
    parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit()))
}

/// The paired devices of a getTrustedDevices or getPairedDevices reply (luna.js pickDevices): the array
/// is named differently by each service, so the known names first, then any array of addresses. An
/// empty list is an answer: nothing is paired.
pub fn pick_devices(v: &Value) -> Option<Vec<BtDevice>> {
    let is_list = |x: &Value| {
        x.as_array().is_some_and(|a| {
            a.is_empty() || a.iter().any(|d| d.get("address").and_then(Value::as_str).is_some_and(is_mac))
        })
    };
    let named =
        ["devices", "trustedDevices", "pairedDevices", "results"].iter().filter_map(|k| v.get(*k)).find(|x| is_list(x));
    let list = named.or_else(|| v.as_object()?.values().find(|x| is_list(x)))?.as_array()?;
    let connected = |d: &Value| {
        d.get("state").is_some_and(|s| s == true || s == "connected")
            || d.get("connected") == Some(&Value::Bool(true))
            || ["connectedProfiles", "connectedRoles"]
                .iter()
                .any(|k| d.get(*k).and_then(Value::as_array).is_some_and(|a| !a.is_empty()))
    };
    Some(
        list.iter()
            .filter_map(|d| {
                let address = d.get("address").and_then(Value::as_str).filter(|a| is_mac(a))?;
                let name = text(d, "name").or_else(|| text(d, "friendlyName")).unwrap_or_default();
                Some(BtDevice { address: address.to_string(), name, connected: connected(d) })
            })
            .collect(),
    )
}

/// The adapter of a bluetooth2 adapter/getStatus reply (luna.js pickAdapter).
pub fn pick_adapter(v: &Value) -> Option<Adapter> {
    let a = v.get("adapters").and_then(Value::as_array).and_then(|l| l.first()).unwrap_or(v);
    if a.get("powered").is_none() && a.get("discovering").is_none() {
        return None;
    }
    let powered = a.get("powered").and_then(Value::as_bool).unwrap_or(false);
    Some(Adapter { powered, address: text(a, "adapterAddress").or_else(|| text(a, "address")) })
}

pub fn pick_os(v: &Value) -> Option<Os> {
    let o = v.get("osInfo").unwrap_or(v);
    let os = Os {
        name: text(o, "webos_name"),
        release: text(o, "webos_release"),
        build: text(o, "webos_build_id"),
        kernel: text(o, "core_os_kernel_version"),
    };
    (os != Os::default()).then_some(os)
}

fn pick_link(v: Option<&Value>) -> Link {
    let Some(l) = v else { return Link::default() };
    Link {
        connected: l.get("state").is_some_and(|s| s == "connected"),
        address: text(l, "ipAddress"),
        ssid: text(l, "ssid"),
    }
}

/// A firmware with nothing to report answers the serial as one of these (luna.js NO_SERIAL).
fn clean_serial(s: &str) -> Option<String> {
    let s = s.trim();
    let none = ["", "unknown", "none", "null", "(null)", "n/a", "0"];
    (!none.contains(&s.to_ascii_lowercase().as_str())).then(|| s.to_string())
}

/// Bytes as df -h writes them: 1024-based, one decimal under ten.
pub fn human(bytes: u64) -> String {
    let mut v = bytes as f64;
    let mut unit = "";
    for u in ["K", "M", "G", "T"] {
        if v < 1024.0 {
            break;
        }
        v /= 1024.0;
        unit = u;
    }
    if unit.is_empty() {
        format!("{bytes}")
    } else if v < 10.0 {
        format!("{v:.1}{unit}")
    } else {
        format!("{v:.0}{unit}")
    }
}

/// How full the file system holding `path` is (statvfs; the app's own folder is on the apps' one).
fn storage_of(path: &str, mount: &str) -> Option<Storage> {
    let c = std::ffi::CString::new(path).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return None;
    }
    let unit = st.f_frsize as u64;
    let (total, free, avail) = (st.f_blocks as u64 * unit, st.f_bfree as u64 * unit, st.f_bavail as u64 * unit);
    let used = total.saturating_sub(free);
    let percent = if used + avail > 0 { (used * 100).div_ceil(used + avail) } else { 0 };
    Some(Storage {
        mount: mount.into(),
        size: human(total),
        used: human(used),
        percent: format!("{percent}%"),
        free: human(avail),
    })
}

/// The root helper as a command root can run, from the app's folder as root sees it or as the jail
/// shows it, whichever has the script.
fn root_script(root_dir: &str, jail_dir: &str, script: &str) -> String {
    let dirs = [root_dir, jail_dir].map(luna::quote).join(" ");
    format!(
        r#"run() {{ for d in {dirs}; do [ -f "$d/scripts/{script}" ] && {{ /bin/sh "$d/scripts/{script}" "$@"; return; }}; done; echo "error no {script}"; }}; run"#
    )
}

/// clone.sh's last line: "ok <id>", "error exists", "error <why>".
pub fn clone_answer(stdout: &str) -> Result<String, Fail> {
    let last = stdout.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("");
    if let Some(id) = last.strip_prefix("ok ") {
        return Ok(id.trim().to_string());
    }
    match last.strip_prefix("error ") {
        Some("exists") => Err(Fail::Exists),
        Some(why) => Err(Fail::Failed(why.to_string())),
        None => Err(Fail::Failed(format!("no answer: {}", last.chars().take(200).collect::<String>()))),
    }
}

impl Source {
    pub fn sim(root: bool) -> Source {
        let devices = vec![
            BtDevice { address: "00:11:22:33:44:55".into(), name: "Soundbar (dev)".into(), connected: true },
            BtDevice { address: "66:77:88:99:AA:BB".into(), name: "Headphones (dev)".into(), connected: false },
        ];
        Source::Sim(Arc::new(Mutex::new(SimTv { root, energy: "auto".into(), output: "tv_speaker".into(), devices })))
    }

    pub fn is_sim(&self) -> bool {
        matches!(self, Source::Sim(_))
    }

    /// The simulator: Ok when it plays a rooted TV, else what a TV without root says.
    fn sim_root(sim: &Mutex<SimTv>) -> Result<(), Fail> {
        if sim.lock().unwrap().root {
            Ok(())
        } else {
            Err(Fail::NeedRoot("simulator without root".into()))
        }
    }

    /// Reads one of the TV's settings (energySaving, soundOutput).
    pub fn read_setting(&self, key: &'static str, tx: &Sender<Msg>) {
        let value = match self {
            Source::Tv { .. } => {
                let cands = setting_cands(key, |c| json!({ "category": c, "keys": [key] }), "getSystemSettings");
                TV_BUS.read(&cands, |v| pick_setting(v, key))
            }
            Source::Sim(s) => {
                let s = s.lock().unwrap();
                Ok(if key == "soundOutput" { s.output.clone() } else { s.energy.clone() })
            }
        };
        match value {
            Ok(v) => send(tx, Msg::Setting(key, v)),
            Err(e) => crate::log!("read {key}: {e:?}"),
        }
    }

    /// Writes one of the TV's settings; energySaving takes energySavingModified with it, which is what
    /// the TV's own picture menu reads to show the level as the user's.
    pub fn write_setting(&self, key: &'static str, value: &str, eco: bool, tx: &Sender<Msg>) {
        let result = match self {
            Source::Tv { .. } => {
                let payload = |c: &str| {
                    let mut settings = serde_json::Map::new();
                    settings.insert(key.into(), json!(value));
                    if key == "energySaving" {
                        settings.insert("energySavingModified".into(), json!("true"));
                    }
                    json!({ "category": c, "settings": settings })
                };
                TV_BUS.write(&setting_cands(key, payload, "setSystemSettings"))
            }
            Source::Sim(s) => Source::sim_root(s).inspect(|_| {
                let mut s = s.lock().unwrap();
                *(if key == "soundOutput" { &mut s.output } else { &mut s.energy }) = value.to_string();
            }),
        };
        send(tx, Msg::Wrote { key, value: value.into(), eco, result });
    }

    /// Turns the picture off (the TV and the sound stay on), or back on. No standbyMode: with it the
    /// panel goes dark but the backlight stays on (luna.js turnOffScreen).
    pub fn screen(&self, on: bool, tx: &Sender<Msg>) {
        let method = if on { "turnOnScreen" } else { "turnOffScreen" };
        let result = match self {
            Source::Tv { .. } => TV_BUS.write(&[cand(format!("{TVPOWER}/power/{method}"), json!({}))]),
            Source::Sim(s) => Source::sim_root(s),
        };
        if on {
            if let Err(e) = result {
                crate::log!("screen on: {e:?}");
            }
        } else {
            send(tx, Msg::ScreenOff(result));
        }
    }

    /// Restarts the TV (the sleep service; tvpower's reboot powers it off) or turns it off.
    pub fn power(&self, restart: bool, tx: &Sender<Msg>) {
        let result = match self {
            Source::Tv { .. } => {
                let p: Value = serde_json::from_str(REASON).unwrap();
                let cands = if restart {
                    [
                        cand(format!("{SLEEP}/shutdown/machineReboot"), p.clone()),
                        cand(format!("{POWER}/shutdown/machineReboot"), p),
                    ]
                } else {
                    [
                        cand(format!("{TVPOWER}/power/powerOff"), p.clone()),
                        cand(format!("{POWER}/shutdown/machineOff"), p),
                    ]
                };
                TV_BUS.write(&cands)
            }
            Source::Sim(s) => Source::sim_root(s).inspect(|_| {
                crate::log!("simulator: would {}", if restart { "restart" } else { "power off" });
            }),
        };
        send(tx, Msg::Power(result));
    }

    /// The adapter, then the paired audio devices (luna.js btAdapter, btDevices).
    pub fn bt_poll(&self, announce: bool, tx: &Sender<Msg>) {
        let (devices, adapter) = match self {
            Source::Tv { .. } => {
                let adapter = TV_BUS.read(&[cand(format!("{BT2}/adapter/getStatus"), json!({}))], pick_adapter).ok();
                let cands = [
                    cand(format!("{BT}/gap/getTrustedDevices"), json!({ "service": "audio" })),
                    cand(format!("{BT2}/device/getPairedDevices"), json!({})),
                ];
                let devices = TV_BUS.read(&cands, pick_devices);
                if let Err(e) = &devices {
                    crate::log!("bluetooth devices: {e:?}");
                }
                (devices.ok(), adapter)
            }
            Source::Sim(s) => {
                std::thread::sleep(Duration::from_millis(50));
                let s = s.lock().unwrap();
                (Some(s.devices.clone()), Some(Adapter { powered: true, address: Some("A0:11:22:33:44:77".into()) }))
            }
        };
        send(tx, Msg::Bt { devices, adapter, announce });
    }

    /// Connects the audio profile of a paired device, or disconnects a connected one.
    pub fn bt_toggle(&self, dev: &BtDevice, tx: &Sender<Msg>) {
        let m = if dev.connected { "disconnect" } else { "connect" };
        let a = &dev.address;
        let result = match self {
            Source::Tv { .. } => TV_BUS.write(&[
                cand(format!("{BT}/service/{m}"), json!({ "service": "audio", "address": a })),
                cand(format!("{BT2}/a2dp/{m}"), json!({ "address": a })),
            ]),
            Source::Sim(s) => Source::sim_root(s).inspect(|_| {
                let mut s = s.lock().unwrap();
                for d in s.devices.iter_mut() {
                    d.connected = d.address == *a && !dev.connected;
                }
            }),
        };
        send(tx, Msg::BtToggled(result));
    }

    /// The System section, one part at a time (settings.js loadSystem).
    pub fn system(&self, tx: &Sender<Msg>) {
        let part = |p: SysPart| send(tx, Msg::System(p));
        let Source::Tv { jail_dir, .. } = self else {
            let root = matches!(self, Source::Sim(s) if s.lock().unwrap().root);
            part(SysPart::Os(Os {
                name: Some("webOS TV (simulator)".into()),
                release: Some("7.4.0".into()),
                build: Some("dev".into()),
                kernel: Some("5.4.96".into()),
            }));
            part(SysPart::Device { model: Some("SIMULATOR".into()), firmware: Some("00.00.00".into()), uhd: true });
            if root {
                part(SysPart::Serial("000DEVSIM".into()));
            }
            part(SysPart::Uptime(3.0 * 86_400.0 + 4.0 * 3600.0 + 12.0 * 60.0));
            let wifi = Link { connected: true, address: Some("192.168.1.42".into()), ssid: Some("Wi-Fi (dev)".into()) };
            part(SysPart::Net { wifi, wired: Link::default() });
            part(SysPart::Macs { wifi: Some("a0:11:22:33:44:55".into()), wired: Some("a0:11:22:33:44:66".into()) });
            part(SysPart::BtMac("a0:11:22:33:44:77".into()));
            part(SysPart::Storage(Storage {
                mount: "/media/developer/apps".into(),
                size: "3.9G".into(),
                used: "1.2G".into(),
                percent: "31%".into(),
                free: "2.7G".into(),
            }));
            return;
        };
        let os_keys =
            json!({ "parameters": ["webos_name", "webos_release", "webos_build_id", "core_os_kernel_version"] });
        if let Ok(os) = TV_BUS.read(&[cand(format!("{SYSSERVICE}/osInfo/query"), os_keys)], pick_os) {
            part(SysPart::Os(os));
        }
        let keys = json!({ "keys": ["modelName", "firmwareVersion", "UHD"] });
        let device = TV_BUS.read(&[cand(format!("{SYSPROP}/getSystemInfo"), keys)], |v| {
            let (model, firmware) = (text(v, "modelName"), text(v, "firmwareVersion"));
            let uhd = v.get("UHD").is_some_and(|u| u == true || u == "true");
            (model.is_some() || firmware.is_some()).then_some(SysPart::Device { model, firmware, uhd })
        });
        if let Ok(d) = device {
            part(d);
        }
        // Its own read: a firmware that refuses this one key would lose the model with it. nyx reads it
        // from the hardware, as root, when the service will not part with it.
        let serial = TV_BUS
            .read(&[cand(format!("{SYSPROP}/getSystemInfo"), json!({ "keys": ["serialNumber"] }))], |v| {
                text(v, "serialNumber").and_then(|s| clean_serial(&s))
            })
            .ok()
            .or_else(|| tv_root("nyx-cmd DeviceInfo query serial_number").ok().and_then(|e| clean_serial(&e.stdout)));
        if let Some(s) = serial {
            part(SysPart::Serial(s));
        }
        let uptime =
            std::fs::read_to_string("/proc/uptime").ok().or_else(|| tv_root("cat /proc/uptime").ok().map(|e| e.stdout));
        if let Some(secs) = uptime.and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok()) {
            part(SysPart::Uptime(secs));
        }
        let net = TV_BUS.read(&[cand(format!("{NETWORK}/getStatus"), json!({}))], |v| {
            (v.get("wifi").is_some() || v.get("wired").is_some())
                .then(|| SysPart::Net { wifi: pick_link(v.get("wifi")), wired: pick_link(v.get("wired")) })
        });
        if let Ok(n) = net {
            part(n);
        }
        let macs = TV_BUS.read(&[cand(format!("{NETWORK}/getinfo"), json!({}))], |v| {
            let mac = |k: &str| v.get(k).and_then(|i| text(i, "macAddress"));
            let (wifi, wired) = (mac("wifiInfo"), mac("wiredInfo"));
            (wifi.is_some() || wired.is_some()).then_some(SysPart::Macs { wifi, wired })
        });
        if let Ok(m) = macs {
            part(m);
        }
        let adapter = TV_BUS.read(&[cand(format!("{BT2}/adapter/getStatus"), json!({}))], pick_adapter);
        if let Some(a) = adapter.ok().and_then(|a| a.address) {
            part(SysPart::BtMac(a));
        }
        if let Some(st) = storage_of(jail_dir, "/media/developer/apps") {
            part(SysPart::Storage(st));
        }
    }

    /// The TV's UTC offset from its system service (the zone file may be out of the jail's reach).
    pub fn offset(&self, tx: &Sender<Msg>) {
        if let Source::Tv { .. } = self {
            match tv_direct("luna://com.palm.systemservice/time/getSystemTime", "{}") {
                Ok(v) => {
                    if let Some(off) = v.get("offset").and_then(Value::as_i64) {
                        send(tx, Msg::Offset(off as i32));
                    }
                }
                Err(e) => crate::log!("getSystemTime: {e}"),
            }
        }
    }

    /// Installs a copy of the app under `new_id` (Tweaks -> Switch app ID): clone.sh as root.
    pub fn clone_app(&self, new_id: &str, tx: &Sender<Msg>) {
        let result = match self {
            Source::Tv { root_dir, jail_dir } => {
                let cmd = format!("{} {}", root_script(root_dir, jail_dir, "clone.sh"), luna::quote(new_id));
                let t0 = Instant::now();
                match luna::root_exec(&cmd, CLONE) {
                    Ok(out) => {
                        let (o, e) = (out.stdout.trim(), out.stderr.trim());
                        crate::log!("clone {new_id}: {o} {e} ({} ms)", t0.elapsed().as_millis());
                        clone_answer(&out.stdout)
                    }
                    Err(e) => Err(Fail::NeedRoot(e)),
                }
            }
            Source::Sim(s) => {
                std::thread::sleep(Duration::from_millis(300));
                Source::sim_root(s).and_then(|_| {
                    if new_id == "netflix" {
                        Err(Fail::Exists)
                    } else {
                        Ok(new_id.to_string())
                    }
                })
            }
        };
        send(tx, Msg::Cloned(result));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn refused(_: &str, _: &str) -> Result<Value, String> {
        Err("Denied method call".into())
    }

    #[test]
    fn a_refusal_goes_to_root_and_no_root_says_so() {
        let no_root = |_: &str| -> Result<Exec, String> { Err("Unknown service".into()) };
        let bus = Bus { direct: &refused, root: &no_root };
        let cands = setting_cands("energySaving", |c| json!({ "category": c }), "setSystemSettings");
        assert_eq!(cands.len(), 6, "two service names, three categories");
        assert_eq!(bus.write(&cands), Err(Fail::NeedRoot("Unknown service".into())));
        assert!(matches!(bus.read(&cands, |v| pick_setting(v, "energySaving")), Err(Fail::NeedRoot(_))));
    }

    #[test]
    fn root_answers_and_refusals() {
        let script = RefCell::new(String::new());
        let root = |cmd: &str| -> Result<Exec, String> {
            *script.borrow_mut() = cmd.to_string();
            Ok(Exec {
                stdout: "{\"returnValue\":false,\"errorText\":\"no category\"}\n{\"returnValue\":true,\"settings\":{\"energySaving\":\"max\"}}\n".into(),
                stderr: String::new(),
            })
        };
        let bus = Bus { direct: &refused, root: &root };
        let cands =
            setting_cands("energySaving", |c| json!({ "category": c, "keys": ["energySaving"] }), "getSystemSettings");
        assert_eq!(bus.read(&cands, |v| pick_setting(v, "energySaving")), Ok("max".to_string()));
        assert_eq!(script.borrow().matches("luna-send -n 1 ").count(), 6, "every candidate, in one exec");
        assert!(!script.borrow().contains("exit 0"), "a read asks them all");
        assert_eq!(bus.write(&cands), Ok(()));
        assert!(script.borrow().contains("exit 0"), "a write stops at the first that takes it");
        let refuses = |_: &str| -> Result<Exec, String> {
            Ok(Exec { stdout: "{\"returnValue\":false,\"errorText\":\"Bad value\"}".into(), stderr: String::new() })
        };
        let bus = Bus { direct: &refused, root: &refuses };
        assert_eq!(bus.write(&cands), Err(Fail::Failed("Bad value".into())), "root, but the TV said no");
        let ok = |_: &str, _: &str| -> Result<Value, String> { Ok(json!({ "returnValue": true })) };
        let never = |_: &str| -> Result<Exec, String> { panic!("no root needed") };
        assert_eq!(Bus { direct: &ok, root: &never }.write(&cands), Ok(()));
    }

    #[test]
    fn bluetooth_replies() {
        let trusted = json!({ "returnValue": true, "trustedDevices": [
            { "address": "00:11:22:33:44:55", "name": "Bar", "state": true },
            { "address": "nope", "name": "x" },
            { "address": "66:77:88:99:aa:bb", "friendlyName": "Phones", "connectedProfiles": [] }
        ]});
        let d = pick_devices(&trusted).unwrap();
        assert_eq!(d.len(), 2);
        assert!(d[0].connected && !d[1].connected);
        assert_eq!(d[1].name, "Phones");
        assert_eq!(pick_devices(&json!({ "returnValue": true, "devices": [] })), Some(vec![]), "nothing paired");
        assert_eq!(pick_devices(&json!({ "other": [{ "address": "00:11:22:33:44:55" }] })).unwrap().len(), 1);
        assert_eq!(pick_devices(&json!({ "returnValue": true })), None);
        let a =
            pick_adapter(&json!({ "adapters": [{ "powered": true, "adapterAddress": "a0:11:22:33:44:77" }] })).unwrap();
        assert!(a.powered);
        assert_eq!(a.address.as_deref(), Some("a0:11:22:33:44:77"));
        assert_eq!(pick_adapter(&json!({ "returnValue": true })), None);
    }

    #[test]
    fn system_replies() {
        let os = pick_os(&json!({ "webos_name": "webOS TV", "webos_release": "7.4.0" })).unwrap();
        assert_eq!(os.release.as_deref(), Some("7.4.0"));
        assert_eq!(pick_os(&json!({ "returnValue": true })), None);
        let l = pick_link(Some(&json!({ "state": "connected", "ipAddress": "10.0.0.2", "ssid": "Home" })));
        assert!(l.connected && l.ssid.as_deref() == Some("Home"));
        assert_eq!(clean_serial(" (null) "), None);
        assert_eq!(clean_serial("504KCXYZ\n").as_deref(), Some("504KCXYZ"));
        assert_eq!(human(512), "512");
        assert_eq!(human(4_187_593_113), "3.9G");
        assert_eq!(human(12 * 1024 * 1024 * 1024), "12G");
        assert!(storage_of("/", "/").is_some());
    }

    #[test]
    fn clone_answers_and_script() {
        assert_eq!(clone_answer("[1/5]\nok ivi\n"), Ok("ivi".into()));
        assert_eq!(clone_answer("error exists\n"), Err(Fail::Exists));
        assert_eq!(clone_answer("error bad id"), Err(Fail::Failed("bad id".into())));
        assert!(matches!(clone_answer(""), Err(Fail::Failed(_))));
        assert!(matches!(clone_answer("look at this"), Err(Fail::Failed(_))), "no ok in front: no success");
        let dir = std::env::temp_dir().join(format!("settings-root-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::write(dir.join("scripts/clone.sh"), "echo \"ok $1\"\n").unwrap();
        let cmd = format!("{} {}", root_script("/nowhere", dir.to_str().unwrap(), "clone.sh"), luna::quote("it's"));
        let out = std::process::Command::new("/bin/sh").arg("-c").arg(&cmd).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), "ok it's\n");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_simulator_plays_a_tv() {
        let (tx, rx) = std::sync::mpsc::channel();
        let sim = Source::sim(false);
        sim.write_setting("energySaving", "max", false, &tx);
        assert!(matches!(rx.recv().unwrap(), Msg::Wrote { result: Err(Fail::NeedRoot(_)), .. }));
        sim.read_setting("energySaving", &tx);
        assert!(matches!(rx.recv().unwrap(), Msg::Setting("energySaving", v) if v == "auto"));
        let rooted = Source::sim(true);
        rooted.write_setting("soundOutput", "bt_soundbar", false, &tx);
        assert!(matches!(rx.recv().unwrap(), Msg::Wrote { result: Ok(()), .. }));
        rooted.read_setting("soundOutput", &tx);
        assert!(matches!(rx.recv().unwrap(), Msg::Setting(_, v) if v == "bt_soundbar"));
        rooted.clone_app("netflix", &tx);
        assert!(matches!(rx.recv().unwrap(), Msg::Cloned(Err(Fail::Exists))));
    }
}
