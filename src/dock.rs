//! What the dock holds and where its focus is, apart from drawing: the list, the focus kept as an
//! id, the arrows between the grid, the foot and the submenu (webocu-dock source/js/dock.js current,
//! move, buttonUnder, columnOver, subKey), and what OK does.

use crate::apps::App;
use crate::prefs::Prefs;
use crate::strings::t;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListState {
    Loading,
    Ready,
    Empty,
    Failed,
}

/// A command of the quick buttons and the submenu (settings.js QUICK): its glyph
/// (assets/icon-<icon>.png), its name, and the app it starts with its launch parameters.
pub struct Cmd {
    pub id: &'static str,
    pub icon: &'static str,
    pub name: &'static str,
    pub app: &'static str,
    pub params: &'static str,
}

const fn c(id: &'static str, icon: &'static str, name: &'static str, app: &'static str, params: &'static str) -> Cmd {
    Cmd { id, icon, name, app, params }
}

pub const COMMANDS: &[Cmd] = &[
    c("off", "", "dock.quick.empty", "", ""),
    c("home", "home", "dock.home", "com.webos.app.home", ""),
    c("syssettings", "syssettings", "dock.sysSettings", "com.palm.app.settings", ""),
    c("store", "store", "dock.store", "com.webos.app.discovery", ""),
    c("browser", "browser", "dock.browser", "com.webos.app.browser", ""),
    c("media", "media", "dock.media", "com.webos.app.mediadiscovery", ""),
    c("homehub", "homehub", "dock.homeHub", "com.webos.app.homeconnect", ""),
    c("poweroff", "power", "dock.powerOff", "", ""),
    c("restart", "restart", "dock.restart", "", ""),
    c("screenoff", "screenoff", "dock.screenOff", "", ""),
    c("eco", "eco", "dock.eco", "com.webos.app.tvhotkey", r#"{"activateType":"energy-saving-mode"}"#),
    c("sleep", "timer", "dock.sleep", "com.webos.app.tvhotkey", r#"{"activateType":"sleep"}"#),
    c("submenu", "submenu", "dock.submenu", "", ""),
    c("settings", "app", "dock.settings", "", ""),
];

pub fn cmd(id: &str) -> &'static Cmd {
    COMMANDS.iter().find(|c| c.id == id).unwrap_or(&COMMANDS[0])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    App(usize),
    /// A button of the foot, by its place among those shown.
    Foot(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Launch { id: String, title: String, params: String },
    Settings,
    Power { restart: bool },
    ScreenOff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
}

pub struct Dock {
    pub apps: Vec<App>,
    pub state: ListState,
    /// An app id, or "#q1".."#q4" for the buttons of the foot.
    pub focus_id: String,
    pub cols: usize,
    pub max_rows: usize,
    /// The commands of quick buttons 1-3 and of button 4 ("settings" or "submenu").
    pub quick: [&'static str; 4],
    /// The submenu, top first; Settings is always in it.
    pub sub_items: Vec<&'static str>,
    /// The focused item while the submenu is open.
    pub sub: Option<usize>,
    foot_from: usize,
}

impl Dock {
    pub fn new() -> Dock {
        let mut d = Dock {
            apps: Vec::new(),
            state: ListState::Loading,
            focus_id: String::new(),
            cols: 1,
            max_rows: 6,
            quick: ["off", "off", "home", "settings"],
            sub_items: vec!["settings"],
            sub: None,
            foot_from: 0,
        };
        d.configure(&Prefs::load(None));
        d
    }

    /// Takes the columns, the rows, the quick buttons and the submenu from the settings.
    pub fn configure(&mut self, p: &Prefs) {
        self.cols = p.choice("dockColumns").parse().unwrap_or(1);
        self.max_rows = p.choice("dockRows").parse().unwrap_or(6);
        self.quick = [p.choice("dockQuick1"), p.choice("dockQuick2"), p.choice("dockQuick3"), p.choice("dockQuick4")];
        let mut items: Vec<&'static str> =
            (1..=8).map(|i| p.choice(&format!("dockSub{i}"))).filter(|c| *c != "off").collect();
        // Without Settings the submenu on button 4 would lock the user out (settings.js submenuItems).
        if !items.contains(&"settings") {
            let at = items.len().min(7);
            items.truncate(at);
            items.push("settings");
        }
        self.sub_items = items;
        if self.sub.is_some_and(|_| !self.foot().iter().any(|&s| self.quick[s] == "submenu")) {
            self.sub = None;
        }
        self.resolve();
    }

    /// A new list from the TV. The focus stays on the same app when it is still there.
    pub fn set_apps(&mut self, apps: Vec<App>) {
        self.state = if apps.is_empty() { ListState::Empty } else { ListState::Ready };
        self.apps = apps;
        self.resolve();
    }

    pub fn fail(&mut self) {
        if self.state != ListState::Ready {
            self.state = ListState::Failed;
        }
    }

    pub fn ready(&self) -> bool {
        self.state == ListState::Ready
    }

    /// The slots (0..3) of the buttons the foot shows: 1 and 2 only from two columns up, 4 always.
    pub fn foot(&self) -> Vec<usize> {
        (0..4).filter(|&s| s == 3 || (self.quick[s] != "off" && (s == 2 || self.cols > 1))).collect()
    }

    pub fn foot_cmd(&self, pos: usize) -> &'static Cmd {
        cmd(self.quick[self.foot()[pos]])
    }

    /// Where the focus stands. A button that is gone, or a list that is not there, leaves it on the
    /// last button (Settings), without forgetting the app it was on.
    pub fn current(&self) -> Spot {
        let foot = self.foot();
        if let Some(slot) = self.focus_id.strip_prefix("#q").and_then(|n| n.parse::<usize>().ok()) {
            return Spot::Foot(foot.iter().position(|&s| s + 1 == slot).unwrap_or(foot.len() - 1));
        }
        if !self.ready() {
            return Spot::Foot(foot.len() - 1);
        }
        Spot::App(self.apps.iter().position(|a| a.id == self.focus_id).unwrap_or(0))
    }

    fn resolve(&mut self) {
        if let Spot::App(i) = self.current() {
            self.focus_id = self.apps[i].id.clone();
        }
    }

    /// Puts the focus on a tile or a button (the pointer over it, focus on open).
    pub fn focus_spot(&mut self, spot: Spot) -> bool {
        let before = self.focus_id.clone();
        match spot {
            Spot::App(i) if self.ready() && i < self.apps.len() => self.focus_id = self.apps[i].id.clone(),
            Spot::Foot(p) => {
                if let Some(slot) = self.foot().get(p) {
                    self.focus_id = format!("#q{}", slot + 1);
                }
            }
            _ => {}
        }
        self.focus_id != before
    }

    /// General -> Focus on open: "first" / "end" of the list, or where it was ("last").
    pub fn focus_on_open(&mut self, mode: &str) {
        if self.ready() && mode != "last" {
            self.focus_spot(Spot::App(if mode == "end" { self.apps.len() - 1 } else { 0 }));
        }
    }

    /// Which of the `n` foot buttons column `c` stands over.
    fn button_under(c: usize, n: usize, cols: usize) -> usize {
        c * n / cols
    }

    /// The column ▲ goes back to from foot button `pos`.
    fn column_over(&self, pos: usize, n: usize) -> usize {
        let cols = self.cols;
        if Self::button_under(self.foot_from, n, cols) == pos {
            return self.foot_from;
        }
        if pos == n - 1 {
            return cols - 1;
        }
        if let Some(c) = (0..cols).find(|&c| Self::button_under(c, n, cols) == pos) {
            return c;
        }
        (cols - 1).min(pos * cols / n)
    }

    /// An arrow in the grid or the foot. Returns whether the focus moved.
    pub fn arrow(&mut self, key: Key) -> bool {
        let before = self.focus_id.clone();
        let cols = self.cols;
        let count = if self.ready() { self.apps.len() } else { 0 };
        let n = self.foot().len();
        match self.current() {
            Spot::Foot(pos) => match key {
                Key::Left if pos > 0 => _ = self.focus_spot(Spot::Foot(pos - 1)),
                Key::Right if pos + 1 < n => _ = self.focus_spot(Spot::Foot(pos + 1)),
                Key::Up if count > 0 => {
                    let last_row_start = (count - 1) / cols * cols;
                    let i = (last_row_start + self.column_over(pos, n)).min(count - 1);
                    self.focus_spot(Spot::App(i));
                }
                _ => {}
            },
            Spot::App(index) => {
                let (row, last_row) = (index / cols, (count - 1) / cols);
                match key {
                    Key::Up if row > 0 => _ = self.focus_spot(Spot::App(index - cols)),
                    Key::Down if row < last_row => _ = self.focus_spot(Spot::App((index + cols).min(count - 1))),
                    Key::Down => {
                        self.foot_from = index % cols;
                        self.focus_spot(Spot::Foot(Self::button_under(self.foot_from, n, cols)));
                    }
                    Key::Left if index % cols > 0 => _ = self.focus_spot(Spot::App(index - 1)),
                    Key::Right if index % cols < cols - 1 && index + 1 < count => {
                        _ = self.focus_spot(Spot::App(index + 1))
                    }
                    _ => {}
                }
            }
        }
        self.focus_id != before
    }

    /// An arrow while the submenu is open: ▲ ▼ walk it, the arrow toward the dock closes it.
    /// Returns whether anything changed.
    pub fn sub_arrow(&mut self, key: Key, toward_dock: Key) -> bool {
        let Some(i) = self.sub else { return false };
        match key {
            Key::Up if i > 0 => self.sub = Some(i - 1),
            Key::Down if i + 1 < self.sub_items.len() => self.sub = Some(i + 1),
            k if k == toward_dock => self.sub = None,
            _ => return false,
        }
        true
    }

    /// What a command does; the submenu button opens or closes the column.
    fn run(&mut self, id: &str) -> Option<Action> {
        let c = cmd(id);
        match c.id {
            "submenu" => {
                self.sub = if self.sub.is_some() { None } else { Some(0) };
                None
            }
            "settings" => Some(Action::Settings),
            "poweroff" | "restart" => Some(Action::Power { restart: c.id == "restart" }),
            "screenoff" => Some(Action::ScreenOff),
            _ if !c.app.is_empty() => {
                Some(Action::Launch { id: c.app.into(), title: t(c.name), params: c.params.into() })
            }
            _ => None,
        }
    }

    /// OK on the focused tile, button or submenu item.
    pub fn activate(&mut self) -> Option<Action> {
        if let Some(i) = self.sub.take() {
            return self.run(self.sub_items[i]);
        }
        match self.current() {
            Spot::App(i) => self.apps.get(i).map(|a| Action::Launch {
                id: a.id.clone(),
                title: a.title.clone(),
                params: String::new(),
            }),
            Spot::Foot(p) => self.run(self.quick[self.foot()[p]]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn apps(n: usize) -> Vec<App> {
        (0..n).map(|i| App { id: format!("app{i}"), title: format!("App {i}"), ..Default::default() }).collect()
    }

    fn dock(cols: usize, prefs: &[(&str, serde_json::Value)]) -> Dock {
        let mut p = Prefs::load(None);
        p.set("dockColumns", json!(cols.to_string()));
        for (k, v) in prefs {
            p.set(k, v.clone());
        }
        let mut d = Dock::new();
        d.configure(&p);
        d
    }

    #[test]
    fn one_column_walk() {
        let mut d = dock(1, &[]);
        assert_eq!(d.current(), Spot::Foot(1), "no list yet: Settings");
        d.set_apps(apps(3));
        assert_eq!(d.current(), Spot::App(0));
        assert!(!d.arrow(Key::Up));
        assert!(d.arrow(Key::Down) && d.arrow(Key::Down));
        assert_eq!(d.current(), Spot::App(2));
        assert!(d.arrow(Key::Down), "below the last row: the foot");
        assert_eq!(d.current(), Spot::Foot(0));
        assert_eq!(d.foot_cmd(0).id, "home");
        assert!(d.arrow(Key::Right));
        assert_eq!(d.current(), Spot::Foot(1));
        assert!(!d.arrow(Key::Right));
        assert!(d.arrow(Key::Up), "back up to the column it came from");
        assert_eq!(d.current(), Spot::App(2));
    }

    #[test]
    fn two_columns_foot_mapping() {
        let mut d = dock(2, &[]);
        d.set_apps(apps(5));
        d.focus_id = "app3".into();
        assert!(d.arrow(Key::Down));
        assert_eq!(d.current(), Spot::App(4), "a short last row is reached from the neighbour");
        assert!(d.arrow(Key::Down));
        assert_eq!(d.current(), Spot::Foot(0), "column 0 stands over the first button");
        assert!(d.arrow(Key::Up));
        assert_eq!(d.current(), Spot::App(4));
    }

    #[test]
    fn quick_buttons_need_room() {
        let q = [("dockQuick1", json!("store")), ("dockQuick2", json!("browser")), ("dockQuick3", json!("off"))];
        assert_eq!(dock(1, &q).foot(), [3], "buttons 1 and 2 need two columns; 3 is off");
        let d = dock(2, &q);
        assert_eq!(d.foot(), [0, 1, 3]);
        assert_eq!(d.foot_cmd(1).id, "browser");
        let mut d = dock(2, &q);
        d.set_apps(apps(2));
        d.focus_id = "#q3".into();
        assert_eq!(d.current(), Spot::Foot(2), "a hidden button hands its focus to the last one");
    }

    #[test]
    fn submenu() {
        let mut d = dock(1, &[("dockQuick4", json!("submenu")), ("dockSub1", json!("off"))]);
        assert_eq!(d.sub_items, ["syssettings", "screenoff", "settings"], "Settings is kept");
        d.set_apps(apps(1));
        d.focus_spot(Spot::Foot(1));
        assert_eq!(d.activate(), None);
        assert_eq!(d.sub, Some(0), "the submenu button opens the column");
        assert!(d.sub_arrow(Key::Down, Key::Left));
        assert!(!d.sub_arrow(Key::Right, Key::Left), "the arrow away from the dock does nothing");
        assert_eq!(d.activate(), Some(Action::ScreenOff));
        assert_eq!(d.sub, None, "running an item closes the column");
        d.sub = Some(0);
        assert!(d.sub_arrow(Key::Left, Key::Left));
        assert_eq!(d.sub, None);
    }

    #[test]
    fn focus_survives_a_new_list_and_open_modes() {
        let mut d = dock(1, &[]);
        d.set_apps(apps(4));
        d.focus_id = "app2".into();
        let mut fewer = apps(4);
        fewer.remove(0);
        d.set_apps(fewer);
        assert_eq!(d.current(), Spot::App(1));
        d.focus_on_open("end");
        assert_eq!(d.focus_id, "app3");
        d.focus_on_open("first");
        assert_eq!(d.focus_id, "app1");
        d.focus_on_open("last");
        assert_eq!(d.focus_id, "app1");
    }

    #[test]
    fn ok_actions() {
        let mut d = dock(1, &[]);
        d.set_apps(apps(2));
        assert!(matches!(d.activate(), Some(Action::Launch { ref id, .. }) if id == "app0"));
        d.focus_spot(Spot::Foot(0));
        assert!(matches!(d.activate(), Some(Action::Launch { ref id, .. }) if id == "com.webos.app.home"));
        d.focus_spot(Spot::Foot(1));
        assert_eq!(d.activate(), Some(Action::Settings));
        let mut d = dock(2, &[("dockQuick1", json!("eco"))]);
        d.set_apps(apps(1));
        d.focus_spot(Spot::Foot(0));
        assert!(matches!(d.activate(), Some(Action::Launch { ref params, .. }) if params.contains("energy")));
    }

    #[test]
    fn empty_and_failed() {
        let mut d = dock(1, &[]);
        d.set_apps(Vec::new());
        assert_eq!(d.state, ListState::Empty);
        assert!(!d.arrow(Key::Up));
        let mut d = dock(1, &[]);
        d.fail();
        assert_eq!(d.state, ListState::Failed);
        d.set_apps(apps(1));
        d.fail();
        assert_eq!(d.state, ListState::Ready, "a list already shown stays");
    }
}
