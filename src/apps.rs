//! The list of apps the dock shows, out of the app manager's reply. The rules are the web dock's
//! (webocu-dock source/js/dock.js userApps, iconPath, letterColour): system apps out, by title.

use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    pub id: String,
    pub title: String,
    /// The icon file on the TV (absolute), largeIcon first.
    pub icon: Option<String>,
    /// iconColor or bgColor when it is a plain hex colour.
    pub colour: Option<[u8; 3]>,
    /// A TV input (HDMI...): hidden until switched on in Settings -> Apps.
    pub input: bool,
}

/// The entries of a listApps (`apps`) or listLaunchPoints (`launchPoints`) reply.
pub fn entries(reply: &str) -> Result<Vec<Value>, String> {
    let v: Value = serde_json::from_str(reply.trim()).map_err(|e| format!("bad list: {e}"))?;
    if v.get("returnValue").and_then(Value::as_bool) == Some(false) {
        let why = v.get("errorText").and_then(Value::as_str).unwrap_or("returnValue false");
        return Err(why.to_string());
    }
    for key in ["apps", "launchPoints"] {
        if let Some(list) = v.get(key).and_then(Value::as_array) {
            return Ok(list.clone());
        }
    }
    Err("no apps in the reply".into())
}

fn text(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

/// The user apps, as the dock lists them: no system app (`systemApp`, or a launch point that is not
/// `removable`), nothing invisible, not the dock itself; by title, then id.
pub fn user_apps(list: &[Value], own_id: &str) -> Vec<App> {
    let out: Vec<App> = list
        .iter()
        .filter(|a| {
            let id = text(a, "id");
            !id.is_empty()
                && a.get("systemApp").and_then(Value::as_bool) != Some(true)
                && a.get("removable").and_then(Value::as_bool) != Some(false)
                && a.get("visible").and_then(Value::as_bool) != Some(false)
                && id != own_id
        })
        .map(|a| {
            let id = text(a, "id");
            let title = text(a, "title");
            App {
                title: if title.is_empty() { id.clone() } else { title },
                icon: icon_path(a),
                colour: hex(&text(a, "iconColor")).or_else(|| hex(&text(a, "bgColor"))),
                id,
                input: false,
            }
        })
        .collect();
    let mut out = unique(out);
    out.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()).then_with(|| a.id.cmp(&b.id)));
    out
}

/// One entry per id, the first; it takes the icon and the colour of a repeat when it has none. The id
/// is the key of the order, the switches and the icons, and the app manager can name an app twice.
fn unique(list: Vec<App>) -> Vec<App> {
    let mut out: Vec<App> = Vec::with_capacity(list.len());
    for app in list {
        match out.iter_mut().find(|a| a.id == app.id) {
            Some(first) => {
                if first.icon.is_none() {
                    first.icon = app.icon;
                }
                if first.colour.is_none() {
                    first.colour = app.colour;
                }
            }
            None => out.push(app),
        }
    }
    out
}

/// Appends the TV's inputs whose id is not in `list` yet.
pub fn add_inputs(list: &mut Vec<App>, inputs: Vec<App>) {
    for input in inputs {
        if !list.iter().any(|a| a.id == input.id) {
            list.push(input);
        }
    }
}

/// The TV's inputs (eim getAllInputStatus `devices`) by port, each with the icon of its own entry in
/// the full app list `raw` (com.webos.app.hdmi1 ...), as dock.js combine() borrows it.
pub fn inputs(reply: &str, raw: &[Value]) -> Vec<App> {
    let Ok(v) = serde_json::from_str::<Value>(reply.trim()) else { return Vec::new() };
    let mut out: Vec<(i64, App)> = v
        .get("devices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|d| {
            let id = text(d, "appId");
            if id.is_empty() {
                return None;
            }
            let label = text(d, "label");
            let own = raw.iter().find(|a| text(a, "id") == id);
            let app = App {
                title: if label.is_empty() { id.clone() } else { label },
                icon: own.and_then(icon_path),
                colour: own.and_then(|a| hex(&text(a, "iconColor"))),
                id,
                input: true,
            };
            Some((d.get("port").and_then(Value::as_i64).unwrap_or(0), app))
        })
        .collect();
    out.sort_by_key(|(port, _)| *port);
    out.into_iter().map(|(_, a)| a).collect()
}

