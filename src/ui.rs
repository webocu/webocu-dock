//! Drawing: textures cached by what they show, the dock with its transitions, its submenu and
//! balloons, the toast and the dialog (webocu-dock source/css/app.css, js/dock.js). The Settings
//! window (menu.rs) draws with the same primitives.

use crate::apps::{self, App};
use crate::dock::{cmd, Dock, Key, ListState, Spot};
use crate::ease::{self, Glide};
use crate::layout::{self as l, Look, Panel};
use crate::paint::{self, Colour, Layer, Rgba};
use crate::prefs::{Palette, Prefs, DANGER};
use crate::sdl::{self, FRect, Renderer, Tex};
use crate::strings::t;
use crate::text::Fonts;
use std::collections::HashMap;

/// A baked background: width, height, kind (panel, window, dialog), settings generation.
pub type BackKey = (i32, i32, u8, u32);

pub const W400: usize = 0;
pub const W600: usize = 1;
pub const W700: usize = 2;

const ENTER_MS: f32 = 240.0;
const FADE_MS: f32 = 200.0;
const MAG_MS: f32 = 160.0;
/// The swell's transition while the pointer drives it (app.css .dock.is-tracking).
const TRACK_MS: f32 = 70.0;
const SCROLL_MS: f32 = 180.0;
const SPIN_MS: f32 = 900.0;
const TOAST_MS: f32 = 160.0;
const NOTE_MS: f32 = 120.0;
const SUB_MS: f32 = 140.0;
const TOAST_HOLD_MS: f32 = 2000.0;
pub const WHITE: Colour = [255, 255, 255, 255];
const NO_TF: [f32; 5] = [0.0, 0.0, 1.0, 0.0, 0.0];

/// The settings as drawing needs them.
#[derive(Clone, Debug, PartialEq)]
pub struct Cfg {
    pub pal: Palette,
    pub magnify: f32,
    pub effect: &'static str,
    pub bg: f32,
    pub bg_rail: f32,
    /// The whole layer's opacity (Appearance -> Transparency).
    pub opacity: f32,
    /// The bands' scales, 0 when off.
    pub clock: f32,
    pub date: f32,
    pub clock_accent: bool,
    pub date_accent: bool,
    pub bold: bool,
    pub right: bool,
    pub offset_x: f32,
    pub offset_y: f32,
    pub toast_top: bool,
    pub toast_align: &'static str,
    /// Balloons with names: for apps, for the foot, for the submenu.
    pub hints: [bool; 3],
    pub hint_ms: f32,
    pub hint_place: &'static str,
    pub hint_style: &'static str,
    pub hint_effect: &'static str,
    pub hint_text: bool,
    pub hint_border: bool,
}

fn size_scale(s: &str) -> f32 {
    match s {
        "xs" => 0.8,
        "s" => 0.9,
        "l" => 1.1,
        "xl" => 1.25,
        _ => 1.0,
    }
}

impl Cfg {
    pub fn new(p: &Prefs) -> Cfg {
        let band = |format: &str, size: &str| if p.choice(format) == "off" { 0.0 } else { size_scale(p.choice(size)) };
        Cfg {
            pal: p.palette(),
            magnify: match p.choice("dockMagnify") {
                "off" => 1.0,
                "small" => 1.12,
                "large" => 1.3,
                _ => 1.22,
            },
            effect: p.choice("dockEffect"),
            bg: p.num("appBg") as f32 / 100.0,
            bg_rail: p.num("appBgRail") as f32 / 100.0,
            opacity: (100 - p.num("appTransparency")) as f32 / 100.0,
            clock: band("appTimeFormat", "appClockSize"),
            date: band("appDateFormat", "appDateSize"),
            clock_accent: p.on("appClockColour"),
            date_accent: p.on("appDateColour"),
            bold: p.on("appClockBold"),
            right: p.choice("dockSide") == "right",
            offset_x: p.num("dockOffsetX") as f32,
            offset_y: p.num("dockOffsetY") as f32,
            toast_top: p.on("appToastTop"),
            toast_align: p.choice("appToastAlign"),
            hints: [p.on("dockHintsApps"), p.on("dockHintsQuick"), p.on("dockHintsSub")],
            hint_ms: p.choice_f32("dockLabels") * 1000.0,
            hint_place: p.choice("dockLabelPlace"),
            hint_style: p.choice("dockLabelStyle"),
            hint_effect: p.choice("dockLabelEffect"),
            hint_text: p.on("dockLabelText"),
            hint_border: p.on("dockLabelBorder"),
        }
    }
}

struct Text {
    tex: Tex,
    baseline: i32,
    left: i32,
    advance: f32,
}

pub struct Toast {
    pub text: String,
    pub busy: bool,
    pub hide_at: Option<f32>,
    shown: Glide,
}

/// A question with Cancel and a red Confirm (dialog.js).
pub struct Dialog {
    pub text: String,
    pub confirm: String,
    pub on_confirm: bool,
    pub opened: f32,
}

/// A balloon with a name: where it stands and how it comes in.
struct Label {
    text: String,
    x: Glide,
    y: Glide,
    w: f32,
    h: f32,
    slide: (f32, f32),
    on: Glide,
    hide_at: f32,
}

/// The point the icons swell around, in its group's coordinates: the grid (scrolled content), the
/// foot or the submenu column (inside their padding).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Swell {
    Grid(f32, f32),
    Foot(f32, f32),
    Sub(f32, f32),
}

/// What the pointer is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Tile(usize),
    Foot(usize),
    Sub(usize),
    /// The grid or the foot between the tiles.
    Grid,
    /// The panel or the submenu elsewhere.
    Panel,
    /// The picture beside the dock.
    Outside,
}

pub struct Ui {
    ren: *mut Renderer,
    fonts: Fonts,
    pub cfg: Cfg,
    texts: HashMap<(String, u32, usize), Text>,
    shapes: HashMap<(i32, i32, i32, i32), Tex>,
    glyphs: HashMap<&'static str, Option<Tex>>,
    pics: HashMap<&'static str, Rgba>,
    backs: HashMap<BackKey, Tex>,
    /// Counts the settings that change the backgrounds, so a bake for older ones is not used.
    generation: u32,
    icons: HashMap<String, Tex>,
    letters: HashMap<String, Tex>,
    /// Where the pointer swells the icons; None while the arrows drive.
    pub swell: Option<Swell>,
    mags: Vec<Glide>,
    foot_mags: Vec<Glide>,
    sub_mags: Vec<Glide>,
    scroll: Glide,
    note_on: Glide,
    sub_on: Glide,
    /// When the entrance started; None while the dock rests (hidden).
    pub open_at: Option<f32>,
    pub toast: Option<Toast>,
    label: Option<Label>,
    /// Translation, scale and the scale's origin of what is drawn now.
    tf: [f32; 5],
    pub backdrop: Option<Tex>,
    /// The dialog's Cancel and Confirm where the last frame put them, for the pointer.
    pub dialog_btns: Option<[FRect; 2]>,
}

