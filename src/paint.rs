//! Pixels made on the CPU once and uploaded as textures: PNG decoding, resizing, the rounded shapes
//! of the web dock's CSS (anti-aliased with a signed distance), the panel's background.
//! Pixels are straight (not premultiplied) RGBA, which is what SDL's blend mode expects.

#[derive(Clone, Debug, Default)]
pub struct Rgba {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
}

pub type Colour = [u8; 4];

impl Rgba {
    pub fn new(w: i32, h: i32) -> Rgba {
        Rgba { w, h, px: vec![0; (w.max(0) * h.max(0) * 4) as usize] }
    }

    fn at(&self, x: i32, y: i32) -> usize {
        ((y * self.w + x) * 4) as usize
    }

    pub fn get(&self, x: i32, y: i32) -> Colour {
        let i = self.at(x, y);
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }

    pub fn set(&mut self, x: i32, y: i32, c: Colour) {
        let i = self.at(x, y);
        self.px[i..i + 4].copy_from_slice(&c);
    }

    /// Paints `c` with extra `cover` (0..1) over the pixel, Porter-Duff "over" on straight alpha.
    pub fn over(&mut self, x: i32, y: i32, c: Colour, cover: f32) {
        let sa = c[3] as f32 / 255.0 * cover.clamp(0.0, 1.0);
        if sa <= 0.0 {
            return;
        }
        let d = self.get(x, y);
        let da = d[3] as f32 / 255.0;
        let oa = sa + da * (1.0 - sa);
        let mut out = [0u8; 4];
        for k in 0..3 {
            let v = (c[k] as f32 * sa + d[k] as f32 * da * (1.0 - sa)) / oa;
            out[k] = v.round().clamp(0.0, 255.0) as u8;
        }
        out[3] = (oa * 255.0).round() as u8;
        self.set(x, y, out);
    }

    /// Multiplies every alpha by `f(x, y)`.
    pub fn mask(&mut self, f: impl Fn(f32, f32) -> f32) {
        for y in 0..self.h {
            for x in 0..self.w {
                let i = self.at(x, y) + 3;
                let m = f(x as f32 + 0.5, y as f32 + 0.5).clamp(0.0, 1.0);
                self.px[i] = (self.px[i] as f32 * m).round() as u8;
            }
        }
    }
}

/// A PNG of any colour type, as 8-bit RGBA.
pub fn decode_png(bytes: &[u8]) -> Result<Rgba, String> {
    let mut dec = png::Decoder::new(bytes);
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (w, h) = (info.width as i32, info.height as i32);
    if w <= 0 || h <= 0 || w > 4096 || h > 4096 {
        return Err(format!("unusable size {w}x{h}"));
    }
    let src = &buf[..info.buffer_size()];
    let mut out = Rgba::new(w, h);
    let n = (w * h) as usize;
    use png::ColorType as C;
    for i in 0..n {
        let c = match info.color_type {
            C::Rgba => [src[i * 4], src[i * 4 + 1], src[i * 4 + 2], src[i * 4 + 3]],
            C::Rgb => [src[i * 3], src[i * 3 + 1], src[i * 3 + 2], 255],
            C::GrayscaleAlpha => [src[i * 2], src[i * 2], src[i * 2], src[i * 2 + 1]],
            C::Grayscale => [src[i], src[i], src[i], 255],
            C::Indexed => return Err("palette left after expand".into()),
        };
        out.px[i * 4..i * 4 + 4].copy_from_slice(&c);
    }
    Ok(out)
}

