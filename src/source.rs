//! Where the list, the icons and the launches come from, off the main thread.
//!
//! On the TV the app is jailed: it may not call listApps and cannot see other apps' folders. So the
//! root helper (pkg/scripts/collect.sh, run through the Homebrew Channel's exec) writes the list and
//! copies the icons into the app's own folder (cache/), which the app reads. Without root the app
//! falls back to listLaunchPoints on its own (letters instead of icons it cannot read).
//!
//! In the simulator everything is read from a fixtures folder (make fixtures) or a built-in sample.

use crate::apps::{self, App};
use crate::luna;
use crate::paint::{self, Rgba};
use std::path::Path;
use std::sync::mpsc::Sender;
use std::time::Duration;

pub enum Msg {
    /// A list and where it came from.
    Apps(Vec<App>, &'static str),
    Failed(String),
    /// An icon baked for the tile (ICON_BAKE square, corners cut).
    Icon(String, Rgba),
    Launched {
        id: String,
        title: String,
        ok: bool,
        why: String,
    },
    /// The TV's offset from UTC, minutes.
    Offset(i32),
    /// A power or screen request the TV did not take.
    PowerFailed,
    /// The screen went off: the dock goes.
    ScreenOff,
    /// The HOME button was (re)assigned: whether it is on now, or why not.
    HomeKey(bool, Result<(), String>),
    /// A background baked on a worker (the Settings window's, ahead of its opening).
    Baked(crate::ui::BackKey, Rgba),
}

#[derive(Clone)]
pub enum Source {
    Tv { dir: String, root_dir: String },
    Sim { dir: Option<String> },
}

const ICON_SIZE: i32 = crate::layout::ICON_BAKE;

impl Source {
    pub fn cache_dir(&self) -> Option<String> {
        match self {
            Source::Tv { dir, .. } => Some(format!("{dir}/cache")),
            Source::Sim { .. } => None,
        }
    }

    /// The list the app can draw at once, before asking the TV: the cache the root helper left.
    /// The user apps, then the TV's inputs (cache/inputs.json, the eim reply the root helper saves).
    pub fn cached(&self, own_id: &str) -> Option<Vec<App>> {
        let dir = match self {
            Source::Tv { dir, .. } => format!("{dir}/cache"),
            Source::Sim { dir: Some(d) } => d.clone(),
            Source::Sim { dir: None } => return Some(sample()),
        };
        let raw = apps::entries(&std::fs::read_to_string(format!("{dir}/apps.json")).ok()?).ok()?;
        let mut list = apps::user_apps(&raw, own_id);
        if let Ok(reply) = std::fs::read_to_string(format!("{dir}/inputs.json")) {
            apps::add_inputs(&mut list, apps::inputs(&reply, &raw));
        }
        Some(list)
    }

    /// The file to read app `app`'s icon from.
    fn icon_file(&self, app: &App) -> Option<String> {
        match self {
            Source::Tv { dir, .. } => Some(apps::cached_icon(&format!("{dir}/cache"), &app.id)),
            Source::Sim { dir: Some(d) } => app.icon.as_ref().map(|p| format!("{d}/fs{p}")),
            Source::Sim { dir: None } => None,
        }
    }

    /// Decodes and bakes the icons of `list` that can be read, one message each.
    pub fn send_icons(&self, list: &[App], tx: &Sender<Msg>) {
        for app in list {
            let Some(file) = self.icon_file(app) else { continue };
            let Ok(bytes) = std::fs::read(&file) else { continue };
            match paint::decode_png(&bytes) {
                Ok(img) => {
                    let _ = tx.send(Msg::Icon(app.id.clone(), bake_icon(&img)));
                    crate::sdl::wake();
                }
                Err(e) => crate::log!("icon {}: {e}", app.id),
            }
        }
    }

