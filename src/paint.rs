//! Shared rasterizer for the Win32 client area, shell icons, and offline layout tests.
use ab_glyph::{point, Font, FontArc, ScaleFont};
use std::path::PathBuf;
use tiny_skia::*;
pub type R = [i32; 4];
pub const BG: u32 = 0x050b0d;
pub const WHITE: u32 = 0xe7ebee;
pub const MUTED: u32 = 0xa4acb0;
pub const BLUE: u32 = 0x4caceb;
pub const GREEN: u32 = 0x55d076;
pub const LINE: u32 = 0x4c585c;
pub const DARK: u32 = 0x080e10;
pub fn contains([x, y, w, h]: R, (a, b): (i32, i32)) -> bool {
    a >= x && a < x + w && b >= y && b < y + h
}
fn color(v: u32) -> Color {
    let [_, r, g, b] = v.to_be_bytes();
    Color::from_rgba8(r, g, b, 255)
}
pub struct Art {
    fonts: [FontArc; 2],
    mouse: Pixmap,
    keyboard: Pixmap,
}
impl Art {
    pub fn load() -> Result<Self, String> {
        let fonts =
            PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into()))
                .join("Fonts");
        let load = |names: &[&str]| {
            names
                .iter()
                .find_map(|n| {
                    std::fs::read(fonts.join(n))
                        .ok()
                        .and_then(|b| FontArc::try_from_vec(b).ok())
                })
                .ok_or_else(|| "Install Consolas or Courier New to run Devices.".to_string())
        };
        let normal = load(&[
            "consola.ttf",
            "cour.ttf",
            "lucon.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        ])?;
        let bold = load(&[
            "consolab.ttf",
            "courbd.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationMono-Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
        ])
        .unwrap_or_else(|_| normal.clone());
        Ok(Self {
            fonts: [normal, bold],
            mouse: Pixmap::decode_png(include_bytes!("../assets/sc900-pro-oem.png"))
                .map_err(|e| e.to_string())?,
            keyboard: reduce(
                Pixmap::decode_png(include_bytes!("../assets/k95-platinum.png"))
                    .map_err(|e| e.to_string())?,
            ),
        })
    }
}
pub struct Canvas<'a> {
    pub p: Pixmap,
    pub s: f32,
    art: &'a Art,
}
impl<'a> Canvas<'a> {
    pub fn new(art: &'a Art, w: u32, h: u32, s: f32) -> Self {
        Self {
            art,
            p: Pixmap::new(w, h).expect("valid bitmap size"),
            s,
        }
    }
    fn tr(&self) -> Transform {
        Transform::from_scale(self.s, self.s)
    }
    pub fn fill(&mut self, [x, y, w, h]: R, c: u32) {
        if let Some(rect) = Rect::from_xywh(x as f32, y as f32, w as f32, h as f32) {
            let mut paint = Paint::default();
            paint.set_color(color(c));
            paint.anti_alias = false;
            self.p.fill_rect(rect, &paint, self.tr(), None)
        }
    }
    pub fn gradient(&mut self, [x, y, w, h]: R, a: u32, b: u32, horiz: bool) {
        let (x, y, w, h) = (x as f32, y as f32, w as f32, h as f32);
        if let Some(r) = Rect::from_xywh(x, y, w, h) {
            let g = LinearGradient::new(
                Point::from_xy(x, y),
                Point::from_xy(x + if horiz { w } else { 0. }, y + h),
                vec![
                    GradientStop::new(0., color(a)),
                    GradientStop::new(1., color(b)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            )
            .unwrap();
            self.p.fill_rect(
                r,
                &Paint {
                    shader: g,
                    anti_alias: false,
                    ..Default::default()
                },
                self.tr(),
                None,
            )
        }
    }
    pub fn border(&mut self, [x, y, w, h]: R, c: u32) {
        for r in [
            [x, y, w, 1],
            [x, y + h - 1, w, 1],
            [x, y, 1, h],
            [x + w - 1, y, 1, h],
        ] {
            self.fill(r, c)
        }
    }
    pub fn line(&mut self, points: &[(i32, i32)], width: f32, c: u32) {
        let mut pb = PathBuilder::new();
        for (i, &(x, y)) in points.iter().enumerate() {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            if i == 0 {
                pb.move_to(x, y)
            } else {
                pb.line_to(x, y)
            }
        }
        if let Some(path) = pb.finish() {
            self.stroke(&path, width, c)
        }
    }
    fn stroke(&mut self, path: &Path, width: f32, c: u32) {
        let mut paint = Paint::default();
        paint.set_color(color(c));
        self.p.stroke_path(
            path,
            &paint,
            &Stroke {
                width,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Default::default()
            },
            self.tr(),
            None,
        )
    }
    pub fn dot(&mut self, x: i32, y: i32, r: f32, c: u32) {
        let mut paint = Paint::default();
        paint.set_color(color(c));
        if let Some(path) = PathBuilder::from_circle(x as f32, y as f32, r) {
            self.p
                .fill_path(&path, &paint, FillRule::Winding, self.tr(), None)
        }
    }
    pub fn mouse(&mut self, x: i32, y: i32, scale: f32, c: u32) {
        let mut p = PathBuilder::new();
        p.move_to(-9., -5.5);
        p.cubic_to(-9., -17.5, 9., -17.5, 9., -5.5);
        p.line_to(9., 5.5);
        p.cubic_to(9., 17.5, -9., 17.5, -9., 5.5);
        p.close();
        p.move_to(0., -14.);
        p.line_to(0., -4.);
        p.move_to(-1., -9.);
        p.line_to(-1., -5.);
        p.move_to(1., -9.);
        p.line_to(1., -5.);
        let path = p
            .finish()
            .unwrap()
            .transform(Transform::from_scale(scale, scale).post_translate(x as f32, y as f32))
            .unwrap();
        self.stroke(&path, (1.8 * scale).max(1.), c);
    }
    pub fn photo(&mut self, k: bool, x: i32, y: i32) {
        let photo = if k {
            &self.art.keyboard
        } else {
            &self.art.mouse
        };
        let scale = (if k { 145. } else { 210. }) * self.s / photo.height() as f32;
        let (left, top) = (
            x as f32 * self.s - scale * photo.width() as f32 / 2.,
            y as f32 * self.s - scale * photo.height() as f32 / 2.,
        );
        let paint = PixmapPaint {
            quality: FilterQuality::Bicubic,
            ..Default::default()
        };
        self.p.draw_pixmap(
            0,
            0,
            photo.as_ref(),
            &paint,
            Transform::from_scale(scale, scale).post_translate(left, top),
            None,
        );
    }
    pub fn text(&mut self, x: i32, cy: i32, size: i32, c: u32, label: &str) {
        self.draw(x, cy, size, c, label, false)
    }
    pub fn center(&mut self, x: i32, cy: i32, size: i32, c: u32, label: &str) {
        self.draw(x, cy, size, c, label, true)
    }
    // Negative sizes request the bold face. Positions refer to the line centre.
    fn draw(&mut self, x: i32, cy: i32, size: i32, c: u32, label: &str, center: bool) {
        let font = &self.art.fonts[(size < 0) as usize];
        let em = size.abs() as f32 * self.s;
        let scaled = font.as_scaled(font.pt_to_px_scale(em * 0.75).unwrap_or(em.into()));
        let advance = scaled.h_advance(font.glyph_id('M'));
        let mut left = x as f32 * self.s
            - if center {
                advance * label.chars().count() as f32 / 2.
            } else {
                0.
            };
        let base = (cy as f32 * self.s + (scaled.ascent() + scaled.descent()) / 2.).round();
        let [_, r, g, b] = c.to_be_bytes();
        let w = self.p.width() as i32;
        let h = self.p.height() as i32;
        let buffer = self.p.data_mut();
        for ch in label.chars() {
            let mut glyph = scaled.scaled_glyph(ch);
            glyph.position = point(left.round(), base);
            left += advance;
            if let Some(outline) = font.outline_glyph(glyph) {
                let bounds = outline.px_bounds();
                outline.draw(|dx, dy, a| {
                    let (x, y) = (
                        bounds.min.x as i32 + dx as i32,
                        bounds.min.y as i32 + dy as i32,
                    );
                    if x < 0 || y < 0 || x >= w || y >= h {
                        return;
                    }
                    let i = ((y * w + x) * 4) as usize;
                    let a = (a * 290.).min(255.) as u32;
                    for (byte, src) in buffer[i..i + 4].iter_mut().zip([r, g, b, 255]) {
                        *byte = ((src as u32 * a + *byte as u32 * (255 - a) + 127) / 255) as u8;
                    }
                });
            }
        }
    }
}

/// Reduce the high resolution keyboard image once to avoid aliasing of fine key legends.
fn reduce(p: Pixmap) -> Pixmap {
    let (w, h) = (p.width() / 4, p.height() / 4);
    let mut out = Pixmap::new(w, h).unwrap();
    let width = p.width() as usize;
    for (i, px) in out.data_mut().chunks_exact_mut(4).enumerate() {
        let x = i % w as usize;
        let y = i / w as usize;
        let mut sum = [0u16; 4];
        for row in 0..4 {
            let j = ((y * 4 + row) * width + x * 4) * 4;
            for sample in p.data()[j..j + 16].chunks_exact(4) {
                for c in 0..4 {
                    sum[c] += sample[c] as u16;
                }
            }
        }
        for c in 0..4 {
            px[c] = ((sum[c] + 8) / 16) as u8
        }
    }
    out
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    App,
    Mouse,
    Charge(u8, bool),
    Compact(Option<u8>),
    Expand,
    Spacer,
}
pub fn icon(art: &Art, kind: Icon, size: u32) -> Pixmap {
    let mut c = Canvas::new(art, size, size, size as f32 / 32.);
    let white = 0xffffff;
    match kind {
        Icon::App => {
            c.line(
                &[
                    (6, 3),
                    (25, 3),
                    (28, 6),
                    (28, 25),
                    (25, 28),
                    (6, 28),
                    (3, 25),
                    (3, 6),
                    (6, 3),
                ],
                2.3,
                white,
            );
            for y in [10, 16, 22] {
                c.line(&[(10, y), (if y == 22 { 18 } else { 22 }, y)], 2.4, white)
            }
        }
        Icon::Mouse => c.mouse(16, 16, 0.95, white),
        Icon::Charge(v, number) => {
            let digits = v.to_string();
            let sz = match (digits.len(), number) {
                (3, true) => 17,
                (3, false) => 13,
                (2, true) => 26,
                (2, false) => 18,
                (1, true) => 32,
                _ => 25,
            };
            c.center(if number { 16 } else { 12 }, 16, -sz, white, &digits);
            if !number {
                c.center(28, 19, -12, white, "%")
            }
        }
        Icon::Compact(value) => {
            // Even in overflow the mouse and charge share one draggable icon.
            c.mouse(16, 7, 0.42, white);
            let label = value.map_or_else(|| "--".into(), |v| v.to_string());
            c.center(16, 23, -17, white, &label);
        }
        Icon::Expand => {
            c.line(&[(11, 9), (4, 16), (11, 23)], 2.5, white);
            c.line(&[(21, 9), (28, 16), (21, 23)], 2.5, white);
        }
        Icon::Spacer => {}
    }
    c.p
}
fn battery_text(value: Option<u8>) -> String {
    value.map_or_else(|| "--".into(), |v| format!("{v}%"))
}

pub fn compact_widget(art: &Art, w: u32, h: u32, value: Option<u8>, scale: f32) -> Pixmap {
    let mut c = Canvas::new(art, w, h, scale);
    let text = battery_text(value);
    let (width, height) = ((w as f32 / scale) as i32, (h as f32 / scale) as i32);
    let sz = 16
        .min((width - 2) * 10 / (6 * text.len() as i32))
        .min(height / 2)
        .max(5);
    c.mouse(width / 2, height / 2 - sz / 2, sz as f32 / 32., 0xffffff);
    c.center(width / 2, height / 2 + sz / 2, sz, 0xffffff, &text);
    c.p
}

pub fn widget(art: &Art, w: u32, h: u32, value: impl Into<Option<u8>>, scale: f32) -> Pixmap {
    let mut c = Canvas::new(art, w, h, scale);
    let text = battery_text(value.into());
    let n = text.len() as i32;
    let (width, height) = ((w as f32 / scale) as i32, (h as f32 / scale) as i32);
    let sz = 19.min(height).min((width - 5) * 10 / (6 * n + 6)).max(5);
    let left = (width - (sz * 6 * (n + 1) / 10 + 5)) / 2;
    c.mouse(left + sz * 3 / 10, height / 2, sz as f32 / 34., 0xffffff);
    c.text(left + sz * 6 / 10 + 5, height / 2, sz, 0xffffff, &text);
    c.p
}

#[derive(Debug, PartialEq, Eq)]
pub struct WidgetArea {
    pub bounds: R,
    /// A compact widget occupies just this slot. A wide widget uses both.
    pub single: Option<usize>,
}

/// Explorer may report the overflow button as a hidden icon's location,
/// even with a successful HRESULT. Reserve the leading button in the tray
/// and reject locations shared with the app icon or another hidden icon.
pub fn widget_area(
    slots: [Option<R>; 2],
    app: Option<R>,
    tray: R,
    rtl: bool,
    tolerance: i32,
) -> Option<WidgetArea> {
    let overlaps = |a: R, b: R| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
    let visible = slots.map(|slot| {
        slot.filter(|&r| {
            let width = r[2] - r[0];
            let height = r[3] - r[1];
            let inset = if rtl { tray[2] - r[2] } else { r[0] - tray[0] };
            width >= 4 * tolerance
                && height >= 4 * tolerance
                && inset >= width - tolerance
                && r[0] >= tray[0] - tolerance
                && r[1] >= tray[1] - tolerance
                && r[2] <= tray[2] + tolerance
                && r[3] <= tray[3] + tolerance
                && !app.is_some_and(|other| overlaps(r, other))
        })
    });
    if let [Some(a), Some(b)] = visible {
        if overlaps(a, b) {
            return None;
        }
        if let Some(bounds) = adjacent(a, b, tray, tolerance) {
            return Some(WidgetArea {
                bounds,
                single: None,
            });
        }
    }
    let single = visible.iter().position(Option::is_some)?;
    let [x, y, right, bottom] = visible[single]?;
    Some(WidgetArea {
        bounds: [x, y, right - x, bottom - y],
        single: Some(single),
    })
}
/// Bounds use exclusive right and bottom coordinates, as in Win32 RECT.
pub fn adjacent(mut a: R, mut b: R, bar: R, tolerance: i32) -> Option<R> {
    if a[0] > b[0] {
        std::mem::swap(&mut a, &mut b)
    }
    let [x, y, r, bt] = [a[0], a[1].min(b[1]), b[2], a[3].max(b[3])];
    if a[2] <= x
        || b[0] >= r
        || a[1] >= a[3]
        || b[1] >= b[3]
        || a[2] > b[0]
        || b[0] - a[2] > tolerance
        || bt - y > (a[3] - a[1]).max(b[3] - b[1]) + tolerance / 2
        || x < bar[0]
        || y < bar[1]
        || r > bar[2]
        || bt > bar[3]
    {
        return None;
    }
    Some([x, y, r - x, bt - y])
}