/// Writes RGBA pixels as a PNG (screenshots).
pub fn encode_png(img: &Rgba) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.w as u32, img.h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&img.px).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// Resizes to `w`×`h`: an area average when shrinking, bilinear when growing, both on premultiplied
/// colour so transparent edges do not darken.
pub fn resize(src: &Rgba, w: i32, h: i32) -> Rgba {
    let mut out = Rgba::new(w, h);
    if src.w <= 0 || src.h <= 0 || w <= 0 || h <= 0 {
        return out;
    }
    let sx = src.w as f32 / w as f32;
    let sy = src.h as f32 / h as f32;
    let pre = |c: Colour| {
        let a = c[3] as f32 / 255.0;
        [c[0] as f32 * a, c[1] as f32 * a, c[2] as f32 * a, c[3] as f32]
    };
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0f32; 4];
            let mut total = 0f32;
            if sx > 1.0 || sy > 1.0 {
                let (x0, x1) = (x as f32 * sx, (x + 1) as f32 * sx);
                let (y0, y1) = (y as f32 * sy, (y + 1) as f32 * sy);
                let mut yy = y0.floor() as i32;
                while (yy as f32) < y1 && yy < src.h {
                    let wy = (y1.min(yy as f32 + 1.0) - y0.max(yy as f32)).max(0.0);
                    let mut xx = x0.floor() as i32;
                    while (xx as f32) < x1 && xx < src.w {
                        let wx = (x1.min(xx as f32 + 1.0) - x0.max(xx as f32)).max(0.0);
                        let p = pre(src.get(xx, yy));
                        for k in 0..4 {
                            acc[k] += p[k] * wx * wy;
                        }
                        total += wx * wy;
                        xx += 1;
                    }
                    yy += 1;
                }
            } else {
                let fx = ((x as f32 + 0.5) * sx - 0.5).max(0.0);
                let fy = ((y as f32 + 0.5) * sy - 0.5).max(0.0);
                let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
                let (tx, ty) = (fx - ix as f32, fy - iy as f32);
                for (dx, dy, wgt) in
                    [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)]
                {
                    let p = pre(src.get((ix + dx).min(src.w - 1), (iy + dy).min(src.h - 1)));
                    for k in 0..4 {
                        acc[k] += p[k] * wgt;
                    }
                    total += wgt;
                }
            }
            if total > 0.0 {
                let a = acc[3] / total;
                let mut c = [0u8; 4];
                if a > 0.0 {
                    for k in 0..3 {
                        c[k] = (acc[k] / total / (a / 255.0)).round().clamp(0.0, 255.0) as u8;
                    }
                }
                c[3] = a.round().clamp(0.0, 255.0) as u8;
                out.set(x, y, c);
            }
        }
    }
    out
}

/// The image inside a `size`×`size` box, whole and centred (CSS object-fit: contain).
pub fn contain(src: &Rgba, size: i32) -> Rgba {
    let mut out = Rgba::new(size, size);
    if src.w <= 0 || src.h <= 0 {
        return out;
    }
    let scale = (size as f32 / src.w as f32).min(size as f32 / src.h as f32);
    let w = ((src.w as f32 * scale).round() as i32).clamp(1, size);
    let h = ((src.h as f32 * scale).round() as i32).clamp(1, size);
    let small = resize(src, w, h);
    let (ox, oy) = ((size - w) / 2, (size - h) / 2);
    for y in 0..h {
        for x in 0..w {
            out.set(ox + x, oy + y, small.get(x, y));
        }
    }
    out
}

/// Signed distance from (`x`, `y`) to a rounded rectangle at (`l`, `t`) of `w`×`h`, corner `r`;
/// negative inside.
pub fn rr_distance(x: f32, y: f32, l: f32, t: f32, w: f32, h: f32, r: f32) -> f32 {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let (cx, cy) = (l + w / 2.0, t + h / 2.0);
    let qx = (x - cx).abs() - (w / 2.0 - r);
    let qy = (y - cy).abs() - (h / 2.0 - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

/// How much of the pixel centred at (`x`, `y`) the rounded rectangle covers.
pub fn rr_cover(x: f32, y: f32, l: f32, t: f32, w: f32, h: f32, r: f32) -> f32 {
    (0.5 - rr_distance(x, y, l, t, w, h, r)).clamp(0.0, 1.0)
}

/// A filled rounded rectangle `w`×`h`.
pub fn rounded(w: i32, h: i32, r: f32, fill: Colour) -> Rgba {
    let mut img = Rgba::new(w, h);
    for y in 0..h {
        for x in 0..w {
            img.set(x, y, fill);
        }
    }
    let (fw, fh) = (w as f32, h as f32);
    img.mask(|x, y| rr_cover(x, y, 0.0, 0.0, fw, fh, r));
    img
}

/// A border `b` wide drawn inside the edge of a `w`×`h` rounded rectangle (CSS border on a box
/// with border-radius `r`; the inner corner is `r - b`).
pub fn ring(w: i32, h: i32, r: f32, b: f32, colour: Colour) -> Rgba {
    let mut img = Rgba::new(w, h);
    let (fw, fh) = (w as f32, h as f32);
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let outer = rr_cover(px, py, 0.0, 0.0, fw, fh, r);
            let inner = rr_cover(px, py, b, b, fw - 2.0 * b, fh - 2.0 * b, (r - b).max(0.0));
            img.over(x, y, colour, outer - inner);
        }
    }
    img
}

