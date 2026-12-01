//! WebOCU Dock: the dock of webocu-dock drawn by a native webOS app (Rust + SDL2) instead of
//! the web runtime. A Developer Mode app; root work (the full app list, other apps' icons) goes
//! through the Homebrew Channel. The process stays up: launching an app sends the dock to the
//! background, and launching the dock again (the app manager's relaunch) brings it back.
//!
//!   webocu-dock [params-json]              on the TV (the app manager passes the params)
//!   webocu-dock --sim <fixtures|sample> [--prefs file.json]   desktop simulator
//!   webocu-dock --sim ... --shot out.png [KEYS]               one frame to a PNG
//!
//! Launch params (and env): windowType popup (default)|overlay|card (DOCK_WINDOW_TYPE), hide minimize|window|none
//! (DOCK_HIDE), probe true (DOCK_PROBE=1).

// Drawing helpers take a position, a size, a colour and an opacity each: more than clippy's seven.
#![allow(clippy::too_many_arguments)]

#[macro_use]
mod log;
mod apps;
mod clock;
#[cfg(target_arch = "arm")]
mod compat;
mod dock;
mod ease;
mod layout;
mod luna;
mod menu;
mod paint;
mod prefs;
mod sdl;
mod source;
mod strings;
mod text;
mod ui;

use apps::App;
use dock::{Action, Dock, Key, ListState, Spot};
use menu::{Act, Ctx, MKey, Menu, Out};
use prefs::Prefs;
use source::{Msg, Source};
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use strings::{t, tf};
use ui::{Cfg, Dialog, Hit, Ui};

const APP_ID: &str = "webocu.dock";
const ROOT_APP_DIR: &str = "/media/developer/apps/usr/palm/applications/webocu.dock";
/// The app's folder outside its package, as the web dock keeps one (writable from the jail).
const PREFS_FILE: &str = "/media/developer/apps/var/lib/webocu/webocu.dock/settings.json";
const LOG_FILE: &str = "/tmp/webocu-dock.log";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// How long the first start waits for the TV's language (as the app, then as root); English after.
const LOCALE_BUDGET: Duration = Duration::from_millis(1500);
const POWER_SECONDS: f32 = 5.0;