fn tex(ren: *mut Renderer, img: &Rgba) -> Tex {
    Tex::from_rgba(ren, img.w, img.h, &img.px).unwrap_or_else(|| {
        crate::log!("texture {}x{} failed: {}", img.w, img.h, sdl::error());
        std::process::abort()
    })
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> FRect {
    FRect { x, y, w, h }
}

/// The glyphs of the commands and of the window's sections (tools/glyphs.sh).
fn glyph_png(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "about" => include_bytes!("../assets/icon-about.png"),
        "app" => include_bytes!("../assets/icon-app.png"),
        "apps" => include_bytes!("../assets/icon-apps.png"),
        "browser" => include_bytes!("../assets/icon-browser.png"),
        "common" => include_bytes!("../assets/icon-common.png"),
        "eco" => include_bytes!("../assets/icon-eco.png"),
        "home" => include_bytes!("../assets/icon-home.png"),
        "homehub" => include_bytes!("../assets/icon-homehub.png"),
        "look" => include_bytes!("../assets/icon-look.png"),
        "media" => include_bytes!("../assets/icon-media.png"),
        "power" => include_bytes!("../assets/icon-power.png"),
        "restart" => include_bytes!("../assets/icon-restart.png"),
        "screenoff" => include_bytes!("../assets/icon-screenoff.png"),
        "store" => include_bytes!("../assets/icon-store.png"),
        "submenu" => include_bytes!("../assets/icon-submenu.png"),
        "syssettings" => include_bytes!("../assets/icon-syssettings.png"),
        "timer" => include_bytes!("../assets/icon-timer.png"),
        _ => return None,
    })
}

fn pic_png(name: &str) -> &'static [u8] {
    match name {
        "pane-light" => include_bytes!("../assets/pane-light.png"),
        "rail-dark" => include_bytes!("../assets/rail-dark.png"),
        "rail-light" => include_bytes!("../assets/rail-light.png"),
        _ => include_bytes!("../assets/pane-dark.png"),
    }
}

impl Ui {
    pub fn new(ren: *mut Renderer, fonts: Fonts, cfg: Cfg) -> Ui {
        Ui {
            ren,
            fonts,
            cfg,
            texts: HashMap::new(),
            shapes: HashMap::new(),
            glyphs: HashMap::new(),
            pics: HashMap::new(),
            backs: HashMap::new(),
            generation: 0,
            icons: HashMap::new(),
            letters: HashMap::new(),
            swell: None,
            mags: Vec::new(),
            foot_mags: Vec::new(),
            sub_mags: Vec::new(),
            scroll: Glide::new(0.0),
            note_on: Glide::new(0.0),
            sub_on: Glide::new(0.0),
            open_at: None,
            toast: None,
            label: None,
            tf: NO_TF,
            backdrop: None,
            dialog_btns: None,
        }
    }

    /// New settings: what was baked from the old ones goes.
    pub fn set_cfg(&mut self, cfg: Cfg) {
        if cfg.pal != self.cfg.pal || cfg.bg != self.cfg.bg || cfg.bg_rail != self.cfg.bg_rail {
            self.backs.clear();
            self.generation += 1;
        }
        self.cfg = cfg;
    }

    /// The language changed: every text is drawn again.
    pub fn forget_texts(&mut self) {
        self.texts.clear();
    }

    pub fn set_icon(&mut self, id: &str, img: &Rgba) {
        self.icons.insert(id.to_string(), tex(self.ren, img));
    }

    // ---------------------------------------------------------------- primitives ---

    /// Translation, scale and the scale's origin for what is drawn next (the window's opening).
    pub fn set_tf(&mut self, tf: [f32; 5]) {
        self.tf = tf;
    }

    fn place(&self, r: FRect) -> FRect {
        let [dx, dy, s, ox, oy] = self.tf;
        FRect { x: ox + (r.x - ox) * s + dx, y: oy + (r.y - oy) * s + dy, w: r.w * s, h: r.h * s }
    }

    fn draw(&self, t: &Tex, r: FRect, c: Colour, alpha: f32) {
        t.draw(self.ren, self.place(r), [c[0], c[1], c[2]], c[3] as f32 / 255.0 * alpha * self.cfg.opacity);
    }

    pub fn fill(&self, r: FRect, c: Colour, alpha: f32) {
        let a = (c[3] as f32 * alpha * self.cfg.opacity).round().clamp(0.0, 255.0) as u8;
        if a > 0 {
            unsafe {
                sdl::SDL_SetRenderDrawColor(self.ren, c[0], c[1], c[2], a);
                sdl::SDL_RenderFillRectF(self.ren, &self.place(r));
            }
        }
    }

    /// A rounded rectangle in colour `c`: filled (`border` 0), or its border inside the edge.
    pub fn rrect(&mut self, r: FRect, radius: f32, border: f32, c: Colour, alpha: f32) {
        if radius <= 0.0 && border <= 0.0 {
            return self.fill(r, c, alpha);
        }
        let (w, h) = (r.w.round().max(1.0) as i32, r.h.round().max(1.0) as i32);
        let key = (w, h, (radius * 4.0) as i32, (border * 4.0) as i32);
        if !self.shapes.contains_key(&key) {
            let img = if border > 0.0 {
                paint::ring(w, h, radius, border, WHITE)
            } else {
                paint::rounded(w, h, radius, WHITE)
            };
            self.shapes.insert(key, tex(self.ren, &img));
        }
        self.draw(&self.shapes[&key], r, c, alpha);
    }

    /// The spinner: a 3px ring in `ring`, its top quarter in `top` turning once in 900ms (`turn`).
    pub fn spinner(&mut self, r: FRect, ring: Colour, top: Colour, alpha: f32, now: f32, turn: bool) {
        let s = (r.w * 2.0).round() as i32;
        let angle = if turn { ((now % SPIN_MS) / SPIN_MS * 360.0) as f64 } else { 0.0 };
        for (arc, c) in [(false, ring), (true, top)] {
            let key = (s, s, if arc { -2 } else { -1 }, 6);
            if !self.shapes.contains_key(&key) {
                let img =
                    if arc { paint::spinner(s, 6.0, [0; 4], WHITE) } else { paint::spinner(s, 6.0, WHITE, WHITE) };
                self.shapes.insert(key, tex(self.ren, &img));
            }
            let a = c[3] as f32 / 255.0 * alpha * self.cfg.opacity;
            self.shapes[&key].draw_rotated(self.ren, self.place(r), [c[0], c[1], c[2]], a, angle);
        }
    }

    fn text_tex(&mut self, s: &str, px: f32, weight: usize) -> (String, u32, usize) {
        let key = (s.to_string(), (px * 4.0) as u32, weight);
        if !self.texts.contains_key(&key) {
            if self.texts.len() > 600 {
                self.texts.clear();
            }
            let line = self.fonts.faces[weight].line(s, px);
            let t =
                Text { tex: tex(self.ren, &line.img), baseline: line.baseline, left: line.left, advance: line.advance };
            self.texts.insert(key.clone(), t);
        }
        key
    }