/// The spinner of the placeholder and the busy balloon: a circle with a `b`-wide border, the top
/// quarter (between the corner diagonals, as CSS joins border-top on a round box) in `top`.
pub fn spinner(size: i32, b: f32, track: Colour, top: Colour) -> Rgba {
    let mut img = Rgba::new(size, size);
    let s = size as f32;
    let c = s / 2.0;
    for y in 0..size {
        for x in 0..size {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = ((px - c).powi(2) + (py - c).powi(2)).sqrt();
            let cover = (0.5 - (d - c)).clamp(0.0, 1.0) - (0.5 - (d - (c - b))).clamp(0.0, 1.0);
            let colour = if (py - c) < -(px - c).abs() { top } else { track };
            img.over(x, y, colour, cover);
        }
    }
    img
}

/// A strip of a panel's background: from `x0` to `x1` (inside the 1px border), a colour and/or a
/// picture stretched over it at `alpha` (CSS background-size: 100% 100%).
pub struct Layer<'a> {
    pub x0: i32,
    pub x1: i32,
    pub fill: Option<Colour>,
    pub pic: Option<&'a Rgba>,
    pub alpha: f32,
}

/// `top` over `bottom` (straight alpha) in integers: the inner loop of the panel bake.
#[inline]
fn over_int(bottom: Colour, top: Colour, cover: u32) -> Colour {
    let sa = top[3] as u32 * cover / 255;
    if sa == 0 {
        return bottom;
    }
    let da = bottom[3] as u32 * (255 - sa) / 255;
    let oa = sa + da;
    let mix = |k: usize| ((top[k] as u32 * sa + bottom[k] as u32 * da) / oa) as u8;
    [mix(0), mix(1), mix(2), oa as u8]
}