#[derive(Debug, Default)]
struct Opts {
    sim: Option<String>,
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
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(a) {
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
    o.window_type = std::env::var("DOCK_WINDOW_TYPE").unwrap_or(o.window_type);
    o.hide = std::env::var("DOCK_HIDE").unwrap_or(o.hide);
    o.probe |= std::env::var("DOCK_PROBE").is_ok_and(|v| v == "1");
    // A popup, as the web dock's appinfo asks for: over the app below, which keeps playing (a card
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

/// What a confirmed dialog does.
#[derive(Clone, Copy)]
enum Then {
    Reset,
    Power { restart: bool },
}

struct Main {
    win: *mut sdl::Window,
    ren: *mut sdl::Renderer,
    dock: Dock,
    ui: Ui,
    source: Source,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    opts: Opts,
    start: Instant,
    prefs: Prefs,
    lang: &'static str,
    /// Every app and input the TV reported, in the user's order (Settings -> Apps lists them all).
    all: Vec<App>,
    have_list: bool,
    /// The Settings window; it keeps its section between openings.
    menu: Menu,
    menu_open: bool,
    dialog: Option<(Dialog, Then)>,
    /// When the power dialog confirms by itself.
    countdown: Option<f32>,
    /// The window is up and the dock (or the window) drawn: not minimised, not hidden.
    visible: bool,
    /// We hid the window ourselves (hide=window); a relaunch shows it again.
    window_hidden: bool,
    /// When Back asked the compositor to minimise the window (hide=minimize).
    minimize_asked: Option<f32>,
    /// The pointer moves no focus until it has really moved since the dock came up.
    pointer_guard: bool,
    guard_at: Option<(i32, i32)>,
    pointer_hit: Hit,
    offset: Option<i32>,
    refreshing: Arc<AtomicBool>,
    refresh_toast: bool,
    last_input: f32,
    save_at: Option<f32>,
    /// The HOME button as the TV has it (the setting's value once its root step succeeded).
    home_key: bool,
    /// The window's background is baked (in the first quiet moment after the dock came up).
    prebaked: bool,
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
        let p = if self.fake_clock { clock::parts_at(1_796_042_096, 0) } else { clock::now(self.offset) };
        (
            clock::time_text(&p, self.prefs.choice("appTimeFormat")),
            clock::date_text(&p, self.prefs.choice("appDateFormat")),
        )
    }

    fn note(&self) -> String {
        match self.dock.state {
            ListState::Loading => t("dock.loading"),
            ListState::Failed => t("dock.failed"),
            ListState::Empty if self.all.is_empty() => t("dock.empty"),
            ListState::Empty => {
                tf("dock.allHidden", &[("path", &format!("{} → {}", t("dock.settings"), t("section.apps")))])
            }
            ListState::Ready => String::new(),
        }
    }

    /// The settings into every part: the language, the look, the dock's layout and buttons, which
    /// apps it shows and in what order. Saved a moment later.
    fn apply_prefs(&mut self) {
        let lang = self.prefs.language(|| luna::tv_locale(LOCALE_BUDGET));
        strings::set_language(lang);
        if lang != self.lang {
            self.lang = lang;
            self.ui.forget_texts();
        }
        self.ui.set_cfg(Cfg::new(&self.prefs));
        self.prebaked = self.menu_open;
        self.dock.configure(&self.prefs);
        self.show_list();
        // Settings -> General -> HOME button: a root step on the TV, on a worker.
        let home = self.prefs.on("homeHook");
        if home != self.home_key {
            self.home_key = home;
            let (source, tx) = (self.source.clone(), self.tx.clone());
            std::thread::spawn(move || source.home_key(home, &tx));
        }
        if self.prefs.dirty && self.save_at.is_none() {
            self.save_at = Some(self.now() + 500.0);
        }
        self.dirty = true;
    }

    /// The dock's list out of all the apps: in the user's order, the ones switched on.
    fn show_list(&mut self) {
        self.prefs.order(&mut self.all, |a| a.id.as_str());
        if self.have_list {
            let shown = self.all.iter().filter(|a| self.prefs.app_shown(a)).cloned().collect();
            self.dock.set_apps(shown);
        }
        self.ui.follow(&self.dock, self.now(), true);
    }

    /// Reads the list again on a worker (one at a time), and the TV's UTC offset.
    fn refresh(&self) {
        if self.refreshing.swap(true, Ordering::SeqCst) {
            return;
        }
        let (source, tx, busy) = (self.source.clone(), self.tx.clone(), self.refreshing.clone());
        std::thread::spawn(move || {
            source.offset(&tx);
            source.refresh(APP_ID, &tx);
            busy.store(false, Ordering::SeqCst);
        });
    }

    fn handle_msg(&mut self, m: Msg) {
        let now = self.now();
        match m {
            Msg::Apps(list, via) => {
                log!("{} apps ({via})", list.len());
                self.all = list;
                self.have_list = true;
                self.show_list();
                if std::mem::take(&mut self.refresh_toast) {
                    self.ui.toast(&t("apps.refreshed"), false, now);
                }
            }
            Msg::Failed(why) => {
                log!("no list: {why}");
                self.dock.fail();
            }
            Msg::Icon(id, img) => self.ui.set_icon(&id, &img),
            Msg::Offset(min) => {
                log!("UTC offset {min} min (localtime_r says {})", clock::libc_offset());
                self.offset = Some(min);
            }
            Msg::Launched { id, title, ok, why } => {
                if ok {
                    self.ui.hide_toast(now);
                    log!("{id} started");
                    self.menu_open = false;
                    // A card gives way to the app by itself (the compositor minimises it); a popup or
                    // an overlay would keep the remote, so it goes. The simulator plays the card.
                    if matches!(self.source, Source::Sim { .. }) {
                        self.background("simulator: the app took over");
                    } else if self.opts.window_type != "card" {
                        self.hide();
                    }
                } else {
                    log!("{id} did not start: {why}");
                    self.ui.toast(&tf("toast.launchFailed", &[("name", &title)]), false, now);
                }
            }
            Msg::PowerFailed => self.ui.toast(&t("toast.powerFailed"), false, now),
            Msg::HomeKey(on, Ok(())) => {
                self.ui.toast(&t(if on { "tweaks.home.on" } else { "tweaks.home.off" }), false, now)
            }
            Msg::HomeKey(on, Err(why)) => {
                log!("home key {on}: {why}");
                self.prefs.set("homeHook", serde_json::Value::Bool(!on));
                self.home_key = !on;
                self.apply_prefs();
                self.ui.toast(&t("toast.failed"), false, now);
            }
            Msg::Baked(key, img) => return self.ui.put_background(key, &img),
            Msg::ScreenOff => {
                self.ui.hide_toast(now);
                self.menu_open = false;
                self.hide();
            }
        }
        self.ui.follow(&self.dock, now, true);
        self.dirty = true;
    }

    fn drain(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            self.handle_msg(m);
        }
    }