    pub fn measure(&self, s: &str, px: f32, weight: usize) -> f32 {
        self.fonts.faces[weight].measure(s, px)
    }

    /// Where the baseline sits in a line box `line_h` tall.
    pub fn baseline(&self, px: f32, weight: usize, line_h: f32) -> f32 {
        self.fonts.faces[weight].baseline_in(px, line_h)
    }

    /// A line of text with its pen at `x` and its baseline at `base`; returns its width.
    pub fn put(&mut self, s: &str, px: f32, weight: usize, x: f32, base: f32, c: Colour, alpha: f32) -> f32 {
        if s.is_empty() {
            return 0.0;
        }
        let key = self.text_tex(s, px, weight);
        let t = &self.texts[&key];
        let r = rect((x - t.left as f32).round(), (base - t.baseline as f32).round(), t.tex.w as f32, t.tex.h as f32);
        self.draw(&t.tex, r, c, alpha);
        t.advance
    }

    /// `s` cut with an ellipsis to fit `max` pixels (CSS text-overflow: ellipsis).
    pub fn ellipsize(&self, s: &str, px: f32, weight: usize, max: f32) -> String {
        if self.measure(s, px, weight) <= max {
            return s.to_string();
        }
        let mut cut: String = s.to_string();
        while !cut.is_empty() && self.measure(&format!("{cut}…"), px, weight) > max {
            cut.pop();
        }
        format!("{}…", cut.trim_end())
    }

    pub fn wrap(&self, s: &str, px: f32, weight: usize, max: f32) -> Vec<String> {
        s.split('\n').flat_map(|p| self.fonts.faces[weight].wrap(p, px, max)).collect()
    }

    /// A glyph of a command or a section (a 24-unit SVG rendered at 80px), tinted.
    pub fn glyph(&mut self, name: &'static str, r: FRect, c: Colour, alpha: f32) {
        if !self.glyphs.contains_key(name) {
            let t = glyph_png(name).and_then(|b| paint::decode_png(b).ok()).map(|img| tex(self.ren, &img));
            self.glyphs.insert(name, t);
        }
        if let Some(Some(t)) = self.glyphs.get(name) {
            self.draw(t, r, c, alpha);
        }
    }

    pub fn clip(&self, r: Option<FRect>) {
        let r = r.map(|r| self.place(r)).map(|r| {
            let (x, y) = (r.x.floor(), r.y.floor());
            let (w, h) = ((r.x + r.w - x).ceil().max(0.0), (r.y + r.h - y).ceil().max(0.0));
            sdl::Rect { x: x as i32, y: y as i32, w: w as i32, h: h as i32 }
        });
        unsafe {
            sdl::SDL_RenderSetClipRect(self.ren, r.as_ref().map_or(std::ptr::null(), |r| r as *const _));
        }
    }

    fn pic(&mut self, name: &'static str) -> Rgba {
        self.pics.entry(name).or_insert_with(|| paint::decode_png(pic_png(name)).unwrap_or_default()).clone()
    }

    /// The work of baking a panel's background (the dock, its submenu, or with a `rail` width the
    /// Settings window), to run here or on a worker: its key and what makes the pixels.
    pub fn background_job(&mut self, w: i32, h: i32, rail: Option<i32>) -> (BackKey, impl FnOnce() -> Rgba + Send) {
        let dark = self.cfg.pal.dark;
        let pane = self.pic(if dark { "pane-dark" } else { "pane-light" });
        let rail_pic = self.pic(if dark { "rail-dark" } else { "rail-light" });
        let (pal, bg, bg_rail) = (self.cfg.pal, self.cfg.bg, self.cfg.bg_rail);
        let job = move || {
            let pane_layer = |x0| Layer { x0, x1: w - 1, fill: None, pic: Some(&pane), alpha: bg };
            let layers = match rail {
                Some(rw) => {
                    vec![
                        Layer { x0: 1, x1: rw, fill: Some(pal.rail), pic: Some(&rail_pic), alpha: bg_rail },
                        pane_layer(rw + 1),
                    ]
                }
                None => vec![pane_layer(1)],
            };
            let t0 = std::time::Instant::now();
            let img = paint::panel(w, h, l::RADIUS, pal.panel1, pal.panel2, pal.line, &layers);
            crate::log!("baked a {w}x{h} background in {} ms", t0.elapsed().as_millis());
            img
        };
        ((w, h, rail.is_some() as u8, self.generation), job)
    }

    /// A background baked elsewhere; one baked for older settings is dropped.
    pub fn put_background(&mut self, key: BackKey, img: &Rgba) {
        if key.3 == self.generation {
            self.backs.insert(key, tex(self.ren, img));
        }
    }

    pub fn has_background(&self, w: i32, h: i32, rail: bool) -> bool {
        self.backs.contains_key(&(w, h, rail as u8, self.generation))
    }

    /// A panel's background, baked here when it was not baked ahead.
    pub fn background(&mut self, r: FRect, rail: Option<i32>, alpha: f32) {
        let (w, h) = (r.w.round() as i32, r.h.round() as i32);
        let key = (w, h, rail.is_some() as u8, self.generation);
        if !self.backs.contains_key(&key) {
            let (key, job) = self.background_job(w, h, rail);
            let img = job();
            self.put_background(key, &img);
        }
        self.draw(&self.backs[&key], r, WHITE, alpha);
    }

    /// The dialog's box: the gradient of --dialog-1 to --dialog-2, radius 24, the --line border.
    fn dialog_box(&mut self, r: FRect, alpha: f32) {
        let (w, h) = (r.w.round() as i32, r.h.round() as i32);
        let key = (w, h, 2, self.generation);
        if !self.backs.contains_key(&key) {
            let pal = self.cfg.pal;
            let img = paint::panel(w, h, 24.0, pal.dialog1, pal.dialog2, pal.line, &[]);
            self.backs.insert(key, tex(self.ren, &img));
        }
        self.draw(&self.backs[&key], r, WHITE, alpha);
    }

    pub fn clear(&self) {
        unsafe {
            sdl::SDL_SetRenderDrawColor(self.ren, 0, 0, 0, 0);
            sdl::SDL_RenderClear(self.ren);
        }
        if let Some(b) = &self.backdrop {
            b.draw(self.ren, rect(0.0, 0.0, l::LAYOUT_W, l::LAYOUT_H), [255, 255, 255], 1.0);
        }
    }

    // ------------------------------------------------------------------- state ---

    /// Shows a balloon at the top of the screen (dock.js: Menu.toast / Menu.busy).
    pub fn toast(&mut self, text: &str, busy: bool, now: f32) {
        let mut shown = self.toast.as_ref().map(|t| t.shown).unwrap_or(Glide::new(0.0));
        shown.go(1.0, now, TOAST_MS, ease::ease_out);
        let hide_at = (!busy).then_some(now + TOAST_HOLD_MS);
        self.toast = Some(Toast { text: text.to_string(), busy, hide_at, shown });
    }