/// largeIcon, else icon; a relative path is inside the app's folder.
pub fn icon_path(app: &Value) -> Option<String> {
    let mut path = text(app, "largeIcon");
    if path.is_empty() {
        path = text(app, "icon");
    }
    if path.is_empty() || path.contains("://") {
        return None;
    }
    if path.starts_with('/') {
        return Some(path);
    }
    let folder = text(app, "folderPath");
    if folder.is_empty() {
        return None;
    }
    Some(format!("{}/{}", folder.trim_end_matches('/'), path))
}

/// `#rgb` or `#rrggbb`.
pub fn hex(s: &str) -> Option<[u8; 3]> {
    let h = s.strip_prefix('#')?;
    if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let d = |i: usize, n: usize| u8::from_str_radix(&h[i..i + n], 16).ok();
    match h.len() {
        3 => Some([d(0, 1)? * 17, d(1, 1)? * 17, d(2, 1)? * 17]),
        6 => Some([d(0, 2)?, d(2, 2)?, d(4, 2)?]),
        _ => None,
    }
}

const LETTER_COLOURS: [[u8; 3]; 8] = [
    [0x7c, 0x3a, 0xed],
    [0xdc, 0x26, 0x26],
    [0x05, 0x96, 0x69],
    [0x02, 0x84, 0xc7],
    [0xea, 0x58, 0x0c],
    [0xdb, 0x27, 0x77],
    [0xca, 0x8a, 0x04],
    [0x4f, 0x46, 0xe5],
];

/// The colour of a letter tile: the app's own, else one of eight picked by the id (the sum of its
/// UTF-16 units modulo 997, as the web dock counts).
pub fn letter_colour(app: &App) -> [u8; 3] {
    if let Some(c) = app.colour {
        return c;
    }
    let sum = app.id.encode_utf16().fold(0u32, |s, u| (s + u as u32) % 997);
    LETTER_COLOURS[(sum % 8) as usize]
}

/// The letter on a tile without an icon.
pub fn letter(app: &App) -> String {
    match app.title.trim_start().chars().next() {
        Some(c) => c.to_uppercase().collect(),
        None => "?".into(),
    }
}

/// Where the root helper puts a copy of an app's icon (the app's own folder).
pub fn cached_icon(cache_dir: &str, id: &str) -> String {
    format!("{cache_dir}/icons/{id}.png")
}