    /// Back, the menu key, idle, or an app started over a popup: the dock goes, the process stays.
    fn hide(&mut self) {
        log!("hide ({})", self.opts.hide);
        match self.opts.hide.as_str() {
            "window" => {
                unsafe { sdl::SDL_HideWindow(self.win) };
                self.window_hidden = true;
                self.background("hide");
            }
            // The compositor answers with the minimised state; until it does the dock stays drawn,
            // so a compositor that refuses leaves a working dock rather than a frozen one.
            "minimize" if matches!(self.source, Source::Tv { .. }) => {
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
        self.menu_open = false;
        self.dialog = None;
        self.countdown = None;
        self.ui.rest();
        self.dock.sub = None;
        self.ui.follow(&self.dock, self.now(), true);
        if self.prefs.dirty {
            self.prefs.save();
        }
    }

    fn foreground(&mut self, why: &str) {
        if self.visible && (self.ui.open_at.is_some() || self.menu_open) {
            return;
        }
        log!("foreground ({why})");
        self.visible = true;
        self.open_dock();
        self.refresh();
    }

    /// The dock comes out with its entrance, the focus where General -> Focus on open says.
    fn open_dock(&mut self) {
        let now = self.now();
        self.pointer_guard = true;
        self.guard_at = None;
        self.last_input = now;
        self.dock.focus_on_open(self.prefs.choice("appOpenFocus"));
        self.ui.open(now);
        self.ui.follow(&self.dock, now, true);
        self.dirty = true;
    }

    /// The app manager launched us again (make show, a launcher icon, a key bound to the app).
    fn relaunch(&mut self) {
        log!("relaunch");
        unsafe {
            if self.window_hidden {
                sdl::SDL_ShowWindow(self.win);
                self.window_hidden = false;
            }
            sdl::SDL_RaiseWindow(self.win);
        }
        self.foreground("relaunch");
    }

    fn key(&mut self, sym: i32, scancode: i32, repeat: bool) {
        let sim = matches!(self.source, Source::Sim { .. });
        if sim && sym == sdl::K_R {
            self.relaunch();
            return;
        }
        if !self.visible {
            return;
        }
        self.last_input = self.now();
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
        } else if self.menu_open {
            self.menu_key(k);
        } else {
            self.dock_key(k);
        }
        self.dirty = true;
    }

    fn dock_key(&mut self, k: MKey) {
        let now = self.now();
        let arrow = match k {
            MKey::Up => Key::Up,
            MKey::Down => Key::Down,
            MKey::Left => Key::Left,
            MKey::Right => Key::Right,
            MKey::Ok => return self.activate(),
            MKey::Back if self.dock.sub.take().is_some() => {
                self.ui.hide_label(now);
                return self.ui.follow(&self.dock, now, false);
            }
            _ => return self.hide(),
        };
        // The arrows take the swell back from the pointer: no icon grows under their focus.
        let tracked = self.ui.swell.take().is_some();
        let toward = self.ui.sub_toward(&self.dock);
        let moved = if self.dock.sub.is_some() { self.dock.sub_arrow(arrow, toward) } else { self.dock.arrow(arrow) };
        if moved || tracked {
            self.ui.follow(&self.dock, now, true);
        }
        if moved {
            self.ui.announce(&self.dock, now);
        }
    }

    /// OK, or a click: what the focused tile, button or submenu item does.
    fn activate(&mut self) {
        let now = self.now();
        let action = self.dock.activate();
        self.ui.hide_label(now);
        self.ui.follow(&self.dock, now, false);
        match action {
            Some(Action::Launch { id, title, params }) => self.launch(id, title, params),
            Some(Action::Settings) => {
                log!("settings");
                self.menu.reopen(now);
                self.menu_open = true;
                self.ui.rest();
            }
            Some(Action::Power { restart }) => {
                let c = dock::cmd(if restart { "restart" } else { "poweroff" });
                let dialog = Dialog { text: String::new(), confirm: t(c.name), on_confirm: true, opened: now };
                self.ui.dialog_btns = None;
                self.dialog = Some((dialog, Then::Power { restart }));
                self.countdown = Some(now + POWER_SECONDS * 1000.0);
                self.tick_countdown(now);
            }
            Some(Action::ScreenOff) => {
                let (source, tx) = (self.source.clone(), self.tx.clone());
                std::thread::spawn(move || source.screen_off(&tx));
            }
            None => {}
        }
    }

    fn launch(&mut self, id: String, title: String, params: String) {
        log!("launch {id} {params}");
        self.ui.toast(&tf("toast.launching", &[("name", &title)]), true, self.now());
        let (source, tx) = (self.source.clone(), self.tx.clone());
        std::thread::spawn(move || source.launch(&id, &title, &params, &tx));
    }

    fn list_state(&self) -> ListState {
        if self.all.is_empty() {
            self.dock.state
        } else {
            ListState::Ready
        }
    }

    fn menu_key(&mut self, k: MKey) {
        let (now, state) = (self.now(), self.list_state());
        let mut ctx = Ctx { prefs: &mut self.prefs, apps: &self.all, state, version: VERSION };
        let out = self.menu.key(k, &mut ctx, now);
        self.menu_out(out);
    }

    fn menu_pointer(&mut self, x: i32, y: i32, click: bool) {
        let (now, state) = (self.now(), self.list_state());
        let mut ctx = Ctx { prefs: &mut self.prefs, apps: &self.all, state, version: VERSION };
        let out = self.menu.pointer(x as f32, y as f32, click, &mut ctx, now);
        self.menu_out(out);
    }

    /// What the window asked for after a key or the pointer.
    fn menu_out(&mut self, out: Out) {
        let now = self.now();
        self.dirty = true;
        match out {
            Out::None | Out::Moved => {}
            Out::Changed => self.apply_prefs(),
            Out::Close => {
                self.menu_open = false;
                self.open_dock();
            }
            Out::Leave => {
                self.menu_open = false;
                self.hide();
            }
            Out::Run(Act::Home) => self.launch(dock::cmd("home").app.into(), t("dock.home"), String::new()),
            Out::Run(Act::Refresh) => {
                self.refresh_toast = true;
                self.refresh();
            }
            Out::Run(Act::Reset) => {
                let d = Dialog {
                    text: t("app.confirmReset"),
                    confirm: t("dialog.confirm"),
                    on_confirm: false,
                    opened: now,
                };
                self.ui.dialog_btns = None;
                self.dialog = Some((d, Then::Reset));
            }
        }
    }

    /// The dialog has every key while it is up: ◀ Cancel (which stops a countdown), ▶ Confirm, OK
    /// takes the focused one, Back cancels (dialog.js).
    fn dialog_key(&mut self, k: MKey) {
        let Some((d, then)) = &mut self.dialog else { return };
        match k {
            MKey::Left => {
                d.on_confirm = false;
                if self.countdown.take().is_some() {
                    let Then::Power { restart } = *then else { return };
                    d.text = t(if restart { "dialog.restart.ask" } else { "dialog.powerOff.ask" });
                }
            }
            MKey::Right => d.on_confirm = true,
            MKey::Ok => {
                let (yes, then) = (d.on_confirm, *then);
                self.dialog = None;
                self.countdown = None;
                if yes {
                    self.confirm(then);
                }
            }
            MKey::Back => {
                self.dialog = None;
                self.countdown = None;
            }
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
            }
            Then::Power { restart } => {
                let name = t(dock::cmd(if restart { "restart" } else { "poweroff" }).name);
                self.ui.toast(&format!("{name}…"), true, now);
                let (source, tx) = (self.source.clone(), self.tx.clone());
                std::thread::spawn(move || source.power(restart, &tx));
            }
        }
    }