    /// Reads the list from the TV (as root when the Homebrew Channel lets us), then the icons.
    pub fn refresh(&self, own_id: &str, tx: &Sender<Msg>) {
        let send = |m: Msg| {
            let _ = tx.send(m);
            crate::sdl::wake();
        };
        match self {
            Source::Sim { .. } => {
                if let Some(list) = self.cached(own_id) {
                    send(Msg::Apps(list.clone(), "apps.via.mock"));
                    self.send_icons(&list, tx);
                } else {
                    send(Msg::Failed("no fixtures".into()));
                }
            }
            Source::Tv { root_dir, .. } => {
                let script = root_script(root_dir, &exe_dir());
                let t0 = std::time::Instant::now();
                let listed = luna::root_exec(&format!("{script} list"), Duration::from_secs(15));
                match listed {
                    Ok(out) if out.stdout.contains("ok") => {
                        crate::log!("root list: {} ({} ms)", out.stdout.trim(), t0.elapsed().as_millis());
                        match self.cached(own_id) {
                            Some(list) => {
                                send(Msg::Apps(list.clone(), "apps.via.service"));
                                self.copy_icons(&script, &list);
                                self.send_icons(&list, tx);
                            }
                            None => send(Msg::Failed("the root helper left no readable list".into())),
                        }
                        return;
                    }
                    Ok(out) => crate::log!("root list failed: {} {}", out.stdout.trim(), out.stderr.trim()),
                    Err(e) => crate::log!("root exec unavailable: {e}"),
                }
                // Without root: the launch points the app may read itself; icons it cannot see.
                for uri in [
                    "luna://com.webos.service.applicationmanager/listLaunchPoints",
                    "luna://com.webos.applicationManager/listLaunchPoints",
                ] {
                    match luna::call(uri, "{}", Duration::from_secs(8)).and_then(|r| apps::entries(&r)) {
                        Ok(list) => {
                            let list = apps::user_apps(&list, own_id);
                            crate::log!("{uri}: {} apps", list.len());
                            send(Msg::Apps(list, "apps.via.appmgr"));
                            return;
                        }
                        Err(e) => crate::log!("{uri}: {e}"),
                    }
                }
                send(Msg::Failed("no list from the TV".into()));
            }
        }
    }

    /// Has root copy the PNG icons into cache/icons/<id>.png (only those that changed).
    fn copy_icons(&self, script: &str, list: &[App]) {
        let mut cmd = format!("{script} icons");
        let mut n = 0;
        for app in list {
            if let Some(path) = &app.icon {
                if apps::plain_id(&app.id) && path.to_ascii_lowercase().ends_with(".png") {
                    cmd.push_str(&format!(" {} {}", app.id, luna::quote(path)));
                    n += 1;
                }
            }
        }
        if n == 0 {
            return;
        }
        let t0 = std::time::Instant::now();
        match luna::root_exec(&cmd, Duration::from_secs(20)) {
            Ok(out) => crate::log!("root icons: {} ({} ms)", out.stdout.trim(), t0.elapsed().as_millis()),
            Err(e) => crate::log!("root icons failed: {e}"),
        }
    }

    /// Starts an app (with its launch parameters, a JSON object or ""): the app manager directly,
    /// then as root.
    pub fn launch(&self, id: &str, title: &str, params: &str, tx: &Sender<Msg>) {
        let mut payload = serde_json::json!({ "id": id });
        if let Ok(p) = serde_json::from_str::<serde_json::Value>(params) {
            payload["params"] = p;
        }
        let uris = ["luna://com.webos.service.applicationmanager/launch", "luna://com.webos.applicationManager/launch"];
        let (ok, why) = match self {
            Source::Sim { .. } => {
                std::thread::sleep(Duration::from_millis(400));
                crate::log!("simulator: would launch {id} {params}");
                (true, String::new())
            }
            Source::Tv { .. } => request(&uris, &payload.to_string()),
        };
        let _ = tx.send(Msg::Launched { id: id.into(), title: title.into(), ok, why });
        crate::sdl::wake();
    }

    /// Turns the TV off or restarts it (luna.js powerOff / reboot).
    pub fn power(&self, restart: bool, tx: &Sender<Msg>) {
        let uris: &[&str] = if restart {
            &[
                "luna://com.webos.service.sleep/shutdown/machineReboot",
                "luna://com.webos.service.power/shutdown/machineReboot",
            ]
        } else {
            &["luna://com.webos.service.tvpower/power/powerOff", "luna://com.webos.service.power/shutdown/machineOff"]
        };
        if let Source::Tv { .. } = self {
            if !request(uris, r#"{"reason":"remoteKey"}"#).0 {
                let _ = tx.send(Msg::PowerFailed);
                crate::sdl::wake();
            }
        } else {
            crate::log!("simulator: would {}", if restart { "restart" } else { "power off" });
        }
    }

    /// The remote's HOME opens the dock (`on`), or LG Home again: the root helper's `home`.
    pub fn home_key(&self, on: bool, tx: &Sender<Msg>) {
        let result = match self {
            Source::Tv { root_dir, .. } => {
                let cmd = format!("{} home {}", root_script(root_dir, &exe_dir()), if on { "on" } else { "off" });
                match luna::root_exec(&cmd, Duration::from_secs(30)) {
                    Ok(out) if out.stdout.contains("ok home") => {
                        crate::log!("home key: {}", out.stdout.trim());
                        Ok(())
                    }
                    Ok(out) => Err(format!("{} {}", out.stdout.trim(), out.stderr.trim())),
                    Err(e) => Err(e),
                }
            }
            Source::Sim { .. } => Ok(()),
        };
        let _ = tx.send(Msg::HomeKey(on, result));
        crate::sdl::wake();
    }