    pub fn hide_toast(&mut self, now: f32) {
        if let Some(t) = &mut self.toast {
            t.shown.go(0.0, now, TOAST_MS, ease::ease_out);
            t.hide_at = None;
            t.busy = false;
        }
    }

    /// The dock comes out (the entrance plays) or goes away at once (dock.js rest/playIn).
    pub fn open(&mut self, now: f32) {
        self.open_at = Some(now);
    }

    pub fn rest(&mut self) {
        self.open_at = None;
        self.swell = None;
        self.label = None;
        self.note_on.set(0.0);
        self.sub_on.set(0.0);
        for m in self.mags.iter_mut().chain(self.foot_mags.iter_mut()).chain(self.sub_mags.iter_mut()) {
            m.set(1.0);
        }
    }

    /// The panel for the dock as it is now: its height follows the rows.
    pub fn panel(&self, dock: &Dock) -> Panel {
        let c = &self.cfg;
        Panel::new(Look {
            cols: dock.cols,
            rows: l::visible_rows(dock.apps.len(), dock.cols, dock.max_rows, dock.ready()),
            clock: c.clock,
            date: c.date,
            right: c.right,
            offset_x: c.offset_x,
            offset_y: c.offset_y,
            buttons: dock.foot().len(),
        })
    }

    /// The submenu column: beside the dock on the picture's side (the other side when there is no
    /// room), its bottom level with the foot. And whether the dock is left of it.
    fn sub_box(&self, dock: &Dock, p: &Panel) -> (FRect, bool) {
        let n = dock.sub_items.len() as f32;
        let (w, h) = (p.half + 2.0 * l::PAD + 2.0, n * p.half + (n - 1.0) * l::GAP + 2.0 * l::PAD + 2.0);
        let y = (p.y + p.foot_y + p.half - h).clamp(0.0, l::LAYOUT_H - h);
        let (to_right, to_left) = (p.x + p.w + 20.0, p.x - 20.0 - w);
        let fits = |x: f32| x >= 0.0 && x <= l::LAYOUT_W - w;
        let (first, other) = if p.look.right { (to_left, to_right) } else { (to_right, to_left) };
        let x = if fits(first) || !fits(other) { first } else { other };
        (rect(x.clamp(0.0, l::LAYOUT_W - w), y, w, h), x != to_left)
    }

    /// The arrow that closes the submenu: the one toward the dock.
    pub fn sub_toward(&self, dock: &Dock) -> Key {
        if self.sub_box(dock, &self.panel(dock)).1 {
            Key::Left
        } else {
            Key::Right
        }
    }

    /// Points the swell, the scroll, the note and the submenu at the dock's state; called after every
    /// change. The icons swell only under the pointer, never under the arrows' focus. `reveal` brings
    /// the focused tile into view (not for the wheel, which scrolls on its own).
    pub fn follow(&mut self, dock: &Dock, now: f32, reveal: bool) {
        let p = self.panel(dock);
        let open = self.open_at.is_some();
        let most = if open { self.cfg.magnify } else { 1.0 };
        let ms = if self.swell.is_some() { TRACK_MS } else { MAG_MS };
        let swell = self.swell;
        let at = |want: fn(Swell) -> Option<(f32, f32)>| swell.and_then(want);
        let scale = |(cx, cy): (f32, f32), step: f32, w: f32, inner: f32, at: Option<(f32, f32)>| {
            at.map_or(1.0, |(px, py)| l::magnify(((cx - px).powi(2) + (cy - py).powi(2)).sqrt() / step, w, inner, most))
        };
        let grid = at(|s| if let Swell::Grid(x, y) = s { Some((x, y)) } else { None }).filter(|_| dock.ready());
        self.mags.resize(dock.apps.len(), Glide::new(1.0));
        for (i, m) in self.mags.iter_mut().enumerate() {
            let (x, y) = p.tile_at(i);
            let s = scale((x + p.tile / 2.0, y + p.tile / 2.0), p.tile + l::GAP, p.tile, l::ICON, grid);
            m.go(s, now, ms, ease::out_quart);
        }
        let foot = at(|s| if let Swell::Foot(x, y) = s { Some((x, y)) } else { None });
        self.foot_mags.resize(p.look.buttons, Glide::new(1.0));
        for (pos, m) in self.foot_mags.iter_mut().enumerate() {
            let cx = p.foot_button_x(pos) - p.content_x + p.half / 2.0;
            m.go(scale((cx, p.half / 2.0), p.half + l::GAP, p.half, l::GLYPH, foot), now, ms, ease::out_quart);
        }
        let sub = at(|s| if let Swell::Sub(x, y) = s { Some((x, y)) } else { None });
        self.sub_mags.resize(dock.sub_items.len(), Glide::new(1.0));
        for (i, m) in self.sub_mags.iter_mut().enumerate() {
            let cy = i as f32 * (p.half + l::GAP) + p.half / 2.0;
            m.go(scale((p.half / 2.0, cy), p.half + l::GAP, p.half, l::GLYPH, sub), now, ms, ease::out_quart);
        }
        if let (true, Spot::App(i)) = (reveal, dock.current()) {
            let top = p.tile_at(i).1;
            let mut y = self.scroll.target();
            if top < y {
                y = top;
            } else if top + p.tile > y + p.grid_h {
                y = top + p.tile - p.grid_h;
            }
            self.scroll_to(y, &p, dock, now);
        }
        let note = if open && dock.state != ListState::Ready { 1.0 } else { 0.0 };
        self.note_on.go(note, now, NOTE_MS, ease::ease_out);
        let sub = if open && dock.sub.is_some() { 1.0 } else { 0.0 };
        self.sub_on.go(sub, now, SUB_MS, ease::ease_out);
    }

    fn scroll_to(&mut self, y: f32, p: &Panel, dock: &Dock, now: f32) {
        let y = y.clamp(0.0, p.scroll_max(dock.apps.len()));
        if self.open_at.is_some() {
            self.scroll.go(y, now, SCROLL_MS, ease::ease_out);
        } else {
            self.scroll.set(y);
        }
    }

    /// The wheel: a row up (`rows` < 0) or down, without moving the focus.
    pub fn scroll_rows(&mut self, dock: &Dock, rows: i32, now: f32) {
        let p = self.panel(dock);
        let y = self.scroll.target() + rows as f32 * (p.tile + l::GAP);
        self.scroll_to(y, &p, dock, now);
    }

