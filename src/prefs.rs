//! The settings: one table of every option (the web dock's storage key, its kind, default and
//! labels) and the values the user chose, kept as JSON in the app's data folder on the TV
//! (/media/developer is writable from the Developer Mode jail and outlives a reinstall).

use crate::paint::Colour;
use serde_json::{Map, Value};

pub enum Kind {
    Toggle(bool),
    /// The values, the default, and how a value is labelled: the key `<prefix>.<value>`, or "" for
    /// the value itself, or a special the menu fills in: "#sec", "#time", "#date", "#cmd", "#upper".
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

const SIZES: &[&str] = &["xs", "s", "m", "l", "xl"];
pub const TIME_FORMATS: &[&str] = &["off", "24h", "24hn", "12h"];
pub const DATE_FORMATS: &[&str] =
    &["off", "wday", "dmy", "mdy", "ymd", "dmon", "dmonwd", "dm", "wdaydm", "wdaynum", "dlong"];
/// The quick buttons' commands (dock.rs QUICK), and the submenu's: no submenu in it, Settings at the end.
pub const QUICK: &[&str] = &[
    "off",
    "home",
    "syssettings",
    "store",
    "browser",
    "media",
    "homehub",
    "poweroff",
    "restart",
    "screenoff",
    "eco",
    "sleep",
    "submenu",
];
pub const SUB: &[&str] = &[
    "off",
    "home",
    "syssettings",
    "store",
    "browser",
    "media",
    "homehub",
    "poweroff",
    "restart",
    "screenoff",
    "eco",
    "sleep",
    "settings",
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
    opt!("appLanguage", "app.language", "app.language.hint", Choice(LANGUAGES, "auto", "lang")),
    opt!("appTimeFormat", "app.timeFormat", "app.timeFormat.hint", Choice(TIME_FORMATS, "24h", "#time")),
    opt!("appClockSize", "app.clockSize", "", Choice(SIZES, "m", "#upper")),
    opt!("appDateFormat", "app.dateFormat", "app.dateFormat.hint", Choice(DATE_FORMATS, "dmonwd", "#date")),
    opt!("appDateSize", "app.dateSize", "", Choice(SIZES, "m", "#upper")),
    opt!("appClockColour", "app.clockColour", "app.clockColour.hint", Toggle(true)),
    opt!("appDateColour", "app.dateColour", "app.dateColour.hint", Toggle(true)),
    opt!("appClockBold", "app.clockBold", "app.clockBold.hint", Toggle(true)),
    opt!("appAutoHide", "app.autoHide", "app.autoHide.hint", Choice(&["5", "10", "20", "30", "60"], "30", "#sec")),
    opt!(
        "appOpenFocus",
        "app.openFocus",
        "app.openFocus.hint",
        Choice(&["last", "first", "end"], "last", "app.openFocus")
    ),
    opt!("appDarkMode", "app.darkMode", "app.darkMode.hint", Toggle(true)),
    opt!("appContrast", "app.contrast", "app.contrast.hint", Toggle(false)),
    opt!("appAccent", "app.accent", "app.accent.hint", Choice(ACCENT_NAMES, "magenta", "accent")),
    opt!("appBg", "app.bg", "app.bg.hint", Slider(0, 100, 10, 10)),
    opt!("appBgRail", "app.bgRail", "app.bgRail.hint", Slider(0, 100, 10, 10)),
    opt!("appTransparency", "app.transparency", "app.transparency.hint", Slider(0, 70, 5, 0)),
    opt!("dockColumns", "dock.columns", "dock.columns.hint", Choice(&["1", "2", "3", "4", "5", "6", "7"], "1", "")),
    opt!("dockRows", "dock.rows", "dock.rows.hint", Choice(&["3", "4", "5", "6", "7"], "6", "")),
    opt!("dockSide", "dock.side", "dock.side.hint", Choice(&["left", "right"], "left", "align")),
    opt!("dockOffsetX", "dock.offsetX", "dock.offsetX.hint", Slider(0, 960, 10, 0)),
    opt!("dockOffsetY", "dock.offsetY", "dock.offsetY.hint", Slider(-540, 540, 10, 0)),
    opt!(
        "dockEffect",
        "dock.effect",
        "dock.effect.hint",
        Choice(&["edge", "opposite", "top", "bottom", "fade", "pop", "none"], "edge", "dock.effect")
    ),
    opt!(
        "dockMagnify",
        "dock.magnify",
        "dock.magnify.hint",
        Choice(&["off", "small", "medium", "large"], "medium", "dock.magnify")
    ),
    opt!("dockHintsApps", "hints.forApps", "", Toggle(false)),
    opt!("dockHintsQuick", "hints.forQuick", "", Toggle(false)),
    opt!("dockHintsSub", "hints.forSubmenu", "", Toggle(true)),
    opt!("dockLabels", "dock.labels", "dock.labels.hint", Choice(&["0.5", "1", "3", "5"], "0.5", "#sec")),
    opt!(
        "dockLabelPlace",
        "dock.labelPlace",
        "dock.labelPlace.hint",
        Choice(&["tile", "dock"], "dock", "dock.labelPlace")
    ),
    opt!(
        "dockLabelStyle",
        "hints.style",
        "",
        Choice(&["pill", "soft", "solid", "text", "compact"], "pill", "hints.style")
    ),
    opt!("dockLabelEffect", "hints.effect", "", Choice(&["slide", "fade", "pop", "none"], "slide", "hints.effect")),
    opt!("dockLabelText", "hints.colourText", "hints.colourText.hint", Toggle(false)),
    opt!("dockLabelBorder", "hints.colourBorder", "hints.colourBorder.hint", Toggle(false)),
    opt!("dockQuick1", "dock.quick.b1", "dock.quick.hint.wide", Choice(QUICK, "off", "#cmd")),
    opt!("dockQuick2", "dock.quick.b2", "dock.quick.hint.wide", Choice(QUICK, "off", "#cmd")),
    opt!("dockQuick3", "dock.quick.b3", "dock.quick.hint.near", Choice(QUICK, "home", "#cmd")),
    opt!("dockQuick4", "dock.quick.b4", "dock.quick.hint.b4", Choice(&["settings", "submenu"], "settings", "#cmd")),
    opt!("dockSub1", "dock.sub.i1", "dock.sub.hint.may", Choice(SUB, "settings", "#cmd")),
    opt!("dockSub2", "dock.sub.i2", "dock.sub.hint.may", Choice(SUB, "syssettings", "#cmd")),
    opt!("dockSub3", "dock.sub.i3", "dock.sub.hint.may", Choice(SUB, "screenoff", "#cmd")),
    opt!("dockSub4", "dock.sub.i4", "dock.sub.hint.may", Choice(SUB, "off", "#cmd")),
    opt!("dockSub5", "dock.sub.i5", "dock.sub.hint.may", Choice(SUB, "off", "#cmd")),
    opt!("dockSub6", "dock.sub.i6", "dock.sub.hint.may", Choice(SUB, "off", "#cmd")),
    opt!("dockSub7", "dock.sub.i7", "dock.sub.hint.may", Choice(SUB, "off", "#cmd")),
    opt!("dockSub8", "dock.sub.i8", "dock.sub.hint.may", Choice(SUB, "off", "#cmd")),
    opt!("homeHook", "tweaks.home.hook", "tweaks.home.hook.hint", Toggle(false)),
    opt!("appToastTop", "app.toastTop", "app.toastTop.hint", Toggle(true)),
    opt!(
        "appToastAlign",
        "app.toastAlign",
        "app.toastAlign.hint",
        Choice(&["left", "center", "right"], "center", "align")
    ),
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

/// The colours of a theme (the web dock's CSS variables).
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

    /// Everything back to the defaults, the apps' visibility and order too, as the web dock does; not
    /// the HOME button, which is the TV's (a reset leaves the TV alone).
    pub fn reset(&mut self) {
        let home = self.map.remove("homeHook");
        self.map.clear();
        if let Some(v) = home {
            self.map.insert("homeHook".into(), v);
        }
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

    /// The stored value when it is one of the option's, else its default.
    pub fn choice(&self, key: &str) -> &'static str {
        let Choice(values, def, _) = opt(key).kind else { panic!("{key} is no choice") };
        let stored = self.map.get(key).map(|v| match v {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        });
        stored.and_then(|s| values.iter().copied().find(|v| *v == s)).unwrap_or(def)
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

    /// A choice as a number ("6" rows, "0.5" seconds).
    pub fn choice_f32(&self, key: &str) -> f32 {
        self.choice(key).parse().unwrap_or(0.0)
    }

    pub fn palette(&self) -> Palette {
        Palette::new(self.on("appDarkMode"), self.on("appContrast"), accent_rgb(self.choice("appAccent")))
    }

    /// An app is shown until switched off, an input hidden until switched on (`appShow:<id>`).
    pub fn app_shown(&self, app: &crate::apps::App) -> bool {
        self.map.get(&format!("appShow:{}", app.id)).and_then(Value::as_bool).unwrap_or(!app.input)
    }

    pub fn set_app_shown(&mut self, id: &str, on: bool) {
        self.set(&format!("appShow:{id}"), Value::Bool(on));
    }

    /// The user's order (`appOrder`, ids separated by commas); apps it does not name keep their
    /// place after those it does.
    pub fn order<T>(&self, list: &mut [T], id: impl Fn(&T) -> &str) {
        let order: Vec<&str> = self.map.get("appOrder").and_then(Value::as_str).unwrap_or("").split(',').collect();
        let rank = |x: &T| order.iter().position(|o| *o == id(x)).unwrap_or(usize::MAX);
        list.sort_by_key(|x| rank(x));
    }

    /// Each id once (its first place), so an order saved with a repeat heals on the next move.
    pub fn set_order<'a>(&mut self, ids: impl Iterator<Item = &'a str>) {
        let mut seen: Vec<&str> = Vec::new();
        for id in ids {
            if !seen.contains(&id) {
                seen.push(id);
            }
        }
        self.set("appOrder", Value::String(seen.join(",")));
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
        assert_eq!(p.choice("dockSide"), "left");
        assert_eq!(p.num("appBg"), 10);
        assert!(p.on("appClockBold"));
        p.set("dockSide", Value::String("middle".into()));
        assert_eq!(p.choice("dockSide"), "left", "an unknown value is the default");
        p.set("dockRows", serde_json::json!(5));
        assert_eq!(p.choice("dockRows"), "5", "a number stored for a choice still counts");
        p.set("dockOffsetY", serde_json::json!(-1234.0));
        assert_eq!(p.num("dockOffsetY"), -540);
        p.set("appTransparency", serde_json::json!(12));
        assert_eq!(p.num("appTransparency"), 10);
        p.reset();
        assert_eq!(p.num("appTransparency"), 0);
    }

    #[test]
    fn apps_order_and_visibility() {
        let mut p = Prefs::load(None);
        let mut ids = vec!["a", "b", "c", "d"];
        p.set_order(["c", "a"].into_iter());
        p.order(&mut ids, |s| s);
        assert_eq!(ids, ["c", "a", "b", "d"]);
        p.set_order(["a", "a", "c", "a"].into_iter());
        assert_eq!(p.map.get("appOrder").and_then(Value::as_str), Some("a,c"));
        let app = |id: &str, input| crate::apps::App { id: id.into(), input, ..Default::default() };
        assert!(p.app_shown(&app("b", false)));
        assert!(!p.app_shown(&app("hdmi1", true)), "inputs start hidden");
        p.set_app_shown("b", false);
        assert!(!p.app_shown(&app("b", false)));
    }

    #[test]
    fn save_and_load() {
        let path = std::env::temp_dir().join(format!("dock-prefs-{}.json", std::process::id()));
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