    /// Turns the picture off; the TV stays on (luna.js screenOff).
    pub fn screen_off(&self, tx: &Sender<Msg>) {
        let ok = match self {
            Source::Tv { .. } => request(&["luna://com.webos.service.tvpower/power/turnOffScreen"], "{}").0,
            Source::Sim { .. } => true,
        };
        let _ = tx.send(if ok { Msg::ScreenOff } else { Msg::PowerFailed });
        crate::sdl::wake();
    }

    /// The TV's UTC offset from its system service (the zone file may be out of the jail's reach).
    pub fn offset(&self, tx: &Sender<Msg>) {
        if let Source::Tv { .. } = self {
            let reply = luna::call("luna://com.palm.systemservice/time/getSystemTime", "{}", Duration::from_secs(5));
            match reply.and_then(|r| luna::ok(&r)) {
                Ok(v) => {
                    if let Some(off) = v.get("offset").and_then(|o| o.as_i64()) {
                        let _ = tx.send(Msg::Offset(off as i32));
                        crate::sdl::wake();
                    }
                }
                Err(e) => crate::log!("getSystemTime: {e}"),
            }
        }
    }
}

/// The first of `uris` that takes `payload`, else the first one again through luna-send as root.
fn request(uris: &[&str], payload: &str) -> (bool, String) {
    let mut why = String::new();
    for uri in uris {
        match luna::call(uri, payload, Duration::from_secs(8)).and_then(|r| luna::ok(&r)) {
            Ok(_) => {
                crate::log!("{uri}: ok");
                return (true, why);
            }
            Err(e) => {
                crate::log!("{uri}: {e}");
                why = e;
            }
        }
    }
    let cmd = format!("luna-send -n 1 {} {} </dev/null", uris[0], luna::quote(payload));
    match luna::root_exec(&cmd, Duration::from_secs(10)) {
        Ok(out) if out.stdout.contains("\"returnValue\":true") => {
            crate::log!("{}: ok as root", uris[0]);
            (true, why)
        }
        Ok(out) => (false, format!("{} {}", out.stdout.trim(), out.stderr.trim())),
        Err(e) => (false, e),
    }
}

/// The root helper, as a shell command root can run: the app's folder as root sees it
/// (`root_dir`, /media/developer/... for a Developer Mode install) or as the jail shows it.
fn root_script(root_dir: &str, jail_dir: &str) -> String {
    let dirs = [root_dir, jail_dir].map(luna::quote).join(" ");
    format!(
        r#"collect() {{ for d in {dirs}; do [ -f "$d/scripts/collect.sh" ] && {{ /bin/sh "$d/scripts/collect.sh" "$@"; return; }}; done; echo "error no collect.sh"; }}; collect"#
    )
}

/// An icon as the tile draws it: whole inside the 80px box (object-fit: contain), that box's
/// corners cut at 18px, all at the largest scale the swell reaches.
pub fn bake_icon(img: &Rgba) -> Rgba {
    let mut out = paint::contain(img, ICON_SIZE);
    let s = ICON_SIZE as f32;
    let r = crate::layout::ICON_RADIUS * s / crate::layout::ICON;
    out.mask(|x, y| paint::rr_cover(x, y, 0.0, 0.0, s, s, r));
    out
}

/// A few made-up apps for the simulator without fixtures (letter tiles).
pub fn sample() -> Vec<App> {
    let names = ["Browser", "Gallery", "Media Player", "Music", "News", "Podcasts", "Store", "Weather"];
    names
        .iter()
        .map(|n| App {
            id: format!("sample.{}", n.to_lowercase().replace(' ', "")),
            title: n.to_string(),
            ..Default::default()
        })
        .collect()
}

/// The folder the running binary is in (the app's folder as the jail shows it).
pub fn exe_dir() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| ".".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_script_finds_the_helper_and_passes_arguments() {
        let base = std::env::temp_dir().join(format!("dock-test-{}", std::process::id()));
        let app = base.join("app");
        std::fs::create_dir_all(app.join("scripts")).unwrap();
        std::fs::write(app.join("scripts/collect.sh"), "echo \"ok $1 $2 $#\"\n").unwrap();
        let cmd = format!("{} icons 'a b' x", root_script("/nowhere", &app.to_string_lossy()));
        let out = std::process::Command::new("/bin/sh").args(["-c", &cmd]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "ok icons a b 3");
        let none = format!("{} list", root_script("/nowhere", "/also/nowhere"));
        let out = std::process::Command::new("/bin/sh").args(["-c", &none]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "error no collect.sh");
        std::fs::remove_dir_all(base).unwrap();
    }
}