/// An app id that is safe as a file name and a shell word.
pub fn plain_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn list() -> Vec<Value> {
        entries(
            &json!({"returnValue": true, "apps": [
                {"id": "com.webos.app.home", "title": "Home", "systemApp": true},
                {"id": "youtube.leanback.v4", "title": "YouTube", "largeIcon": "/usr/palm/applications/youtube.leanback.v4/large.png", "iconColor": "#e62117"},
                {"id": "b.app", "title": "beta", "icon": "icon.png", "folderPath": "/media/cryptofs/apps/usr/palm/applications/b.app/"},
                {"id": "a.app", "title": "Beta", "removable": true},
                {"id": "hidden.app", "title": "Hidden", "visible": false},
                {"id": "lp.system", "title": "Settings", "removable": false},
                {"id": "webocu.dock", "title": "Dock"},
                {"id": "no.title"},
                {"title": "no id"}
            ]})
            .to_string(),
        )
        .unwrap()
    }

    #[test]
    fn filters_and_sorts_like_the_web_dock() {
        let apps = user_apps(&list(), "webocu.dock");
        let ids: Vec<&str> = apps.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["a.app", "b.app", "no.title", "youtube.leanback.v4"]);
        assert_eq!(apps[2].title, "no.title");
    }

    #[test]
    fn one_entry_per_id() {
        let raw = entries(
            &json!({"returnValue": true, "apps": [
                {"id": "bylampa.tv", "title": "ByLampa"},
                {"id": "zeta.app", "title": "Zeta"},
                {"id": "bylampa.tv", "title": "ByLampa 2", "largeIcon": "/a/bylampa.png", "iconColor": "#fff"}
            ]})
            .to_string(),
        )
        .unwrap();
        let mut apps = user_apps(&raw, "x");
        assert_eq!(apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["bylampa.tv", "zeta.app"]);
        assert_eq!(apps[0].title, "ByLampa");
        assert_eq!(apps[0].icon.as_deref(), Some("/a/bylampa.png"));
        assert_eq!(apps[0].colour, Some([255, 255, 255]));
        let input = |id: &str| App { id: id.into(), title: id.into(), input: true, ..Default::default() };
        add_inputs(&mut apps, vec![input("zeta.app"), input("com.webos.app.hdmi1")]);
        assert_eq!(
            apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            ["bylampa.tv", "zeta.app", "com.webos.app.hdmi1"]
        );
        assert!(!apps[1].input);
    }

    #[test]
    fn icon_paths() {
        let apps = user_apps(&list(), "x");
        let by = |id: &str| apps.iter().find(|a| a.id == id).unwrap().icon.clone();
        assert_eq!(by("b.app").as_deref(), Some("/media/cryptofs/apps/usr/palm/applications/b.app/icon.png"));
        assert_eq!(by("youtube.leanback.v4").as_deref(), Some("/usr/palm/applications/youtube.leanback.v4/large.png"));
        assert_eq!(by("a.app"), None);
    }

    #[test]
    fn launch_points_and_errors() {
        let lp = entries(r#"{"returnValue":true,"launchPoints":[{"id":"x","title":"X"}]}"#).unwrap();
        assert_eq!(lp.len(), 1);
        assert_eq!(
            entries(r#"{"returnValue":false,"errorText":"Denied method call"}"#).unwrap_err(),
            "Denied method call"
        );
    }

    #[test]
    fn colours() {
        assert_eq!(hex("#e62117"), Some([0xe6, 0x21, 0x17]));
        assert_eq!(hex("#fff"), Some([255, 255, 255]));
        assert_eq!(hex("red"), None);
        assert_eq!(hex("#12345"), None);
        let app = |id: &str| App { id: id.into(), title: id.into(), ..Default::default() };
        // "ab": 97 + 98 = 195, 195 % 8 = 3
        assert_eq!(letter_colour(&app("ab")), LETTER_COLOURS[3]);
        let own = App { colour: Some([1, 2, 3]), ..app("ab") };
        assert_eq!(letter_colour(&own), [1, 2, 3]);
    }

    #[test]
    fn letters() {
        let app = |t: &str| App { id: "x".into(), title: t.into(), ..Default::default() };
        assert_eq!(letter(&app("  netflix")), "N");
        assert_eq!(letter(&app("ютуб")), "Ю");
        assert_eq!(letter(&app("   ")), "?");
    }

    #[test]
    fn inputs_by_port_with_their_icons() {
        let reply = r#"{"returnValue":true,"devices":[
            {"appId":"com.webos.app.hdmi2","label":"HDMI 2","port":2},
            {"appId":"com.webos.app.hdmi1","label":"","port":1},
            {"label":"no app"}]}"#;
        let raw = vec![
            json!({"id":"com.webos.app.hdmi1","icon":"hdmi.png","folderPath":"/usr/palm/applications/com.webos.app.hdmi1"}),
        ];
        let ins = inputs(reply, &raw);
        assert_eq!(
            ins.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            ["com.webos.app.hdmi1", "com.webos.app.hdmi2"]
        );
        assert_eq!(ins[0].title, "com.webos.app.hdmi1");
        assert_eq!(ins[0].icon.as_deref(), Some("/usr/palm/applications/com.webos.app.hdmi1/hdmi.png"));
        assert!(ins.iter().all(|a| a.input));
    }

    #[test]
    fn plain_ids() {
        assert!(plain_id("com.webos.app.hdmi1"));
        assert!(!plain_id("a b"));
        assert!(!plain_id("x';rm"));
        assert!(!plain_id(""));
    }
}
