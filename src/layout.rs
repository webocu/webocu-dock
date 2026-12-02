//! Where everything of the dock stands, in the 1920×1080 layout, out of the web dock's CSS
//! (webocu-dock source/css/app.css) and dock.js (placePanel, fitPanel).

pub const LAYOUT_W: f32 = 1920.0;
pub const LAYOUT_H: f32 = 1080.0;

pub const PAD: f32 = 16.0; // --dock-pad
pub const BORDER: f32 = 1.0;
pub const RADIUS: f32 = 18.0; // --radius
pub const TILE: f32 = 112.0; // --tile
pub const GAP: f32 = 12.0; // --tile-gap
pub const ICON: f32 = 80.0; // --icon
pub const ICON_RADIUS: f32 = 18.0;
pub const TILE_RADIUS: f32 = 20.0;
pub const RING: f32 = 3.0;
pub const FOOT_RADIUS: f32 = 14.0;
pub const GLYPH: f32 = 28.0;
pub const CLOCK_SIZE: f32 = 34.0;
pub const CLOCK_LINE: f32 = 40.0;
pub const DATE_SIZE: f32 = 20.0;
pub const DATE_LINE: f32 = 24.0;
pub const HAIRLINE_INSET: f32 = 8.0;
pub const SAFE: f32 = 60.0; // --safe
pub const MAG_RADIUS: f32 = 2.5;
/// Icons and letters are baked at the largest size they are drawn at.
pub const ICON_BAKE: i32 = 104; // 80 * 1.3, the "large" magnification

/// What shapes the panel: the settings and the length of the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub cols: usize,
    /// Rows on screen (visible_rows).
    pub rows: usize,
    /// The scale of the clock and the date bands (0.8..1.25); 0 when the band is off.
    pub clock: f32,
    pub date: f32,
    pub right: bool,
    pub offset_x: f32,
    pub offset_y: f32,
    /// Buttons in the foot.
    pub buttons: usize,
}

impl Default for Look {
    fn default() -> Look {
        Look { cols: 1, rows: 6, clock: 1.0, date: 1.0, right: false, offset_x: 0.0, offset_y: 0.0, buttons: 2 }
    }
}

/// The panel and its bands; offsets are from the panel's outer top-left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Panel {
    pub look: Look,
    /// The tile, smaller than 112 only when the panel would not fit the screen (fitPanel).
    pub tile: f32,
    pub half: f32,
    pub w: f32,
    pub h: f32,
    pub x: f32,
    pub y: f32,
    pub content_x: f32,
    pub content_w: f32,
    pub clock_y: f32,
    pub grid_y: f32,
    pub grid_h: f32,
    pub foot_y: f32,
    pub date_y: f32,
}

impl Panel {
    pub fn new(look: Look) -> Panel {
        let p = Panel::with_tile(look, TILE);
        // Too tall (seven rows with large bands): the tiles give up what is over, shared out over the
        // rows and the foot; the icons keep their 80px.
        let over = p.h - LAYOUT_H;
        if over > 0.0 {
            return Panel::with_tile(look, TILE - (over / (look.rows as f32 + 1.0)).ceil());
        }
        p
    }

    fn with_tile(look: Look, tile: f32) -> Panel {
        let (c, r) = (look.cols.max(1) as f32, look.rows.max(1) as f32);
        let half = (tile - GAP) / 2.0;
        let content_w = c * tile + (c - 1.0) * GAP;
        let grid_h = r * tile + (r - 1.0) * GAP;
        let inset = BORDER + PAD;
        let clock_y = inset;
        let grid_y = clock_y + if look.clock > 0.0 { CLOCK_LINE * look.clock + 2.0 * GAP } else { 0.0 };
        let foot_y = grid_y + grid_h + 2.0 * GAP;
        let date_y = foot_y + half + 2.0 * GAP;
        let h = if look.date > 0.0 { date_y + DATE_LINE * look.date } else { foot_y + half } + inset;
        let w = content_w + 2.0 * inset;
        // Centred on the height, moved by the vertical offset as far as the screen allows.
        let room = ((LAYOUT_H - h) / 2.0).floor().max(0.0);
        let y = ((LAYOUT_H - h) / 2.0).max(0.0).floor() + look.offset_y.clamp(-room, room);
        let x = if look.right { LAYOUT_W - look.offset_x - w } else { look.offset_x };
        Panel { look, tile, half, w, h, x, y, content_x: inset, content_w, clock_y, grid_y, grid_h, foot_y, date_y }
    }

    /// Top-left of tile `i` inside the scrolled grid (before the scroll).
    pub fn tile_at(&self, i: usize) -> (f32, f32) {
        let cols = self.look.cols.max(1);
        let (col, row) = ((i % cols) as f32, (i / cols) as f32);
        (col * (self.tile + GAP), row * (self.tile + GAP))
    }

    /// The x of foot button `pos` (they stand at the right edge, left to right), from the panel.
    pub fn foot_button_x(&self, pos: usize) -> f32 {
        let n = self.look.buttons;
        let right = self.content_x + self.content_w;
        right - (n - pos) as f32 * self.half - (n - pos - 1) as f32 * GAP
    }