    /// Where the entrance has the panel now (app.css .dock__panel, data-dock-effect): translation,
    /// scale and the scale's origin, and its opacity.
    fn entrance(&self, p: &Panel, now: f32) -> ([f32; 5], f32) {
        let (Some(t0), effect) = (self.open_at, self.cfg.effect) else { return (NO_TF, 0.0) };
        if effect == "none" {
            return (NO_TF, 1.0);
        }
        let k = 1.0 - ease::out_quart((now - t0) / ENTER_MS);
        let alpha = ((now - t0) / FADE_MS).clamp(0.0, 1.0);
        let (left, right) = (p.x, l::LAYOUT_W - p.x - p.w);
        let out = if p.look.right { 1.0 } else { -1.0 };
        let tf = match effect {
            "opposite" => [-out * (p.w + if p.look.right { left } else { right }) * k, 0.0, 1.0, 0.0, 0.0],
            "top" => [0.0, -(p.h + p.y) * k, 1.0, 0.0, 0.0],
            "bottom" => [0.0, (l::LAYOUT_H - p.y) * k, 1.0, 0.0, 0.0],
            "fade" => NO_TF,
            "pop" => [0.0, 0.0, 1.0 - 0.15 * k, if p.look.right { p.x + p.w } else { p.x }, p.y + p.h / 2.0],
            _ => [out * (p.w + self.cfg.offset_x) * k, 0.0, 1.0, 0.0, 0.0],
        };
        (tf, alpha)
    }

    /// What the pointer at (`x`, `y`) is over, and where it swells the icons.
    pub fn hit(&self, dock: &Dock, x: f32, y: f32, now: f32) -> (Hit, Option<Swell>) {
        if self.open_at.is_none() {
            return (Hit::Outside, None);
        }
        let p = self.panel(dock);
        let inside = |r: FRect| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
        if dock.sub.is_some() {
            let (b, _) = self.sub_box(dock, &p);
            if inside(b) {
                let (ix, iy) = (x - b.x - 1.0 - l::PAD, y - b.y - 1.0 - l::PAD);
                let step = p.half + l::GAP;
                let i = (iy / step).floor();
                let on = ix >= 0.0 && ix < p.half && i >= 0.0 && iy - i * step < p.half;
                let hit = if on && (i as usize) < dock.sub_items.len() { Hit::Sub(i as usize) } else { Hit::Panel };
                return (hit, Some(Swell::Sub(ix, iy)));
            }
        }
        let (gx, gy) = (p.x + p.content_x, p.y + p.grid_y);
        if inside(rect(gx, gy, p.content_w, p.grid_h)) {
            let (cx, cy) = (x - gx, y - gy + self.scroll.at(now, ease::ease_out));
            let step = p.tile + l::GAP;
            let (col, row) = ((cx / step).floor() as usize, (cy / step).floor() as usize);
            let on = cx - col as f32 * step < p.tile && cy - row as f32 * step < p.tile && col < dock.cols;
            let i = row * dock.cols + col;
            let hit = if dock.ready() && on && i < dock.apps.len() { Hit::Tile(i) } else { Hit::Grid };
            return (hit, Some(Swell::Grid(cx, cy)));
        }
        let fy = p.y + p.foot_y;
        if inside(rect(gx, fy, p.content_w, p.half)) {
            let on = |pos: &usize| (0.0..p.half).contains(&(x - p.x - p.foot_button_x(*pos)));
            let hit = (0..p.look.buttons).find(on).map_or(Hit::Grid, Hit::Foot);
            return (hit, Some(Swell::Foot(x - gx, y - fy)));
        }
        if inside(rect(p.x, p.y, p.w, p.h)) {
            return (Hit::Panel, None);
        }
        (Hit::Outside, None)
    }

    /// A balloon with the name of the focused tile, button or submenu item, after a move of the
    /// arrows or the pointer (dock.js paintLabel), when Appearance -> Hints has one for its group.
    pub fn announce(&mut self, dock: &Dock, now: f32) {
        let p = self.panel(dock);
        let c = self.cfg.clone();
        let (text, group, tile) = match (dock.sub, dock.current()) {
            (Some(i), _) => {
                let (b, _) = self.sub_box(dock, &p);
                let r = rect(b.x + 1.0 + l::PAD, b.y + 1.0 + l::PAD + i as f32 * (p.half + l::GAP), p.half, p.half);
                (t(cmd(dock.sub_items[i]).name), 2, r)
            }
            (None, Spot::App(i)) if dock.ready() => {
                let (x, y) = p.tile_at(i);
                let top = p.y + p.grid_y + y - self.scroll.target();
                (dock.apps[i].title.clone(), 0, rect(p.x + p.content_x + x, top, p.tile, p.tile))
            }
            (None, Spot::Foot(pos)) => {
                let r = rect(p.x + p.foot_button_x(pos), p.y + p.foot_y, p.half, p.half);
                (t(dock.foot_cmd(pos).name), 1, r)
            }
            _ => return,
        };
        if !c.hints[group] || c.hint_ms <= 0.0 || self.open_at.is_none() {
            self.label = None;
            return;
        }
        let (px, pad) = if c.hint_style == "compact" { (22.0, (8.0, 18.0)) } else { (28.0, (14.0, 28.0)) };
        let weight = if c.hint_style == "text" { W700 } else { W400 };
        let text = self.ellipsize(&text, px, weight, 640.0 - 2.0 * pad.1 - 2.0);
        let w = (self.measure(&text, px, weight) + 2.0 * pad.1 + 2.0).ceil();
        let h = (px * 1.3 + 2.0 * pad.0 + 2.0).round();
        let clamp_x = |x: f32| x.clamp(0.0, l::LAYOUT_W - w);
        let (x, y, slide) = if group == 2 {
            let (b, dock_left) = self.sub_box(dock, &p);
            let x = if dock_left { b.x + b.w + 20.0 } else { b.x - 20.0 - w };
            (clamp_x(x), tile.y + (tile.h / 2.0).round() - h / 2.0, (0.0, 0.0))
        } else if c.hint_place == "tile" {
            let x = clamp_x(tile.x + (tile.w / 2.0).round() - (w / 2.0).round());
            let below = tile.y + tile.h + 12.0;
            (x, if below + h > l::LAYOUT_H { h.max(tile.y - 12.0) - h } else { below }, (0.0, 6.0))
        } else {
            let centre = (tile.y + (tile.h / 2.0).round()).clamp((h / 2.0).round(), l::LAYOUT_H - (h / 2.0).round());
            let (to_right, to_left) = (p.x + p.w + 20.0, p.x - 20.0 - w);
            let fits = |x: f32| x >= 0.0 && x <= l::LAYOUT_W - w;
            let (first, other) = if c.right { (to_left, to_right) } else { (to_right, to_left) };
            let at = if fits(first) || !fits(other) { first } else { other };
            (clamp_x(at), centre - h / 2.0, (if at == to_left { 8.0 } else { -8.0 }, 0.0))
        };
        let slide = if c.hint_effect == "slide" { slide } else { (0.0, 0.0) };
        let (mut gx, mut gy, mut on) = (Glide::new(x), Glide::new(y), Glide::new(0.0));
        if let Some(old) = &self.label {
            (gx, gy, on) = (old.x, old.y, old.on);
            gx.go(x, now, 160.0, ease::ease_out);
            gy.go(y, now, 160.0, ease::ease_out);
        }
        if c.hint_effect == "none" {
            on.set(1.0);
        } else {
            on.go(1.0, now, 120.0, ease::ease_out);
        }
        self.label = Some(Label { text, x: gx, y: gy, w, h, slide, on, hide_at: now + c.hint_ms });
    }

