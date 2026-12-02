//! Who the app is at run time. A copy made by Tweaks -> Switch app ID (pkg/scripts/clone.sh) runs this
//! same binary under another application ID, so nothing about the ID is fixed at build time: it is the
//! app manager's APPID, else the `id` of the appinfo.json next to the binary, and every path follows
//! from it (the settings, the root view of the app's folder). The log is in the jail's /tmp, which is
//! the app's own already.

use std::path::Path;

pub const DEFAULT_ID: &str = "webocu.settings";
pub const BIN: &str = "webocu-settings";

#[derive(Clone, Debug)]
pub struct Ident {
    pub id: String,
    /// The app's folder as the jail shows it (where the binary is).
    pub jail_dir: String,
    /// The app's folder as root sees it (a Developer Mode install).
    pub root_dir: String,
    /// The settings file: the app's folder outside its package, as the web apps keep one (writable from
    /// the jail, it outlives a reinstall).
    pub prefs: String,
    pub log: String,
}

impl Ident {
    pub fn on_tv() -> Ident {
        let jail_dir = exe_dir();
        let from_env = std::env::var("APPID").ok().filter(|s| plain_id(s));
        let from_file =
            || std::fs::read_to_string(format!("{jail_dir}/appinfo.json")).ok().and_then(|s| appinfo_id(&s));
        let id = from_env.or_else(from_file).unwrap_or_else(|| DEFAULT_ID.into());
        Ident::new(id, jail_dir)
    }

    pub fn new(id: String, jail_dir: String) -> Ident {
        Ident {
            root_dir: format!("/media/developer/apps/usr/palm/applications/{id}"),
            prefs: format!("/media/developer/apps/var/lib/webocu/{id}/settings.json"),
            log: format!("/tmp/{BIN}.log"),
            id,
            jail_dir,
        }
    }
}

/// The folder the running binary is in (the app's folder as the jail shows it).
pub fn exe_dir() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| ".".into())
}

/// The `id` of an appinfo.json, when it is a plain application ID.
pub fn appinfo_id(text: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    v.get("id").and_then(|i| i.as_str()).filter(|s| plain_id(s)).map(str::to_string)
}

/// An application ID that is safe in a path and a shell word: letters, digits, dots, dashes and
/// underscores, not starting with a dot or a dash (clone.sh checks the same).
pub fn plain_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && !s.starts_with(['.', '-'])
        && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_paths() {
        assert_eq!(appinfo_id(r#"{"id": "ivi", "type": "native"}"#).as_deref(), Some("ivi"));
        assert_eq!(appinfo_id(r#"{"id": "../etc"}"#), None);
        assert_eq!(appinfo_id("not json"), None);
        for good in ["webocu.settings", "com.685631.3411", "yota.play", "a_b-c"] {
            assert!(plain_id(good), "{good}");
        }
        for bad in ["", ".x", "-x", "a b", "a/b", "a;b", "$(id)"] {
            assert!(!plain_id(bad), "{bad}");
        }
        let i = Ident::new("netflix".into(), "/jail/app".into());
        assert_eq!(i.prefs, "/media/developer/apps/var/lib/webocu/netflix/settings.json");
        assert_eq!(i.root_dir, "/media/developer/apps/usr/palm/applications/netflix");
    }
}