    /// The 1px hairlines: under the clock, over the foot, over the date.
    pub fn hairlines(&self) -> Vec<f32> {
        let mut out = vec![self.foot_y - GAP - 1.0];
        if self.look.clock > 0.0 {
            out.push(self.clock_y + CLOCK_LINE * self.look.clock + GAP);
        }
        if self.look.date > 0.0 {
            out.push(self.date_y - GAP - 1.0);
        }
        out
    }

    /// The most the grid can scroll for `count` tiles.
    pub fn scroll_max(&self, count: usize) -> f32 {
        let rows = count.div_ceil(self.look.cols.max(1)).max(1) as f32;
        let all = rows * self.tile + (rows - 1.0) * GAP;
        (all - self.grid_h).max(0.0)
    }
}

/// The rows the panel shows: as many as the list has, at most `max_rows`; one for a placeholder.
pub fn visible_rows(count: usize, cols: usize, max_rows: usize, ready: bool) -> usize {
    if !ready {
        return 1;
    }
    count.div_ceil(cols.max(1)).clamp(1, max_rows.max(1))
}

/// The scale of an icon `d` tile steps from the centre of the swell (dock.js paintMagnify): the most
/// at the centre, a cosine down to 1 at MAG_RADIUS, held to the room the tile leaves.
pub fn magnify(d: f32, tile_w: f32, inner_w: f32, most: f32) -> f32 {
    if d >= MAG_RADIUS || inner_w <= 0.0 || most <= 1.0 {
        return 1.0;
    }
    let room = (tile_w - 2.0 * RING - 2.0) / inner_w;
    let top = most.min(room).max(1.0);
    let s = 1.0 + (top - 1.0) * (1.0 + (std::f32::consts::PI * d / MAG_RADIUS).cos()) / 2.0;
    (s * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_column_six_rows_matches_the_web_dock() {
        let p = Panel::new(Look::default());
        assert_eq!((p.w, p.h), (146.0, 952.0));
        assert_eq!((p.x, p.y), (0.0, 64.0));
        assert_eq!(p.content_x, 17.0);
        assert_eq!(p.grid_y, 81.0);
        assert_eq!(p.tile_at(1), (0.0, 124.0));
        assert_eq!(p.foot_y, 837.0);
        assert_eq!(p.date_y, 911.0);
        assert_eq!(p.hairlines(), [824.0, 69.0, 898.0]);
        // Home and Settings fill the column: 50 + 12 + 50.
        assert_eq!(p.foot_button_x(0), 17.0);
        assert_eq!(p.foot_button_x(1), 79.0);
    }

    #[test]
    fn side_offsets_and_bands() {
        let look = Look { right: true, offset_x: 40.0, offset_y: 500.0, clock: 0.0, ..Look::default() };
        let p = Panel::new(look);
        assert_eq!(p.x, 1920.0 - 40.0 - 146.0);
        assert_eq!(p.grid_y, 17.0, "no clock band: the grid starts at the padding");
        assert_eq!(p.h, 952.0 - 64.0);
        assert_eq!(p.y + p.h, 1080.0, "the shift stops at the screen's edge");
        assert_eq!(p.hairlines().len(), 2);
        let wide = Panel::new(Look { cols: 3, buttons: 4, ..Look::default() });
        assert_eq!(wide.w, 3.0 * 112.0 + 2.0 * 12.0 + 34.0);
        assert_eq!(wide.foot_button_x(3), wide.content_x + wide.content_w - 50.0);
    }

    #[test]
    fn a_panel_too_tall_shrinks_its_tiles() {
        let p = Panel::new(Look { rows: 7, clock: 1.25, date: 1.25, ..Look::default() });
        assert!(p.tile < TILE && p.h <= LAYOUT_H + 1.0, "tile {} height {}", p.tile, p.h);
        assert_eq!(Panel::new(Look { rows: 7, ..Look::default() }).tile, TILE, "7 rows at M fit (1076)");
    }

    #[test]
    fn short_lists_make_short_panels() {
        assert_eq!(visible_rows(3, 1, 6, true), 3);
        assert_eq!(visible_rows(30, 1, 6, true), 6);
        assert_eq!(visible_rows(0, 1, 6, false), 1);
        assert_eq!(visible_rows(5, 2, 6, true), 3);
        assert_eq!(Panel::new(Look::default()).scroll_max(8), 2.0 * 124.0);
        assert_eq!(Panel::new(Look::default()).scroll_max(4), 0.0);
    }

    #[test]
    fn magnification_curve() {
        assert_eq!(magnify(0.0, TILE, ICON, 1.22), 1.22);
        assert_eq!(magnify(1.0, TILE, ICON, 1.22), 1.144);
        assert_eq!(magnify(2.0, TILE, ICON, 1.22), 1.021);
        assert_eq!(magnify(2.5, TILE, ICON, 1.22), 1.0);
        assert_eq!(magnify(0.0, TILE, ICON, 1.3), 1.3, "large: all the room the tile has");
        // The foot's 28px glyph in a 50px button: room 1.5, so the same 1.22.
        assert_eq!(magnify(0.0, 50.0, GLYPH, 1.22), 1.22);
    }
}