/// A panel's background (the dock, its submenu, the Settings window): the vertical gradient of
/// --panel-1 to --panel-2, the layers over it, the 1px --line border, inside the rounded outline.
/// The corners and the border are worked out with the distance; the inside, where nearly every
/// pixel is, in integers with the picture sampled at the nearest pixel (it is soft and faint), so a
/// 1280x760 window bakes in tens of milliseconds on the TV.
pub fn panel(w: i32, h: i32, r: f32, top: Colour, bottom: Colour, line: Colour, layers: &[Layer]) -> Rgba {
    let mut img = Rgba::new(w, h);
    let (fw, fh) = (w as f32, h as f32);
    let corner = r.ceil() as i32 + 1;
    // For each layer and column, the picture's column (nearest).
    let columns: Vec<Vec<i32>> = layers
        .iter()
        .map(|l| match l.pic {
            Some(p) => (l.x0..l.x1).map(|x| ((x - l.x0) * p.w / (l.x1 - l.x0).max(1)).min(p.w - 1)).collect(),
            None => Vec::new(),
        })
        .collect();
    for y in 0..h {
        let t = if h > 1 { y as f32 / (h - 1) as f32 } else { 0.0 };
        let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        let g = [mix(top[0], bottom[0]), mix(top[1], bottom[1]), mix(top[2], bottom[2]), mix(top[3], bottom[3])];
        // Each layer's colour under its picture on this row.
        let bases: Vec<Colour> = layers.iter().map(|l| l.fill.map_or(g, |c| over_int(g, c, 255))).collect();
        let rows: Vec<i32> = layers
            .iter()
            .map(|l| l.pic.map_or(0, |p| (((y - 1).max(0) * p.h) / (h - 2).max(1)).min(p.h - 1)))
            .collect();
        for x in 0..w {
            let near_corner = (x < corner || x >= w - corner) && (y < corner || y >= h - corner);
            let edge = x == 0 || y == 0 || x == w - 1 || y == h - 1;
            if !near_corner && !edge {
                let mut c = g;
                if let Some(li) = layers.iter().position(|l| x >= l.x0 && x < l.x1) {
                    let l = &layers[li];
                    c = bases[li];
                    if let Some(p) = l.pic {
                        let pc = p.get(columns[li][(x - l.x0) as usize], rows[li]);
                        c = over_int(c, pc, (l.alpha * 255.0) as u32);
                    }
                }
                img.set(x, y, c);
                continue;
            }
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let outer = rr_cover(px, py, 0.0, 0.0, fw, fh, r);
            if outer <= 0.0 {
                continue;
            }
            let inner = rr_cover(px, py, 1.0, 1.0, fw - 2.0, fh - 2.0, (r - 1.0).max(0.0));
            img.set(x, y, g);
            if inner > 0.0 {
                for (li, l) in layers.iter().enumerate().filter(|(_, l)| x >= l.x0 && x < l.x1) {
                    if let Some(c) = l.fill {
                        img.over(x, y, c, inner);
                    }
                    if let Some(p) = l.pic {
                        img.over(x, y, p.get(columns[li][(x - l.x0) as usize], rows[li]), l.alpha * inner);
                    }
                }
            }
            img.over(x, y, line, 1.0 - inner);
            let i = img.at(x, y) + 3;
            img.px[i] = (img.px[i] as f32 * outer).round() as u8;
        }
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounded_corners_are_cut() {
        let img = rounded(112, 112, 20.0, [255, 255, 255, 255]);
        assert_eq!(img.get(0, 0)[3], 0);
        assert_eq!(img.get(56, 56)[3], 255);
        assert_eq!(img.get(56, 0)[3], 255);
    }

    #[test]
    fn ring_is_hollow() {
        let img = ring(112, 112, 20.0, 3.0, [255, 255, 255, 255]);
        assert_eq!(img.get(56, 56)[3], 0);
        assert_eq!(img.get(56, 1)[3], 255);
        assert_eq!(img.get(56, 3)[3], 0);
    }

    #[test]
    fn resize_keeps_flat_colour() {
        let mut src = Rgba::new(10, 10);
        for y in 0..10 {
            for x in 0..10 {
                src.set(x, y, [200, 100, 50, 255]);
            }
        }
        for (w, h) in [(3, 3), (25, 25), (7, 13)] {
            let out = resize(&src, w, h);
            assert_eq!(out.get(w / 2, h / 2), [200, 100, 50, 255]);
        }
    }

    #[test]
    fn contain_centres() {
        let mut src = Rgba::new(20, 10);
        for y in 0..10 {
            for x in 0..20 {
                src.set(x, y, [1, 2, 3, 255]);
            }
        }
        let out = contain(&src, 98);
        assert_eq!(out.get(49, 0)[3], 0);
        assert_eq!(out.get(49, 49), [1, 2, 3, 255]);
    }

    #[test]
    fn panel_bake() {
        let mut pic = Rgba::new(4, 4);
        for y in 0..4 {
            for x in 0..4 {
                pic.set(x, y, [255, 0, 0, 255]);
            }
        }
        let layers = [Layer { x0: 1, x1: 99, fill: None, pic: Some(&pic), alpha: 0.5 }];
        let img = panel(100, 50, 18.0, [0, 0, 255, 255], [0, 0, 255, 255], [255, 255, 255, 255], &layers);
        assert_eq!(img.get(0, 0)[3], 0, "the corner is cut");
        assert_eq!(img.get(50, 0), [255, 255, 255, 255], "the border");
        let c = img.get(50, 25);
        assert!(c[0] > 120 && c[0] < 135 && c[2] > 120 && c[2] < 135 && c[3] == 255, "half red over blue: {c:?}");
    }

    #[test]
    fn png_round_trip() {
        let mut img = Rgba::new(3, 2);
        img.set(1, 1, [9, 8, 7, 6]);
        let back = decode_png(&encode_png(&img).unwrap()).unwrap();
        assert_eq!((back.w, back.h), (3, 2));
        assert_eq!(back.get(1, 1), [9, 8, 7, 6]);
    }
}