    /// A paint that is no move (OK, Back) takes the balloon away (dock.js paintLabel without announce).
    pub fn hide_label(&mut self, now: f32) {
        if let Some(lb) = &mut self.label {
            lb.hide_at = now;
        }
    }

    /// Whether a transition is running (the loop then draws every frame).
    pub fn animating(&self, dock: &Dock, now: f32) -> bool {
        let entrance = self.open_at.is_some_and(|t| now < t + ENTER_MS);
        let spinner = self.open_at.is_some() && dock.state == ListState::Loading;
        let toast = self.toast.as_ref().is_some_and(|t| t.busy || t.shown.moving(now) || t.hide_at.is_some());
        let label = self.label.as_ref().is_some_and(|l| l.on.target() > 0.0 || l.on.moving(now) || l.x.moving(now));
        let glides = [&self.scroll, &self.note_on, &self.sub_on];
        entrance
            || spinner
            || toast
            || label
            || glides.iter().any(|g| g.moving(now))
            || self.mags.iter().chain(&self.foot_mags).chain(&self.sub_mags).any(|m| m.moving(now))
    }

    pub fn tick(&mut self, now: f32) {
        if let Some(t) = &mut self.toast {
            if t.hide_at.is_some_and(|h| now >= h) {
                t.hide_at = None;
                t.shown.go(0.0, now, TOAST_MS, ease::ease_out);
            }
            if t.shown.target() == 0.0 && !t.shown.moving(now) {
                self.toast = None;
            }
        }
        let none = self.cfg.hint_effect == "none";
        if let Some(lb) = &mut self.label {
            if now >= lb.hide_at && lb.on.target() > 0.0 {
                if none {
                    lb.on.set(0.0);
                } else {
                    lb.on.go(0.0, now, 120.0, ease::ease_out);
                }
            }
        }
    }

    // ------------------------------------------------------------------- the dock ---

    fn letter(&mut self, app: &App) {
        if self.letters.contains_key(&app.id) {
            return;
        }
        let s = l::ICON_BAKE;
        let c = apps::letter_colour(app);
        let mut img = paint::rounded(s, s, l::ICON_RADIUS * s as f32 / l::ICON, [c[0], c[1], c[2], 255]);
        let px = 40.0 * s as f32 / l::ICON;
        let face = &self.fonts.faces[W700];
        let line = face.line(&apps::letter(app), px);
        let ox = ((s as f32 - line.advance) / 2.0 - line.left as f32).round() as i32;
        let oy = (face.baseline_in(px, s as f32) - line.baseline as f32).round() as i32;
        for y in 0..line.img.h {
            for x in 0..line.img.w {
                let (tx, ty) = (ox + x, oy + y);
                if tx >= 0 && ty >= 0 && tx < s && ty < s {
                    let keep = img.get(tx, ty)[3];
                    img.over(tx, ty, WHITE, line.img.get(x, y)[3] as f32 / 255.0);
                    let mut p = img.get(tx, ty);
                    p[3] = keep;
                    img.set(tx, ty, p);
                }
            }
        }
        let t = tex(self.ren, &img);
        self.letters.insert(app.id.clone(), t);
    }

    /// One frame of the dock: `clock` and `date` are the bands' texts, `note` the placeholder's words.
    pub fn draw_dock(&mut self, dock: &Dock, now: f32, clock: &str, date: &str, note: &str) {
        let p = self.panel(dock);
        if self.open_at.is_some() {
            let (tf, alpha) = self.entrance(&p, now);
            self.tf = tf;
            self.draw_panel(dock, &p, alpha, now, clock, date);
            self.tf = NO_TF;
            self.clip(None);
            self.draw_sub(dock, &p, now);
            self.draw_label(now);
        }
        self.draw_note(&p, note, now);
    }

    /// The clock or the date band: centred, cut at the panel's width (overflow: hidden).
    fn band(&mut self, s: &str, scale: f32, accent: bool, top: f32, p: &Panel, (size, line): (f32, f32), alpha: f32) {
        if scale <= 0.0 {
            return;
        }
        let (px, lh) = (size * scale, line * scale);
        let weight = if self.cfg.bold { W700 } else { W400 };
        let x = p.x + p.content_x;
        self.clip(Some(rect(x, top, p.content_w, lh)));
        let w = self.measure(s, px, weight);
        let start = if w <= p.content_w { x + (p.content_w - w) / 2.0 } else { x };
        let colour = if accent { self.cfg.pal.accent } else { self.cfg.pal.text };
        let base = top + self.baseline(px, weight, lh);
        self.put(s, px, weight, start, base, colour, alpha);
    }

    fn draw_panel(&mut self, dock: &Dock, p: &Panel, alpha: f32, now: f32, clock: &str, date: &str) {
        let pal = self.cfg.pal;
        let (px, py, cx) = (p.x, p.y, p.x + p.content_x);
        self.background(rect(px, py, p.w, p.h), None, alpha);
        let (cs, ds, ca, da) = (self.cfg.clock, self.cfg.date, self.cfg.clock_accent, self.cfg.date_accent);
        self.band(clock, cs, ca, py + p.clock_y, p, (l::CLOCK_SIZE, l::CLOCK_LINE), alpha);
        self.band(date, ds, da, py + p.date_y, p, (l::DATE_SIZE, l::DATE_LINE), alpha);
        let inner = rect(px + 1.0, py + 1.0, p.w - 2.0, p.h - 2.0);
        self.clip(Some(inner));
        for y in p.hairlines() {
            let line = rect(cx + l::HAIRLINE_INSET, py + y, p.content_w - 2.0 * l::HAIRLINE_INSET, 1.0);
            self.fill(line, pal.line, alpha);
        }
        // The grid, clipped to its rows and scrolled. While the submenu is open its column has the
        // focus; the button that opened it keeps the fill as a mark.
        let gy = py + p.grid_y;
        self.clip(Some(rect(cx, gy, p.content_w, p.grid_h)));
        let spot = dock.current();
        let keys = dock.sub.is_none();
        if dock.ready() {
            let scroll = self.scroll.at(now, ease::ease_out);
            for (i, app) in dock.apps.iter().enumerate() {
                let (tx, ty) = p.tile_at(i);
                let tile = rect(cx + tx, gy + ty - scroll, p.tile, p.tile);
                if tile.y + p.tile < gy || tile.y > gy + p.grid_h {
                    continue;
                }
                let focused = keys && spot == Spot::App(i);
                if focused {
                    self.rrect(tile, l::TILE_RADIUS, 0.0, pal.hover, alpha);
                }
                let size = l::ICON * self.mags.get(i).map_or(1.0, |m| m.at(now, ease::out_quart));
                let dst = rect(tile.x + (p.tile - size) / 2.0, tile.y + (p.tile - size) / 2.0, size, size);
                if !self.icons.contains_key(&app.id) {
                    self.letter(app);
                }
                let icon = self.icons.get(&app.id).or_else(|| self.letters.get(&app.id)).expect("an icon or a letter");
                self.draw(icon, dst, WHITE, alpha);
                if focused {
                    self.rrect(tile, l::TILE_RADIUS, l::RING, pal.focus, alpha);
                }
            }
        } else {
            let dst = rect(cx + (p.tile - 40.0) / 2.0, gy + (p.tile - 40.0) / 2.0, 40.0, 40.0);
            match dock.state {
                ListState::Loading => self.spinner(dst, pal.track, pal.accent, alpha, now, true),
                ListState::Failed => self.spinner(dst, DANGER, DANGER, alpha, now, false),
                _ => self.spinner(dst, pal.track, pal.track, alpha, now, false),
            }
        }
        // The foot: the buttons at the right edge, never scrolled.
        self.clip(Some(inner));
        for pos in 0..p.look.buttons {
            let b = rect(px + p.foot_button_x(pos), py + p.foot_y, p.half, p.half);
            let on = spot == Spot::Foot(pos);
            let scale = self.foot_mags.get(pos).map_or(1.0, |m| m.at(now, ease::out_quart));
            if on && !keys {
                self.rrect(b, l::FOOT_RADIUS, 0.0, pal.hover, alpha);
            }
            self.button(b, dock.foot_cmd(pos).icon, on && keys, scale, alpha);
        }
    }