    /// The power dialog counts down from 5 and confirms by itself at 0.
    fn tick_countdown(&mut self, now: f32) {
        let Some(end) = self.countdown else { return };
        let Some((d, Then::Power { restart })) = &mut self.dialog else { return };
        let n = ((end - now) / 1000.0).ceil();
        if n <= 0.0 {
            let restart = *restart;
            self.dialog = None;
            self.countdown = None;
            self.confirm(Then::Power { restart });
            return;
        }
        d.text = tf(if *restart { "dialog.restart" } else { "dialog.powerOff" }, &[("n", &n.to_string())]);
    }

    /// The pointer moved to (`x`, `y`) in the layout. A pointer that was on the screen when the dock
    /// came up moves nothing until it is moved by 4px (dock.js pointerGuard): the TV shows it by itself
    /// over whatever tile it happens to be.
    fn pointer_moved(&mut self, x: i32, y: i32) {
        if !self.visible {
            return;
        }
        self.last_input = self.now();
        if self.dialog.is_some() {
            return self.dialog_pointer(x, y, false);
        }
        if self.menu_open {
            return self.menu_pointer(x, y, false);
        }
        if self.pointer_guard {
            match self.guard_at {
                None => return self.guard_at = Some((x, y)),
                Some((gx, gy)) if (x - gx).abs() + (y - gy).abs() < 4 => return,
                _ => self.pointer_guard = false,
            }
        }
        self.hover(x as f32, y as f32);
    }

