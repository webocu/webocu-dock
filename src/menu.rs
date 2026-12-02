//! The Settings window (webocu-dock js/menu.js and settings.js, app.css .menu): a rail of sections
//! and the rows of the open one, a level deeper for each submenu row. The rows are tables of option
//! keys (prefs::OPTS holds their kinds, labels and hints); the window changes the settings itself and
//! tells the caller what to do next.

use crate::apps::App;
use crate::clock;
use crate::dock::{cmd, ListState};
use crate::ease::{self, Glide};
use crate::prefs::{opt, Kind, Prefs};
use crate::sdl::FRect;
use crate::strings::{t, tf};
use crate::ui::{rect, Ui, W400, W600};
use serde_json::Value;

/// A submenu: the row that opens it (label, hint), the page's title and subtitle, its rows.
pub struct Page {
    label: &'static str,
    hint: &'static str,
    title: &'static str,
    sub: &'static str,
    rows: &'static [Row],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Home,
    Refresh,
    Reset,
}

#[derive(Clone, Copy)]
pub enum Row {
    Group(&'static str),
    Opt(&'static str),
    Page(&'static Page),
    Act(Act),
    /// App `i` of the list in Settings -> Apps: a switch and a place in the order.
    App(usize),
    /// A line of About or of a placeholder: (heading, text) by index into the section's lines.
    Info(usize),
}

use Row::*;

static CLOCK: Page = Page {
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
static THEME: Page = Page {
    label: "look.theme",
    hint: "",
    title: "look.theme",
    sub: "look.theme.sub",
    rows: &[Opt("appDarkMode"), Opt("appContrast"), Opt("appAccent")],
};
static BG: Page = Page {
    label: "look.bg",
    hint: "",
    title: "look.bg",
    sub: "look.bg.sub",
    rows: &[Opt("appBg"), Opt("appBgRail"), Opt("appTransparency")],
};
static DOCK: Page = Page {
    label: "section.dock",
    hint: "",
    title: "section.dock",
    sub: "look.dock.sub",
    rows: &[
        Opt("dockColumns"),
        Opt("dockRows"),
        Opt("dockSide"),
        Opt("dockOffsetX"),
        Opt("dockOffsetY"),
        Opt("dockEffect"),
        Opt("dockMagnify"),
    ],
};
static HINTS: Page = Page {
    label: "hints.title",
    hint: "hints.hint",
    title: "hints.title",
    sub: "hints.sub",
    rows: &[
        Opt("dockHintsApps"),
        Opt("dockHintsQuick"),
        Opt("dockHintsSub"),
        Opt("dockLabels"),
        Opt("dockLabelPlace"),
        Opt("dockLabelStyle"),
        Opt("dockLabelEffect"),
        Opt("dockLabelText"),
        Opt("dockLabelBorder"),
    ],
};
static QUICK: Page = Page {
    label: "dock.quick",
    hint: "dock.quick.hint",
    title: "dock.quick",
    sub: "dock.quick.sub",
    rows: &[
        Opt("dockQuick1"),
        Opt("dockQuick2"),
        Opt("dockQuick3"),
        Opt("dockQuick4"),
        Group("dock.submenu"),
        Opt("dockSub1"),
        Opt("dockSub2"),
        Opt("dockSub3"),
        Opt("dockSub4"),
        Opt("dockSub5"),
        Opt("dockSub6"),
        Opt("dockSub7"),
        Opt("dockSub8"),
    ],
};
static TOASTS: Page = Page {
    label: "toasts.title",
    hint: "",
    title: "toasts.title",
    sub: "look.toasts.sub",
    rows: &[Opt("appToastTop"), Opt("appToastAlign")],
};
static COMMON: &[Row] = &[
    Opt("appLanguage"),
    Page(&CLOCK),
    Opt("appAutoHide"),
    Opt("appOpenFocus"),
    Act(Act::Reset),
    Group("tweaks.home"),
    Opt("homeHook"),
];
static LOOK: &[Row] = &[Page(&THEME), Page(&BG), Page(&DOCK), Page(&HINTS), Page(&QUICK), Page(&TOASTS)];

/// The rail: id, glyph, title, short label, subtitle.
const SECTIONS: [(&str, &str); 4] = [("apps", "apps"), ("common", "common"), ("look", "look"), ("about", "about")];

/// What the window needs to know about the rest of the app.
pub struct Ctx<'a> {
    pub prefs: &'a mut Prefs,
    /// Every app and input in the user's order, shown or not.
    pub apps: &'a [App],
    pub state: ListState,
    pub version: &'static str,
}

/// What the caller does after a key.
#[derive(Debug, PartialEq)]
pub enum Out {
    None,
    /// Draw again.
    Moved,
    /// A setting changed: apply them all.
    Changed,
    /// Back from the rail: the window goes, the dock comes back.
    Close,
    /// The menu key: the window goes and the app hides.
    Leave,
    Run(Act),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MKey {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
    Menu,
}

/// An entry of the list on screen: a row, or an option of the open select.
#[derive(Clone, Copy)]
enum Item {
    Row(Row),
    Choice(&'static str, usize),
}

pub struct Menu {
    pub opened: f32,
    section: usize,
    rail: bool,
    path: Vec<&'static Page>,
    focus: usize,
    expanded: Option<&'static str>,
    held: bool,
    scroll: Glide,
    /// The focused item's place last drawn (top, bottom), to bring it into view.
    reveal: bool,
    content_h: f32,
    bar_at: f32,
    /// Where the pointer can land, as last drawn: a row (its focus index) or a section of the rail.
    targets: Vec<(FRect, Option<usize>, Option<usize>)>,
}

const WIN: FRect = FRect { x: 320.0, y: 160.0, w: 1280.0, h: 760.0 };
const RAIL_W: f32 = 132.0;
const HEAD_H: f32 = 160.0;
const ROWS_TOP: f32 = 321.0;
const ROWS_H: f32 = 524.7;
const PANE_X: f32 = 453.0;
const PANE_W: f32 = 1146.0;
const X0: f32 = 493.0;
const X1: f32 = 1559.0;
const ROW_H: f32 = 96.0;
const LABEL_PX: f32 = 30.0;
const LABEL_LH: f32 = 39.0;

fn about_lines(version: &str) -> Vec<(bool, String)> {
    let mut v =
        vec![(false, format!("{}: WebOCU Dock", t("info.app"))), (false, format!("{}: {version}", t("info.version")))];
    for (head, text) in [
        ("", "WebOCU — WebOS Custom UI. A dock of your apps for webOS TV, over the picture, drawn natively (Rust, SDL2)."),
        ("Author", "etix"),
        ("License", "MIT License — free to use, modify and distribute, with attribution"),
        ("Uses", "SDL-webOS 2.30 (zlib), the png, ab_glyph and serde_json crates (MIT/Apache-2.0), the TV's LG Smart UI fonts"),
        ("Project", "https://github.com/webocu/webocu-dock"),
        ("Application ID", "webocu.dock"),
    ] {
        if !head.is_empty() {
            v.push((true, head.to_uppercase()));
        }
        v.push((false, text.to_string()));
    }
    v
}

/// The window's background, to bake ahead on a worker (it takes a quarter of a second on the TV);
/// None when it is baked already.
pub fn prebake(ui: &mut Ui) -> Option<(crate::ui::BackKey, impl FnOnce() -> crate::paint::Rgba + Send)> {
    let (w, h) = (WIN.w as i32, WIN.h as i32);
    (!ui.has_background(w, h, true)).then(|| ui.background_job(w, h, Some(RAIL_W as i32)))
}

impl Menu {
    pub fn new(now: f32) -> Menu {
        Menu {
            opened: now,
            section: 0,
            rail: true,
            path: Vec::new(),
            focus: 0,
            expanded: None,
            held: false,
            scroll: Glide::new(0.0),
            reveal: false,
            content_h: 0.0,
            bar_at: -1e9,
            targets: Vec::new(),
        }
    }

    /// Opened again: on the rail, the section it showed last.
    pub fn reopen(&mut self, now: f32) {
        let section = self.section;
        *self = Menu::new(now);
        self.section = section;
    }

    fn rows(&self, ctx: &Ctx) -> Vec<Row> {
        if let Some(p) = self.path.last() {
            return p.rows.to_vec();
        }
        match SECTIONS[self.section].0 {
            "apps" => {
                let mut v = vec![Act(Act::Home), Act(Act::Refresh)];
                match ctx.state {
                    ListState::Ready => {
                        v.push(Group("apps.list"));
                        v.extend((0..ctx.apps.len()).map(App));
                    }
                    _ => v.push(Info(0)),
                }
                v
            }
            "common" => COMMON.to_vec(),
            "look" => LOOK.to_vec(),
            _ => (0..about_lines(ctx.version).len()).map(Info).collect(),
        }
    }

    fn items(&self, ctx: &Ctx) -> Vec<Item> {
        let mut out = Vec::new();
        for r in self.rows(ctx) {
            out.push(Item::Row(r));
            if let (Opt(key), Some(open)) = (r, self.expanded) {
                if key == open {
                    if let Kind::Choice(values, _, _) = opt(key).kind {
                        out.extend((0..values.len()).map(|i| Item::Choice(key, i)));
                    }
                }
            }
        }
        out
    }

    fn focusable(i: &Item) -> bool {
        !matches!(i, Item::Row(Group(_)) | Item::Row(Info(_)))
    }

    /// The focused item (an index into items()), if any.
    fn current(&self, items: &[Item]) -> Option<usize> {
        items.iter().enumerate().filter(|(_, i)| Self::focusable(i)).nth(self.focus).map(|(n, _)| n)
    }

    fn focus_on(&mut self, items: &[Item], n: usize) {
        self.focus = items[..n].iter().filter(|i| Self::focusable(i)).count();
    }

    fn enter_section(&mut self, s: usize) {
        self.section = s;
        self.path.clear();
        self.expanded = None;
        self.held = false;
        self.focus = 0;
        self.scroll.set(0.0);
    }

    pub fn key(&mut self, k: MKey, ctx: &mut Ctx, now: f32) -> Out {
        if k == MKey::Menu {
            return Out::Leave;
        }
        if self.rail {
            return match k {
                MKey::Up | MKey::Down => {
                    let n = SECTIONS.len();
                    self.enter_section((self.section + if k == MKey::Up { n - 1 } else { 1 }) % n);
                    Out::Moved
                }
                MKey::Right | MKey::Ok => {
                    self.rail = false;
                    self.focus = 0;
                    self.reveal = true;
                    Out::Moved
                }
                MKey::Back => Out::Close,
                _ => Out::None,
            };
        }
        let items = self.items(ctx);
        let cur = self.current(&items);
        let count = items.iter().filter(|i| Self::focusable(i)).count();
        // A slider or an app row picked up with OK.
        if self.held {
            match (cur.map(|n| items[n]), k) {
                (Some(Item::Row(Opt(key))), MKey::Left | MKey::Right) => {
                    if let Kind::Slider(min, max, step, _) = opt(key).kind {
                        let v = ctx.prefs.num(key) + if k == MKey::Left { -step } else { step };
                        ctx.prefs.set(key, Value::from(v.clamp(min, max)));
                        return Out::Changed;
                    }
                }
                (Some(Item::Row(App(i))), MKey::Left | MKey::Right) => {
                    ctx.prefs.set_app_shown(&ctx.apps[i].id, k == MKey::Right);
                    return Out::Changed;
                }
                (Some(Item::Row(App(i))), MKey::Up | MKey::Down) => {
                    let j = if k == MKey::Up { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < ctx.apps.len()) };
                    if let Some(j) = j {
                        let mut ids: Vec<&str> = ctx.apps.iter().map(|a| a.id.as_str()).collect();
                        ids.swap(i, j);
                        ctx.prefs.set_order(ids.into_iter());
                        self.focus = if k == MKey::Up { self.focus - 1 } else { self.focus + 1 };
                        self.reveal = true;
                        return Out::Changed;
                    }
                    return Out::None;
                }
                (Some(Item::Row(Opt(_))), MKey::Up | MKey::Down) => self.held = false,
                (_, MKey::Ok | MKey::Back) => {
                    self.held = false;
                    return Out::Moved;
                }
                _ => return Out::None,
            }
        }
        match k {
            MKey::Up | MKey::Down => {
                let up = k == MKey::Up;
                if count > 0 && cur.is_some() && ((up && self.focus > 0) || (!up && self.focus + 1 < count)) {
                    self.focus = if up { self.focus - 1 } else { self.focus + 1 };
                    self.reveal = true;
                } else {
                    // Past the ends, or nothing to stand on: the page scrolls by 60% of the view.
                    let max = (self.content_h - ROWS_H).max(0.0);
                    let y = (self.scroll.target() + if up { -0.6 } else { 0.6 } * ROWS_H).clamp(0.0, max);
                    self.scroll.go(y, now, 180.0, ease::ease_out);
                    self.bar_at = now;
                }
                Out::Moved
            }
            MKey::Left | MKey::Back => {
                if k == MKey::Back && self.expanded.take().is_some() {
                    return Out::Moved;
                }
                if let Some(page) = self.path.pop() {
                    // Back to the row that opened this level.
                    self.expanded = None;
                    let items = self.items(ctx);
                    let at = items.iter().position(|i| matches!(i, Item::Row(Page(p)) if std::ptr::eq(*p, page)));
                    self.focus_on(&items, at.unwrap_or(0));
                    self.scroll.set(0.0);
                    self.reveal = true;
                } else {
                    self.rail = true;
                }
                Out::Moved
            }
            MKey::Ok => match cur.map(|n| items[n]) {
                Some(Item::Row(Opt(key))) => match opt(key).kind {
                    Kind::Toggle(_) => {
                        let on = !ctx.prefs.on(key);
                        ctx.prefs.set(key, Value::Bool(on));
                        Out::Changed
                    }
                    Kind::Slider(..) => {
                        self.held = true;
                        Out::Moved
                    }
                    Kind::Choice(..) => {
                        self.expanded = if self.expanded == Some(key) { None } else { Some(key) };
                        self.reveal = true;
                        Out::Moved
                    }
                },
                Some(Item::Choice(key, i)) => {
                    if let Kind::Choice(values, _, _) = opt(key).kind {
                        ctx.prefs.set(key, Value::String(values[i].to_string()));
                    }
                    self.expanded = None;
                    let items = self.items(ctx);
                    let at = items.iter().position(|it| matches!(it, Item::Row(Opt(k)) if *k == key));
                    self.focus_on(&items, at.unwrap_or(0));
                    Out::Changed
                }
                Some(Item::Row(Page(p))) => {
                    self.path.push(p);
                    self.focus = 0;
                    self.expanded = None;
                    self.scroll.set(0.0);
                    Out::Moved
                }
                Some(Item::Row(App(_))) => {
                    self.held = true;
                    Out::Moved
                }
                Some(Item::Row(Act(a))) => Out::Run(a),
                _ => Out::None,
            },
            _ => Out::None,
        }
    }

    /// The pointer over the window: the focus follows it over the rows and the rail; a click is OK
    /// there, and outside the window it closes the window and hides the app (app.js backdrop).
    pub fn pointer(&mut self, x: f32, y: f32, click: bool, ctx: &mut Ctx, now: f32) -> Out {
        let inside = |r: &FRect| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
        if !inside(&WIN) {
            return if click { Out::Leave } else { Out::None };
        }
        let Some(&(_, row, section)) = self.targets.iter().find(|(r, ..)| inside(r)) else { return Out::None };
        let before = (self.rail, self.focus, self.section);
        if let Some(s) = section {
            if s != self.section {
                self.enter_section(s);
            }
            self.rail = true;
            return if (self.rail, self.focus, self.section) != before { Out::Moved } else { Out::None };
        }
        if let Some(f) = row {
            if self.held && f != self.focus {
                self.held = false;
            }
            self.rail = false;
            self.focus = f;
            if click {
                return self.key(MKey::Ok, ctx, now);
            }
        }
        if (self.rail, self.focus, self.section) != before {
            Out::Moved
        } else {
            Out::None
        }
    }

    /// The wheel scrolls the page by a quarter of the view.
    pub fn wheel(&mut self, dy: i32, now: f32) {
        let max = (self.content_h - ROWS_H).max(0.0);
        let y = (self.scroll.target() - dy.signum() as f32 * 0.25 * ROWS_H).clamp(0.0, max);
        self.scroll.go(y, now, 180.0, ease::ease_out);
        self.bar_at = now;
    }

    // ------------------------------------------------------------------- texts ---

    /// How a choice's value reads (the option's label prefix, or a special).
    fn value_label(key: &str, value: &str) -> String {
        let Kind::Choice(_, _, prefix) = opt(key).kind else { return String::new() };
        let sample = clock::parts_at(1_796_042_096 - 12 * 3600 + 14 * 3600 + 5 * 60 - 34 * 60, 0);
        match prefix {
            "" => value.to_string(),
            "#upper" => value.to_uppercase(),
            "#sec" => tf("value.sec", &[("n", value)]),
            "#cmd" => t(cmd(value).name),
            "#time" | "#date" if value == "off" => t("dock.quick.empty"),
            "#time" => clock::time_text(&sample, value),
            "#date" => clock::date_text(&sample, value),
            p => t(&format!("{p}.{value}")),
        }
    }

    /// The text at the right of a row: a choice's value, a submenu's summary.
    fn status(row: Row, ctx: &Ctx) -> String {
        let p = &*ctx.prefs;
        match row {
            Opt(key) if matches!(opt(key).kind, Kind::Choice(..)) => Self::value_label(key, p.choice(key)),
            Page(pg) if std::ptr::eq(pg, &CLOCK) => {
                let now = clock::now(None);
                let parts = [
                    clock::time_text(&now, p.choice("appTimeFormat")),
                    clock::date_text(&now, p.choice("appDateFormat")),
                ];
                parts.iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · ")
            }
            Page(pg) if std::ptr::eq(pg, &THEME) => t(&format!("accent.{}", p.choice("appAccent"))),
            Page(pg) if std::ptr::eq(pg, &DOCK) => format!("{} × {}", p.choice("dockColumns"), p.choice("dockRows")),
            Page(pg) if std::ptr::eq(pg, &HINTS) => {
                if ["dockHintsApps", "dockHintsQuick", "dockHintsSub"].iter().any(|k| p.on(k)) {
                    let style = t(&format!("hints.style.{}", p.choice("dockLabelStyle")));
                    format!("{} · {style}", tf("value.sec", &[("n", p.choice("dockLabels"))]))
                } else {
                    t("value.off")
                }
            }
            Page(pg) if std::ptr::eq(pg, &QUICK) => (1..=3)
                .map(|i| p.choice(&format!("dockQuick{i}")))
                .filter(|c| *c != "off")
                .map(|c| t(cmd(c).name))
                .collect::<Vec<_>>()
                .join(" · "),
            _ => String::new(),
        }
    }

    fn label(row: Row, ctx: &Ctx) -> String {
        match row {
            Group(k) => t(k).to_uppercase(),
            Opt(k) => t(opt(k).label),
            Page(p) => t(p.label),
            Act(Act::Home) => t("apps.home"),
            Act(Act::Refresh) => t("apps.refresh"),
            Act(Act::Reset) => t("app.reset"),
            App(i) => ctx.apps[i].title.clone(),
            Info(_) => String::new(),
        }
    }

    fn hint(&self, items: &[Item]) -> String {
        let back = format!("   ·   {}", t("hint.back"));
        if self.rail {
            return t("hint.openSection") + &back;
        }
        let Some(n) = self.current(items) else { return t("hint.scroll") + &back };
        let own = match items[n] {
            Item::Row(Opt(k)) => opt(k).hint,
            Item::Row(Page(p)) => p.hint,
            Item::Row(Act(Act::Home)) => "apps.home.hint",
            Item::Row(Act(Act::Refresh)) => "apps.refresh.hint",
            Item::Row(Act(Act::Reset)) => "app.reset.hint",
            _ => "",
        };
        match (self.held, items[n]) {
            (true, Item::Row(App(_))) => t("hint.moveApp"),
            (true, _) => t("hint.editValue"),
            _ if !own.is_empty() => t(own),
            (_, Item::Choice(..)) => t("hint.pickOption") + &back,
            _ => t("hint.changeValue") + &back,
        }
    }

    // ------------------------------------------------------------------ drawing ---

    fn height(&self, ui: &Ui, item: Item, ctx: &Ctx, label_w: f32) -> f32 {
        match item {
            Item::Row(Group(_)) => 26.0 + 22.0 * 1.3 + 8.0,
            Item::Row(Info(i)) => {
                let (head, text) = self.info(i, ctx);
                let px = if head { 22.0 } else { 25.0 };
                24.0 + ui.wrap(&text, px, W400, X1 - X0).len() as f32 * px * 1.3 + if head { 14.0 } else { 0.0 }
            }
            Item::Choice(..) => 68.0 + 8.0,
            Item::Row(r) => {
                let lines = ui.wrap(&Self::label(r, ctx), LABEL_PX, W400, label_w).len().max(1) as f32;
                if matches!(r, Opt(k) if matches!(opt(k).kind, Kind::Slider(..))) {
                    22.0 + lines * LABEL_LH + 16.0 + 8.0 + 22.0
                } else {
                    ROW_H.max(lines * LABEL_LH)
                }
            }
        }
    }

    fn info(&self, i: usize, ctx: &Ctx) -> (bool, String) {
        match SECTIONS[self.section].0 {
            "apps" => (
                false,
                t(match ctx.state {
                    ListState::Loading => "dock.loading",
                    ListState::Failed => "dock.failed",
                    _ => "dock.empty",
                }),
            ),
            _ => about_lines(ctx.version).get(i).cloned().unwrap_or_default(),
        }
    }

    pub fn animating(&self, now: f32) -> bool {
        now < self.opened + 200.0 || self.scroll.moving(now) || (now - self.bar_at) < 3400.0
    }

    pub fn draw(&mut self, ui: &mut Ui, ctx: &Ctx, now: f32) {
        let pal = ui.cfg.pal;
        let k = ((now - self.opened) / 160.0).clamp(0.0, 1.0);
        let s = 0.96 + 0.04 * ease::out_quart((now - self.opened) / 200.0);
        ui.set_tf([0.0, 0.0, s, WIN.x + WIN.w / 2.0, WIN.y + WIN.h / 2.0]);
        ui.background(WIN, Some(RAIL_W as i32), k);
        // The rail's right edge and the line under both headings.
        ui.fill(rect(WIN.x + RAIL_W, WIN.y + 1.0, 1.0, WIN.h - 2.0), pal.line, k);
        ui.fill(rect(WIN.x + 1.0, WIN.y + HEAD_H, WIN.w - 2.0, 1.0), pal.line, k);
        ui.glyph(
            "app",
            rect(WIN.x + 1.0 + (RAIL_W - 1.0 - 48.0) / 2.0, WIN.y + (HEAD_H - 48.0) / 2.0, 48.0, 48.0),
            pal.accent,
            k,
        );
        self.draw_rail(ui, k);

        // The heading of the pane.
        let title = match self.path.last() {
            Some(p) => (t(p.title), t(p.sub)),
            None => {
                let id = SECTIONS[self.section].0;
                (t(&format!("section.{id}")), t(&format!("section.{id}.sub")))
            }
        };
        let w = X1 - X0;
        let line = ui.ellipsize(&title.0, 42.0, W600, w);
        let b = ui.baseline(42.0, W600, 42.0 * 1.3);
        ui.put(&line, 42.0, W600, X0, WIN.y + 1.0 + 44.0 + b, pal.text, k);
        let line = ui.ellipsize(&title.1, 24.0, W400, w);
        let b = ui.baseline(24.0, W400, 24.0 * 1.3);
        ui.put(&line, 24.0, W400, X0, WIN.y + 1.0 + 44.0 + 42.0 * 1.3 + 8.0 + b, pal.mute, k);

        // The rows, scrolled inside their view.
        let items = self.items(ctx);
        let cur = self.current(&items);
        let mut y = 12.0;
        let mut places = Vec::with_capacity(items.len());
        for (n, item) in items.iter().enumerate() {
            let value_w = self.value_width(ui, *item, ctx);
            let h = self.height(ui, *item, ctx, X1 - X0 - value_w);
            places.push((y, h, value_w));
            y += h;
            if matches!(item, Item::Choice(..)) && !matches!(items.get(n + 1), Some(Item::Choice(..))) {
                y += 10.0; // the list's bottom padding is 18: the last option's gap is 8 of it
            }
            if matches!(item, Item::Row(Opt(_))) && matches!(items.get(n + 1), Some(Item::Choice(..))) {
                y += 8.0;
            }
        }
        self.content_h = y + 12.0;
        let max = (self.content_h - ROWS_H).max(0.0);
        if std::mem::take(&mut self.reveal) {
            if let Some(n) = cur {
                // The focused row (with its open list when it fits) into view, 12px clear of the edges.
                let (top, _, _) = places[n];
                let mut bottom = top + places[n].1;
                let mut last = n;
                while matches!(items.get(last + 1), Some(Item::Choice(..))) && self.expanded.is_some() {
                    last += 1;
                }
                if last > n && places[last].0 + places[last].1 - top + 30.0 <= ROWS_H {
                    bottom = places[last].0 + places[last].1 + 18.0;
                }
                let mut s = self.scroll.target();
                if top - 12.0 < s {
                    s = top - 12.0;
                } else if bottom + 12.0 > s + ROWS_H {
                    s = bottom + 12.0 - ROWS_H;
                }
                let s = s.clamp(0.0, max);
                if (s - self.scroll.target()).abs() > 0.5 {
                    self.scroll.go(s, now, 180.0, ease::ease_out);
                    self.bar_at = now;
                }
            }
        }
        let scroll = self.scroll.at(now, ease::ease_out).min(max);
        ui.clip(Some(rect(PANE_X, ROWS_TOP, PANE_W, ROWS_H)));
        self.targets.retain(|t| t.2.is_some());
        let mut focus = 0;
        for (n, item) in items.iter().enumerate() {
            let (top, h, value_w) = places[n];
            let ry = ROWS_TOP + top - scroll;
            if Self::focusable(item) {
                let y0 = ry.max(ROWS_TOP);
                let y1 = (ry + h).min(ROWS_TOP + ROWS_H);
                if y1 > y0 {
                    self.targets.push((rect(PANE_X, y0, PANE_W, y1 - y0), Some(focus), None));
                }
                focus += 1;
            }
            if ry + h < ROWS_TOP || ry > ROWS_TOP + ROWS_H {
                continue;
            }
            self.draw_item(ui, ctx, *item, rect(PANE_X, ry, PANE_W, h), value_w, cur == Some(n) && !self.rail, k);
        }
        ui.clip(None);
        // The scroll bar: there only while it moves, then gone after 3 s.
        let bar = if now - self.bar_at < 3000.0 { 1.0 } else { 1.0 - ((now - self.bar_at - 3000.0) / 400.0).min(1.0) };
        if max > 0.0 && bar > 0.0 {
            let track = rect(PANE_X + PANE_W - 12.0, ROWS_TOP + 6.0, 6.0, ROWS_H - 12.0);
            ui.rrect(track, 3.0, 0.0, pal.track, k * bar);
            let share = (ROWS_H / self.content_h).max(0.1);
            let th = track.h * share;
            let ty = track.y + scroll / max * (track.h - th);
            ui.rrect(rect(track.x, ty, 6.0, th), 3.0, 0.0, pal.mute, k * bar);
        }
        // The hint line.
        let hint = ui.ellipsize(&self.hint(&items), 21.0, W400, w);
        let b = ui.baseline(21.0, W400, 21.0 * 1.3);
        ui.put(&hint, 21.0, W400, X0, ROWS_TOP + ROWS_H + 18.0 + b, pal.mute, k);
        ui.set_tf([0.0, 0.0, 1.0, 0.0, 0.0]);
    }

    fn draw_rail(&mut self, ui: &mut Ui, k: f32) {
        self.targets.clear();
        let pal = ui.cfg.pal;
        let x = WIN.x + 1.0;
        let w = RAIL_W - 1.0;
        for (i, (id, icon)) in SECTIONS.iter().enumerate() {
            // About stands at the bottom of the rail, under a line.
            let y =
                if *id == "about" { WIN.y + WIN.h - 1.0 - 28.0 - 116.0 } else { ROWS_TOP + 18.0 + i as f32 * 116.0 };
            if *id == "about" {
                ui.fill(rect(x, y, w, 1.0), pal.line, k);
            }
            self.targets.push((rect(x, y, w, 116.0), None, Some(i)));
            let active = i == self.section;
            let focused = active && self.rail;
            let colour = if focused {
                pal.hot
            } else if active {
                pal.text
            } else {
                pal.mute
            };
            if focused {
                ui.fill(rect(x, y, w, 116.0), pal.hover, k);
            }
            if active {
                ui.rrect(rect(x, y + 22.0, 5.0, 72.0), 2.5, 0.0, pal.accent, k);
            }
            let top = y + (116.0 - (40.0 + 6.0 + 17.0 * 1.3)) / 2.0;
            ui.glyph(icon, rect(x + (w - 40.0) / 2.0, top, 40.0, 40.0), colour, k);
            let label = ui.ellipsize(&t(&format!("section.{id}.short")), 17.0, W400, w - 28.0);
            let lw = ui.measure(&label, 17.0, W400);
            let b = ui.baseline(17.0, W400, 17.0 * 1.3);
            ui.put(&label, 17.0, W400, x + (w - lw) / 2.0, top + 46.0 + b, colour, k);
            if focused {
                ui.rrect(rect(x + 8.0, y + 6.0, w - 16.0, 116.0 - 12.0), 14.0, 3.0, pal.focus, k);
            }
        }
    }

    /// The width the right side of a row takes (value, switch, chevron).
    fn value_width(&self, ui: &Ui, item: Item, ctx: &Ctx) -> f32 {
        match item {
            Item::Row(Opt(key)) => match opt(key).kind {
                Kind::Toggle(_) => 72.0 + 20.0,
                Kind::Slider(..) => 0.0,
                Kind::Choice(..) => {
                    let v = Self::status(Opt(key), ctx);
                    let swatch = if key == "appAccent" { 40.0 } else { 0.0 };
                    (ui.measure(&v, 28.0, W400) + swatch).min(330.0) + 20.0
                }
            },
            Item::Row(r @ Page(_)) => {
                let s = Self::status(r, ctx);
                let w = if s.is_empty() { 0.0 } else { ui.measure(&s, 28.0, W400).min(330.0) + 16.0 };
                w + ui.measure("›", 28.0, W400) + 20.0
            }
            Item::Row(r @ Act(_)) => {
                let s = Self::status(r, ctx);
                if s.is_empty() {
                    0.0
                } else {
                    ui.measure(&s, 28.0, W400).min(330.0) + 20.0
                }
            }
            Item::Row(App(_)) => 72.0 + 20.0 + ui.measure("↕", 28.0, W400) + 20.0,
            _ => 0.0,
        }
    }

    fn switch(ui: &mut Ui, x: f32, cy: f32, on: bool, alpha: f32) {
        let pal = ui.cfg.pal;
        ui.rrect(rect(x, cy - 18.0, 72.0, 36.0), 18.0, 0.0, if on { pal.accent } else { pal.track }, alpha);
        ui.rrect(rect(x + 4.0 + if on { 36.0 } else { 0.0 }, cy - 14.0, 28.0, 28.0), 14.0, 0.0, pal.knob, alpha);
    }

    fn draw_item(&self, ui: &mut Ui, ctx: &Ctx, item: Item, r: FRect, value_w: f32, focused: bool, k: f32) {
        let pal = ui.cfg.pal;
        let held = focused && self.held;
        match item {
            Item::Row(Group(key)) => {
                let b = ui.baseline(22.0, W400, 22.0 * 1.3);
                ui.put(&t(key).to_uppercase(), 22.0, W400, X0, r.y + 26.0 + b, pal.mute, k);
                return;
            }
            Item::Row(Info(i)) => {
                let (head, text) = self.info(i, ctx);
                let (px, colour, top) =
                    if head { (22.0, pal.mute, r.y + 12.0 + 14.0) } else { (25.0, pal.dim, r.y + 12.0) };
                let b = ui.baseline(px, W400, px * 1.3);
                for (n, line) in ui.wrap(&text, px, W400, X1 - X0).iter().enumerate() {
                    ui.put(line, px, W400, X0, top + n as f32 * px * 1.3 + b, colour, k);
                }
                return;
            }
            Item::Choice(key, i) => {
                let Kind::Choice(values, ..) = opt(key).kind else { return };
                let o = rect(X0, r.y, X1 - X0, 68.0);
                let selected = ctx.prefs.choice(key) == values[i];
                if focused {
                    ui.rrect(o, 12.0, 0.0, pal.hover, k);
                }
                let colour = if focused {
                    pal.hot
                } else if selected {
                    pal.text
                } else {
                    pal.dim
                };
                let mut x = X0 + 24.0;
                if key == "appAccent" {
                    Self::swatch(ui, x, o.y + 34.0, values[i], k);
                    x += 26.0 + 14.0;
                }
                let b = ui.baseline(27.0, W400, 68.0);
                let label = ui.ellipsize(&Self::value_label(key, values[i]), 27.0, W400, X1 - x - 70.0);
                ui.put(&label, 27.0, W400, x, o.y + b, colour, k);
                if selected {
                    let check = if focused && pal.contrast { pal.hot } else { pal.accent };
                    let cw = ui.measure("✓", 26.0, W400);
                    ui.put("✓", 26.0, W400, X1 - 24.0 - cw, o.y + ui.baseline(26.0, W400, 68.0), check, k);
                }
                if focused {
                    ui.rrect(o, 12.0, 3.0, pal.focus, k);
                }
                return;
            }
            Item::Row(_) => {}
        }
        let Item::Row(row) = item else { return };
        if focused {
            ui.fill(r, pal.hover_soft, k);
        }
        let text_colour = if focused && pal.contrast { pal.hot } else { pal.text };
        let label = Self::label(row, ctx);
        let off = matches!(row, App(i) if !ctx.prefs.app_shown(&ctx.apps[i]));
        let dim = if off { 0.5 } else { 1.0 };
        let lines = ui.wrap(&label, LABEL_PX, W400, X1 - X0 - value_w);
        let slider = matches!(row, Opt(key) if matches!(opt(key).kind, Kind::Slider(..)));
        let block = lines.len().max(1) as f32 * LABEL_LH;
        let top = if slider { r.y + 22.0 } else { r.y + (r.h - block) / 2.0 };
        let b = ui.baseline(LABEL_PX, W400, LABEL_LH);
        for (n, line) in lines.iter().enumerate() {
            ui.put(line, LABEL_PX, W400, X0, top + n as f32 * LABEL_LH + b, text_colour, k * dim);
        }
        let cy = r.y + r.h / 2.0;
        let value_colour = if focused { text_colour } else { pal.dim };
        let vb = ui.baseline(28.0, W400, 28.0 * 1.3);
        let right_text = |ui: &mut Ui, s: &str, right: f32, colour, alpha| {
            let s = ui.ellipsize(s, 28.0, W400, 330.0);
            let w = ui.measure(&s, 28.0, W400);
            ui.put(&s, 28.0, W400, right - w, cy - 28.0 * 1.3 / 2.0 + vb, colour, alpha);
            w
        };
        match row {
            Opt(key) => match opt(key).kind {
                Kind::Toggle(_) => Self::switch(ui, X1 - 72.0, cy, ctx.prefs.on(key), k),
                Kind::Slider(min, max, _, _) => {
                    let ratio = (ctx.prefs.num(key) - min) as f32 / (max - min) as f32;
                    let track = rect(X0, top + block + 16.0, X1 - X0, 8.0);
                    ui.rrect(track, 4.0, 0.0, if held { pal.track_hot } else { pal.track }, k);
                    ui.rrect(rect(track.x, track.y, track.w * ratio, 8.0), 4.0, 0.0, pal.accent, k);
                    let d = if held { 32.5 } else { 26.0 };
                    let kx = track.x + track.w * ratio;
                    ui.rrect(rect(kx - d / 2.0, track.y + 4.0 - d / 2.0, d, d), d / 2.0, 0.0, pal.knob, k);
                }
                Kind::Choice(..) => {
                    let s = Self::status(row, ctx);
                    let w = right_text(ui, &s, X1, value_colour, k);
                    if key == "appAccent" {
                        Self::swatch(ui, X1 - w - 14.0 - 26.0, cy, ctx.prefs.choice(key), k);
                    }
                }
            },
            Page(_) => {
                let chevron = ui.measure("›", 28.0, W400);
                ui.put(
                    "›",
                    28.0,
                    W400,
                    X1 - chevron,
                    cy - 28.0 * 1.3 / 2.0 + vb,
                    if focused { pal.text } else { pal.mute },
                    k,
                );
                let s = Self::status(row, ctx);
                if !s.is_empty() {
                    right_text(ui, &s, X1 - chevron - 16.0, value_colour, k);
                }
            }
            Act(_) => {
                let s = Self::status(row, ctx);
                if !s.is_empty() {
                    right_text(ui, &s, X1, value_colour, k);
                }
            }
            App(i) => {
                let arrows = ui.measure("↕", 28.0, W400);
                let colour = if held { pal.accent } else { pal.mute };
                ui.put("↕", 28.0, W400, X1 - arrows, cy - 28.0 * 1.3 / 2.0 + vb, colour, k * dim);
                Self::switch(ui, X1 - arrows - 20.0 - 72.0, cy, ctx.prefs.app_shown(&ctx.apps[i]), k);
            }
            _ => {}
        }
        if focused {
            let ring = if held { pal.accent } else { pal.focus };
            ui.rrect(rect(PANE_X + 24.0, r.y + 6.0, PANE_W - 48.0, r.h - 12.0), 14.0, 3.0, ring, k);
        }
    }

    fn swatch(ui: &mut Ui, x: f32, cy: f32, accent: &str, k: f32) {
        let c = crate::prefs::accent_rgb(accent);
        let r = rect(x, cy - 13.0, 26.0, 26.0);
        ui.rrect(r, 13.0, 0.0, c, k);
        ui.rrect(r, 13.0, 1.0, ui.cfg.pal.line, k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::ACCENT_NAMES;

    fn ctx<'a>(prefs: &'a mut Prefs, apps: &'a [App]) -> Ctx<'a> {
        Ctx { prefs, apps, state: ListState::Ready, version: "0" }
    }

    fn apps() -> Vec<App> {
        (0..3).map(|i| App { id: format!("a{i}"), title: format!("A{i}"), ..Default::default() }).collect()
    }

    #[test]
    fn rail_rows_and_back() {
        let (mut p, apps) = (Prefs::load(None), apps());
        let mut c = ctx(&mut p, &apps);
        let mut m = Menu::new(0.0);
        assert_eq!(m.key(MKey::Down, &mut c, 0.0), Out::Moved);
        assert_eq!(SECTIONS[m.section].0, "common");
        assert_eq!(m.key(MKey::Up, &mut c, 0.0), Out::Moved);
        assert_eq!(m.key(MKey::Up, &mut c, 0.0), Out::Moved, "the rail wraps");
        assert_eq!(SECTIONS[m.section].0, "about");
        assert_eq!(m.key(MKey::Back, &mut c, 0.0), Out::Close);
        assert_eq!(m.key(MKey::Menu, &mut c, 0.0), Out::Leave);
    }

    #[test]
    fn toggles_choices_and_pages() {
        let (mut p, apps) = (Prefs::load(None), apps());
        let mut c = ctx(&mut p, &apps);
        let mut m = Menu::new(0.0);
        m.enter_section(2); // Appearance
        m.key(MKey::Right, &mut c, 0.0);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Moved, "Theme opens");
        assert_eq!(m.path.len(), 1);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Changed, "Dark mode flips");
        assert!(!c.prefs.on("appDarkMode"));
        m.key(MKey::Down, &mut c, 0.0);
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Moved, "Accent opens its list");
        m.key(MKey::Down, &mut c, 0.0); // the first colour
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Changed);
        assert_eq!(c.prefs.choice("appAccent"), ACCENT_NAMES[0]);
        assert!(m.expanded.is_none());
        assert_eq!(m.key(MKey::Back, &mut c, 0.0), Out::Moved, "back to Appearance");
        assert!(m.path.is_empty());
        assert_eq!(m.focus, 0, "on the row that opened the page");
        assert_eq!(m.key(MKey::Left, &mut c, 0.0), Out::Moved);
        assert!(m.rail);
    }

    #[test]
    fn slider_and_apps() {
        let (mut p, apps) = (Prefs::load(None), apps());
        let mut c = ctx(&mut p, &apps);
        let mut m = Menu::new(0.0);
        m.enter_section(2);
        m.rail = false;
        m.key(MKey::Down, &mut c, 0.0);
        m.key(MKey::Ok, &mut c, 0.0); // Background
        m.key(MKey::Ok, &mut c, 0.0); // pick up the slider
        assert_eq!(m.key(MKey::Right, &mut c, 0.0), Out::Changed);
        assert_eq!(c.prefs.num("appBg"), 20);
        m.key(MKey::Ok, &mut c, 0.0);
        assert!(!m.held);
        m.enter_section(0);
        // Home, Refresh, then the apps.
        m.focus = 2;
        m.key(MKey::Ok, &mut c, 0.0);
        assert!(m.held);
        assert_eq!(m.key(MKey::Left, &mut c, 0.0), Out::Changed);
        assert!(!c.prefs.app_shown(&apps[0]));
        assert_eq!(m.key(MKey::Down, &mut c, 0.0), Out::Changed);
        let mut ids = vec!["a0", "a1", "a2"];
        c.prefs.order(&mut ids, |s| s);
        assert_eq!(ids, ["a1", "a0", "a2"]);
        assert_eq!(m.focus, 3, "the focus moves with the app");
    }

    #[test]
    fn every_choice_reads() {
        crate::strings::set_language("en");
        assert_eq!(Menu::value_label("dockSide", "right"), "Right");
        assert_eq!(Menu::value_label("appAutoHide", "30"), "30 s");
        assert_eq!(Menu::value_label("dockQuick4", "submenu"), "Submenu");
        assert_eq!(Menu::value_label("appClockSize", "xl"), "XL");
        assert_eq!(Menu::value_label("appTimeFormat", "12h"), "2:05 PM");
        assert_eq!(Menu::value_label("appTimeFormat", "off"), "Empty");
        assert_eq!(Menu::value_label("appAccent", "teal"), "Teal");
    }
}