    /// A small button of the foot or the submenu: the focus fill, the glyph, the ring.
    fn button(&mut self, b: FRect, icon: &'static str, focused: bool, scale: f32, alpha: f32) {
        let pal = self.cfg.pal;
        if focused {
            self.rrect(b, l::FOOT_RADIUS, 0.0, pal.hover, alpha);
        }
        let size = l::GLYPH * scale;
        let g = rect(b.x + (b.w - size) / 2.0, b.y + (b.h - size) / 2.0, size, size);
        self.glyph(icon, g, if focused { pal.hot } else { pal.dim }, alpha);
        if focused {
            self.rrect(b, l::FOOT_RADIUS, l::RING, pal.focus, alpha);
        }
    }

    /// The submenu column (app.css .dock__sub): fades and slides in over 140ms.
    fn draw_sub(&mut self, dock: &Dock, p: &Panel, now: f32) {
        let on = self.sub_on.at(now, ease::ease_out);
        if on <= 0.0 {
            return;
        }
        let (b, _) = self.sub_box(dock, p);
        let b = rect(b.x + if self.cfg.right { 8.0 } else { -8.0 } * (1.0 - on), b.y, b.w, b.h);
        self.background(b, None, on);
        for (i, id) in dock.sub_items.iter().enumerate() {
            let r = rect(b.x + 1.0 + l::PAD, b.y + 1.0 + l::PAD + i as f32 * (p.half + l::GAP), p.half, p.half);
            let scale = self.sub_mags.get(i).map_or(1.0, |m| m.at(now, ease::out_quart));
            self.button(r, cmd(id).icon, dock.sub == Some(i), scale, on);
        }
    }

    /// The balloon with a name (app.css .dock__label and its five styles).
    fn draw_label(&mut self, now: f32) {
        let Some(lb) = &self.label else { return };
        let on = lb.on.at(now, ease::ease_out);
        if on <= 0.0 {
            return;
        }
        let (text, w, h) = (lb.text.clone(), lb.w, lb.h);
        let x = lb.x.at(now, ease::ease_out) + lb.slide.0 * (1.0 - on);
        let y = lb.y.at(now, ease::ease_out) + lb.slide.1 * (1.0 - on);
        let c = self.cfg.clone();
        let pal = c.pal;
        let s = if c.hint_effect == "pop" { 0.85 + 0.15 * on } else { 1.0 };
        self.tf = [0.0, 0.0, s, x + w / 2.0, y + h / 2.0];
        let r = rect(x, y, w, h);
        let solid = c.hint_style == "solid";
        let (bg, border) = match c.hint_style {
            "soft" => (Some(pal.hint_soft), None),
            "solid" => (Some(pal.accent), Some(pal.accent)),
            "text" => (None, None),
            _ => (Some(pal.toast), Some(pal.line)),
        };
        if let Some(bg) = bg {
            self.rrect(r, h / 2.0, 0.0, bg, on);
        }
        if c.hint_border && !solid {
            self.rrect(r, h / 2.0, 2.0, pal.accent, on);
        } else if let Some(b) = border {
            self.rrect(r, h / 2.0, 1.0, b, on);
        }
        let colour = if solid {
            WHITE
        } else if c.hint_text {
            pal.accent
        } else {
            pal.text
        };
        let (px, padx) = if c.hint_style == "compact" { (22.0, 18.0) } else { (28.0, 28.0) };
        let weight = if c.hint_style == "text" { W700 } else { W400 };
        let base = y + (h - px * 1.3) / 2.0 + self.baseline(px, weight, px * 1.3);
        if c.hint_style == "text" {
            // text-shadow: a halo so bare letters read over any picture.
            let halo = if pal.dark { [0, 0, 0, 150] } else { [255, 255, 255, 170] };
            for (dx, dy) in [(-1.5, 0.0), (1.5, 0.0), (0.0, -1.0), (0.0, 2.0)] {
                self.put(&text, px, weight, x + 1.0 + padx + dx, base + dy, halo, on);
            }
        }
        self.put(&text, px, weight, x + 1.0 + padx, base, colour, on);
        self.tf = NO_TF;
    }

    /// The words beside the placeholder (#dockNote): 20px beside the panel, level with the grid.
    fn draw_note(&mut self, p: &Panel, text: &str, now: f32) {
        let on = self.note_on.at(now, ease::ease_out);
        if on <= 0.0 || text.is_empty() {
            return;
        }
        let (px, lh) = (25.0, 25.0 * 1.3);
        let lines = self.wrap(text, px, W400, 560.0 - 2.0 * 28.0 - 2.0);
        let w = (lines.iter().map(|s| self.measure(s, px, W400)).fold(0.0, f32::max) + 2.0 * 28.0 + 2.0).ceil();
        let h = (lines.len() as f32 * lh + 2.0 * 14.0 + 2.0).round();
        let x = if p.look.right { p.x - 20.0 - w + 8.0 * (1.0 - on) } else { p.x + p.w + 20.0 - 8.0 * (1.0 - on) };
        let y = (p.y + p.grid_y + (p.grid_h / 2.0).round() - h / 2.0).round();
        self.balloon(rect(x, y, w, h), 18.0, on);
        let base = self.baseline(px, W400, lh);
        for (i, s) in lines.iter().enumerate() {
            self.put(s, px, W400, x + 1.0 + 28.0, y + 1.0 + 14.0 + i as f32 * lh + base, self.cfg.pal.dim, on);
        }
    }