    /// The focus follows the pointer over the tiles, and the icons swell around it.
    fn hover(&mut self, x: f32, y: f32) {
        let now = self.now();
        let (hit, swell) = self.ui.hit(&self.dock, x, y, now);
        self.pointer_hit = hit;
        let moved = match hit {
            Hit::Tile(i) => self.dock.focus_spot(Spot::App(i)),
            Hit::Foot(p) if self.dock.sub.is_none() => self.dock.focus_spot(Spot::Foot(p)),
            Hit::Sub(i) => self.dock.sub.replace(i) != Some(i),
            _ => false,
        };
        if swell != self.ui.swell || moved {
            self.ui.swell = swell;
            self.ui.follow(&self.dock, now, false);
            self.dirty = true;
        }
        if moved {
            self.ui.announce(&self.dock, now);
        }
    }

    /// A click: a tile starts its app, the submenu button opens its column, the picture beside the
    /// dock hides it (app.js backdrop).
    fn click(&mut self, x: i32, y: i32) {
        if !self.visible {
            return;
        }
        if self.dialog.is_some() {
            self.last_input = self.now();
            return self.dialog_pointer(x, y, true);
        }
        if self.menu_open {
            return self.menu_pointer(x, y, true);
        }
        self.pointer_guard = false;
        self.last_input = self.now();
        let (hit, _) = self.ui.hit(&self.dock, x as f32, y as f32, self.now());
        log!("click {x},{y}: {hit:?}");
        match hit {
            Hit::Tile(i) => {
                self.dock.sub = None;
                self.dock.focus_spot(Spot::App(i));
                self.activate();
            }
            Hit::Foot(p) => {
                // A press on the button that opened the submenu closes it.
                let was_open = self.dock.sub.take().is_some() && self.dock.current() == Spot::Foot(p);
                self.dock.focus_spot(Spot::Foot(p));
                if !was_open {
                    self.activate();
                }
            }
            Hit::Sub(i) => {
                self.dock.sub = Some(i);
                self.activate();
            }
            Hit::Outside => self.hide(),
            _ => {}
        }
        self.ui.follow(&self.dock, self.now(), false);
        self.dirty = true;
    }