    /// The toast's and the note's box: --toast-bg with a 1px --line border.
    fn balloon(&mut self, r: FRect, radius: f32, alpha: f32) {
        let pal = self.cfg.pal;
        self.rrect(r, radius, 0.0, pal.toast, alpha);
        self.rrect(r, radius, 1.0, pal.line, alpha);
    }

    /// The balloon at the top or the bottom of the screen (#toast), with the spinner when busy.
    pub fn draw_toast(&mut self, now: f32) {
        let Some(t) = &self.toast else { return };
        let shown = t.shown.at(now, ease::ease_out);
        if shown <= 0.0 {
            return;
        }
        let (busy, text) = (t.busy, t.text.clone());
        let (px, lh) = (28.0f32, 28.0f32 * 1.3);
        let lead = if busy { 26.0 + 16.0 } else { 0.0 };
        let w = (self.measure(&text, px, W400) + lead + 2.0 * 34.0 + 2.0).ceil();
        let h = (lh + 2.0 * 18.0 + 2.0).round();
        let x = match self.cfg.toast_align {
            "left" => l::SAFE,
            "right" => l::LAYOUT_W - l::SAFE - w,
            _ => ((l::LAYOUT_W - w) / 2.0).round(),
        };
        let y = if self.cfg.toast_top {
            l::SAFE - 20.0 * (1.0 - shown)
        } else {
            l::LAYOUT_H - l::SAFE - h + 20.0 * (1.0 - shown)
        };
        self.balloon(rect(x, y, w, h), h / 2.0, shown);
        let pal = self.cfg.pal;
        let base = y + 1.0 + 18.0 + self.baseline(px, W400, lh);
        let mut pen = x + 1.0 + 34.0;
        if busy {
            // inline-block, 26px, its bottom 4px under the baseline (margin-bottom: -4px)
            self.spinner(rect(pen, base + 4.0 - 26.0, 26.0, 26.0), pal.track, pal.accent, shown, now, true);
            pen += lead;
        }
        self.put(&text, px, W400, pen, base, pal.text, shown);
    }

    /// The confirmation over everything (app.css .dialog): a scrim, a box of 860px, Cancel and a red
    /// Confirm; it comes in over 160ms.
    pub fn draw_dialog(&mut self, d: &Dialog, now: f32) {
        let pal = self.cfg.pal;
        let k = ((now - d.opened) / 160.0).clamp(0.0, 1.0);
        self.fill(rect(0.0, 0.0, l::LAYOUT_W, l::LAYOUT_H), pal.scrim, k);
        let (bw, px, lh) = (860.0, 38.0, 38.0 * 1.3);
        let lines = self.wrap(&d.text, px, W400, bw - 120.0 - 2.0);
        let (bpx, bh) = (30.0, (30.0f32 * 1.3 + 48.0).round());
        let cancel = t("dialog.cancel");
        let cw = (self.measure(&cancel, bpx, W400) + 80.0).max(260.0).ceil();
        let fw = (self.measure(&d.confirm, bpx, W400) + 80.0).max(260.0).ceil();
        let h = (57.0 + lines.len() as f32 * lh + 44.0 + bh + 45.0f32).round();
        let (x, y) = (((l::LAYOUT_W - bw) / 2.0).round(), ((l::LAYOUT_H - h) / 2.0).round());
        self.tf = [0.0, 0.0, 0.96 + 0.04 * ease::ease_out(k), x + bw / 2.0, y + h / 2.0];
        self.dialog_box(rect(x, y, bw, h), k);
        let base = self.baseline(px, W400, lh);
        for (i, s) in lines.iter().enumerate() {
            let w = self.measure(s, px, W400);
            self.put(s, px, W400, x + (bw - w) / 2.0, y + 57.0 + i as f32 * lh + base, pal.text, k);
        }
        let by = y + 57.0 + lines.len() as f32 * lh + 44.0;
        let mut bx = x + (bw - cw - 24.0 - fw) / 2.0;
        let bb = self.baseline(bpx, W400, 30.0 * 1.3);
        let mut btns = [rect(0.0, 0.0, 0.0, 0.0); 2];
        for (i, (label, w)) in [(cancel.as_str(), cw), (d.confirm.as_str(), fw)].into_iter().enumerate() {
            let b = rect(bx, by, w, bh);
            let (bg, fg, ring) =
                if i == 0 { (pal.hover, pal.text, pal.focus) } else { (pal.danger_bg, pal.danger_text, DANGER) };
            self.rrect(b, 14.0, 0.0, bg, k);
            let tw = self.measure(label, bpx, W400);
            self.put(label, bpx, W400, bx + (w - tw) / 2.0, by + 24.0 + bb, fg, k);
            if (i == 1) == d.on_confirm {
                self.rrect(b, 14.0, 3.0, ring, k);
            }
            btns[i] = b;
            bx += w + 24.0;
        }
        self.tf = NO_TF;
        self.dialog_btns = Some(btns);
    }

    /// The dialog's button under the pointer: Some(false) Cancel, Some(true) Confirm.
    pub fn dialog_hit(&self, x: f32, y: f32) -> Option<bool> {
        let inside = |r: &FRect| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
        self.dialog_btns?.iter().position(inside).map(|i| i == 1)
    }
}

/// The simulator's stand-in for the picture under the dock: warm glows over diagonal bands, as the
/// web dock paints its backdrop in a desktop browser (app.css html[data-platform="browser"]).
pub fn backdrop() -> Rgba {
    let (w, h) = (480, 270);
    let mut img = Rgba::new(w, h);
    let glows: [(f32, f32, [u8; 3], f32, f32); 3] = [
        (0.26, 0.32, [255, 148, 42], 0.38, 0.46),
        (0.68, 0.72, [214, 74, 46], 0.32, 0.44),
        (0.84, 0.14, [247, 196, 122], 0.22, 0.38),
    ];
    let diag = ((w * w + h * h) as f32).sqrt() / std::f32::consts::SQRT_2;
    for y in 0..h {
        for x in 0..w {
            let band = (((x + y) as f32 * 1920.0 / w as f32 / std::f32::consts::SQRT_2) / 40.0) as i32 % 2 == 0;
            img.set(x, y, if band { [0x24, 0x1a, 0x13, 255] } else { [0x17, 0x10, 0x0b, 255] });
            for (gx, gy, c, a, r) in glows.iter().rev() {
                let d = ((x as f32 - gx * w as f32).powi(2) + (y as f32 - gy * h as f32).powi(2)).sqrt() / diag;
                img.over(x, y, [c[0], c[1], c[2], 255], a * (1.0 - d / r).clamp(0.0, 1.0));
            }
        }
    }
    img
}