    /// The pointer over the dialog (dialog.js): hovering a button focuses it (Cancel stops a
    /// countdown, as ◀ does), a click presses it, the rest of the screen does nothing.
    fn dialog_pointer(&mut self, x: i32, y: i32, click: bool) {
        let Some(confirm) = self.ui.dialog_hit(x as f32, y as f32) else { return };
        let on_confirm = self.dialog.as_ref().is_some_and(|(d, _)| d.on_confirm);
        if !confirm {
            self.dialog_key(MKey::Left);
        } else if !on_confirm {
            self.dialog_key(MKey::Right);
        }
        if click {
            self.dialog_key(MKey::Ok);
        }
        self.dirty = true;
    }

    /// The wheel over the grid scrolls the rows, the focus stays.
    fn wheel(&mut self, dy: i32) {
        if self.dialog.is_some() {
            return;
        }
        if self.visible && self.menu_open && dy != 0 {
            self.menu.wheel(dy, self.now());
            self.dirty = true;
            return;
        }
        if !self.visible || dy == 0 || !matches!(self.pointer_hit, Hit::Tile(_) | Hit::Grid) {
            return;
        }
        self.last_input = self.now();
        self.ui.scroll_rows(&self.dock, if dy > 0 { -1 } else { 1 }, self.now());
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
                sdl::WINDOWEVENT_LEAVE => {
                    if self.ui.swell.take().is_some() {
                        self.ui.follow(&self.dock, self.now(), false);
                    }
                    self.pointer_hit = Hit::Outside;
                    self.dirty = true;
                }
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
        self.tick_countdown(now);
        let (clock, date) = self.texts();
        self.ui.clear();
        if self.menu_open {
            let state = self.list_state();
            let ctx = Ctx { prefs: &mut self.prefs, apps: &self.all, state, version: VERSION };
            self.menu.draw(&mut self.ui, &ctx, now);
        } else {
            let note = self.note();
            self.ui.draw_dock(&self.dock, now, &clock, &date, &note);
        }
        if let Some((d, _)) = &self.dialog {
            self.ui.draw_dialog(d, now);
        }
        self.ui.draw_toast(now);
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
            log!("first frame ({} apps on it)", if self.dock.ready() { self.dock.apps.len() } else { 0 });
        }
        self.frames += 1;
        self.dirty = false;
    }

    fn animating(&self, now: f32) -> bool {
        let window = self.menu_open && self.menu.animating(now);
        let dialog = self.dialog.as_ref().is_some_and(|(d, _)| now < d.opened + 160.0) || self.countdown.is_some();
        self.visible && (window || dialog || self.ui.animating(&self.dock, now))
    }

    /// General -> Close when inactive: no key nor pointer for that long hides the app, never while
    /// the Settings window or a dialog is up.
    fn idle_left(&self, now: f32) -> Option<f32> {
        if !self.visible || self.menu_open || self.dialog.is_some() || self.ui.open_at.is_none() {
            return None;
        }
        Some(self.last_input + self.prefs.choice_f32("appAutoHide") * 1000.0 - now)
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
            if !self.prebaked && self.visible && self.ui.open_at.is_some_and(|t| now - t > 1500.0) {
                self.prebaked = true;
                if let Some((key, job)) = menu::prebake(&mut self.ui) {
                    let tx = self.tx.clone();
                    std::thread::spawn(move || {
                        let _ = tx.send(Msg::Baked(key, job()));
                        sdl::wake();
                    });
                }
            }
            // Idle: sleep until an event, a worker's result, the clock's next second or the idle hide.
            let mut wait = if self.visible { clock::ms_to_next_second().max(10) } else { 5000 };
            if let Some(left) = self.idle_left(now) {
                wait = wait.min(left.max(10.0) as i32);
            }
            if let Some(t) = self.save_at {
                wait = wait.min((t - now).max(10.0) as i32);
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

    /// --shot: the keys (U D L R, O = OK, B = Back, Y = the menu key, A = the launch's reply,
    /// M<x>,<y> = the pointer, C = a click), then one frame with every transition finished, or
    /// `T<ms>` after the last key, saved as a PNG.
    fn shot(&mut self, out: &str, keys: &[String]) {
        let mut at = 0.0;
        self.ui.open(0.0);
        self.ui.follow(&self.dock, 0.0, true);
        let mut capture = None;
        let mut pointer = (0, 0);
        let set_clock = |m: &mut Main, at: f32| m.start = Instant::now() - Duration::from_millis(at as u64);
        for k in keys {
            // A frame between the keys, as on the TV (the window learns where its rows are from one).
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
                "A" => {
                    if let Ok(m) = self.rx.recv_timeout(Duration::from_secs(3)) {
                        self.handle_msg(m);
                    }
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
                    continue;
                }
                _ => continue,
            };
            self.key(sym, 0, false);
        }
        // One frame starts what the keys asked for (the window scrolls to its focus on a frame), the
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
fn probe(source: &Source, ren: *mut sdl::Renderer, opts: &Opts) {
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
    log!("probe: exe {:?} cwd {:?}", std::env::current_exe(), std::env::current_dir());
    let source = source.clone();
    std::thread::spawn(move || {
        let ls = |p: &str| match std::fs::read_dir(p) {
            Ok(d) => {
                let mut v: Vec<String> =
                    d.filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned())).collect();
                v.sort();
                format!("{} entries: {}", v.len(), v.into_iter().take(40).collect::<Vec<_>>().join(" "))
            }
            Err(e) => format!("unreadable: {e}"),
        };
        log!("probe: app dir {}: {}", source::exe_dir(), ls(&source::exe_dir()));
        if let Some(c) = source.cache_dir() {
            log!("probe: cache {c}: {}", ls(&c));
        }
        log!("probe: settings folder: {}", ls(std::path::Path::new(PREFS_FILE).parent().unwrap().to_str().unwrap()));
        let t = Duration::from_secs(8);
        let short = |r: Result<String, String>| match r {
            Ok(s) => s.chars().take(300).collect::<String>(),
            Err(e) => format!("error: {e}"),
        };
        log!("probe: hbchannel id: {:?}", luna::root_exec("id; date; date +%z", t));
        for uri in [
            "luna://com.webos.service.applicationmanager/listApps",
            "luna://com.webos.service.applicationmanager/listLaunchPoints",
            "luna://com.webos.service.eim/getAllInputStatus",
            "luna://com.webos.service.applicationmanager/getForegroundAppInfo",
            "luna://com.palm.systemservice/time/getSystemTime",
        ] {
            log!("probe: {uri}: {}", short(luna::call(uri, "{}", t)));
        }
        log!("probe: done");
    });
}

fn main() {
    let opts = parse_opts();
    let on_tv = opts.sim.is_none();
    if on_tv {
        log::to_file(LOG_FILE);
    }
    log!("WebOCU Dock {VERSION} pid {} args {:?}", std::process::id(), std::env::args().skip(1).collect::<Vec<_>>());

    let source = match &opts.sim {
        Some(d) if d == "sample" => Source::Sim { dir: None },
        Some(d) => Source::Sim { dir: Some(d.clone()) },
        None => Source::Tv { dir: source::exe_dir(), root_dir: ROOT_APP_DIR.into() },
    };
    if on_tv {
        if std::env::var_os("APPID").is_none() {
            std::env::set_var("APPID", APP_ID);
        }
        if std::env::var_os("XDG_RUNTIME_DIR").is_none() {
            std::env::set_var("XDG_RUNTIME_DIR", "/tmp/xdg");
        }
    }
    let prefs = Prefs::load(if on_tv { Some(PREFS_FILE.into()) } else { opts.prefs.clone() });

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
    // An alpha channel in the window's surface: the transparent pixels show what is under the dock.
    unsafe { sdl::SDL_GL_SetAttribute(sdl::GL_ALPHA_SIZE, 8) };
    let shot = opts.shot.is_some();
    let (w, h, flags) = match (on_tv, shot) {
        (true, _) => (1920, 1080, sdl::WINDOW_FULLSCREEN),
        (_, true) => (1920, 1080, 0),
        _ => (1280, 720, sdl::WINDOW_RESIZABLE),
    };
    let title = CString::new("WebOCU Dock").unwrap();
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
    unsafe {
        sdl::SDL_RenderSetLogicalSize(ren, layout::LAYOUT_W as i32, layout::LAYOUT_H as i32);
        sdl::SDL_SetRenderDrawBlendMode(ren, sdl::BLENDMODE_BLEND);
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
    let mut m = Main {
        win,
        ren,
        dock: Dock::new(),
        ui,
        source: source.clone(),
        tx,
        rx,
        opts,
        start: Instant::now(),
        prefs,
        lang: "",
        all: Vec::new(),
        have_list: false,
        menu: Menu::new(0.0),
        menu_open: false,
        dialog: None,
        countdown: None,
        visible: true,
        window_hidden: false,
        minimize_asked: None,
        pointer_guard: true,
        guard_at: None,
        pointer_hit: Hit::Outside,
        offset: None,
        refreshing: Arc::new(AtomicBool::new(false)),
        refresh_toast: false,
        last_input: 0.0,
        save_at: None,
        prebaked: false,
        home_key: false,
        dirty: true,
        shown_clock: String::new(),
        fake_clock: shot,
        frames: 0,
    };
    m.home_key = m.prefs.on("homeHook");
    m.apply_prefs();
    if m.opts.probe {
        probe(&source, ren, &m.opts);
        let text = format!("probe: windowType {} / hide {}", m.opts.window_type, m.opts.hide);
        m.ui.toast(&text, false, 0.0);
        if let Some(t) = &mut m.ui.toast {
            t.hide_at = None;
        }
    }

    // The cached list at once, so the first frame already has the apps.
    if let Some(list) = source.cached(APP_ID) {
        log!("{} apps from the cache", list.len());
        m.handle_msg(Msg::Apps(list, if on_tv { "apps.via.service" } else { "apps.via.mock" }));
    }
    if let Some((out, keys)) = m.opts.shot.clone() {
        let list = m.all.clone();
        source.send_icons(&list, &m.tx);
        while let Ok(msg) = m.rx.try_recv() {
            m.handle_msg(msg);
        }
        m.shot(&out, &keys);
        return;
    }
    {
        let (src, tx, busy, list) = (source.clone(), m.tx.clone(), m.refreshing.clone(), m.all.clone());
        busy.store(true, Ordering::SeqCst);
        std::thread::spawn(move || {
            src.send_icons(&list, &tx);
            src.offset(&tx);
            src.refresh(APP_ID, &tx);
            busy.store(false, Ordering::SeqCst);
        });
    }
    m.open_dock();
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
