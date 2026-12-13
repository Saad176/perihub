use crate::{
    keyboard::{Mode, MODES},
    model::{
        Action::{self, *},
        Model, PRESETS, STYLES, TABS,
    },
    mouse::{Change, Link},
    paint::*,
};
use tiny_skia::Pixmap;
pub struct Frame {
    pub bitmap: Pixmap,
    pub hits: Vec<(R, Action)>,
    pub max_scroll: i32,
    pub top: i32,
}
impl Frame {
    pub fn hit(&self, p: (i32, i32)) -> Option<(R, Action)> {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| contains(*r, p))
            .copied()
    }
}
struct View<'a> {
    c: Canvas<'a>,
    m: &'a Model,
    w: i32,
    h: i32,
    over: (i32, i32),
    hits: Vec<(R, Action)>,
    top: i32,
    right: i32,
}
pub fn render(
    art: &Art,
    m: &Model,
    width: u32,
    height: u32,
    scale: f32,
    over: (i32, i32),
    time: f64,
) -> Frame {
    let (w, h) = (
        (width as f32 / scale).round() as i32,
        (height as f32 / scale).round() as i32,
    );
    let mut v = View {
        c: Canvas::new(art, width, height, scale),
        m,
        w,
        h,
        over,
        hits: vec![],
        top: 0,
        right: w - 9,
    };
    v.c.fill([0, 0, w + 1, h + 1], BG);
    let k = m.keyboard();
    let mut max_scroll = 0;
    if k || m.link.is_some() {
        let count = m.state.as_ref().map_or(0, |s| s.dpi.len() as i32);
        v.top = if k { 268 } else { 397 };
        let size = if k {
            468
        } else if m.state.is_none() {
            90
        } else {
            match m.prefs.tab {
                0 => 148 + count * 38,
                1 => 232,
                2 => 354,
                _ => 162,
            }
        };
        let size = size
            + if k {
                16
            } else if m.msg.chars().count() > 49 {
                38
            } else {
                0
            };
        let available = (h - v.top - 9).max(1);
        max_scroll = (size - available).max(0);
        let scroll = m.scroll.clamp(0, max_scroll);
        if max_scroll > 0 {
            v.right -= 6
        }
        let y = v.top + 10 - scroll;
        if k {
            v.lighting(y, time)
        } else {
            v.settings(y)
        }
        // Clip scrolled controls to the visible body. The fixed header is painted last.
        v.hits.retain_mut(|(r, _)| {
            let bottom = (r[1] + r[3]).min(h - 2);
            r[1] = r[1].max(v.top);
            r[3] = bottom - r[1];
            r[3] > 0
        });
        if max_scroll > 0 {
            let len = (available * available / size).max(24);
            let thumb = v.top + (available - len) * scroll / max_scroll;
            v.c.fill([w - 12, thumb, 4, len], 0x3a484f);
            v.hits.push(([w - 16, v.top, 15, available], Scroll));
        }
        v.c.fill([241, 35, w - 241, v.top - 35], BG);
        v.header(k);
    } else {
        v.c.text(249, 60, 16, WHITE, "No supported devices detected");
        v.c.text(249, 104, 13, MUTED, "Connect an AULA SC900 Pro or");
        v.c.text(249, 123, 13, MUTED, "Corsair K95 RGB Platinum.");
        v.c.text(249, 164, 12, MUTED, "Other devices are not supported yet.");
    }
    v.chrome();
    v.c.border([0, 0, w, h], 0x9ca7aa);
    v.popups();
    Frame {
        bitmap: v.c.p,
        hits: v.hits,
        max_scroll,
        top: v.top,
    }
}
impl View<'_> {
    fn hit(&mut self, r: R, a: Action) -> bool {
        self.hits.push((r, a));
        contains(r, self.over)
    }
    fn button(&mut self, r: R, a: Action, name: &str, checked: bool, enabled: bool) {
        let hover = enabled && self.hit(r, a);
        let [x, y, w, h] = r;
        if checked {
            self.c.gradient(r, 0x69baf0, 0x2996db, true)
        } else {
            self.c.gradient(r, 0x11181b, 0x05090a, false)
        }
        self.c.border(
            r,
            if hover {
                0x78bde8
            } else if checked {
                BLUE
            } else if enabled {
                0x616c70
            } else {
                0x354048
            },
        );
        self.c.center(
            x + w / 2,
            y + h / 2,
            12,
            if checked {
                0x04121c
            } else if enabled {
                0xc0c9cd
            } else {
                0x68737a
            },
            name,
        );
    }
    fn dropdown(&mut self, r: R, a: Action, name: &str, enabled: bool) {
        let [x, y, w, h] = r;
        let over = enabled && self.hit(r, a);
        self.c.fill(r, DARK);
        self.c.border(r, if over { BLUE } else { 0x59656b });
        self.c.text(
            x + 7,
            y + h / 2,
            12,
            if enabled { WHITE } else { 0x69747a },
            name,
        );
        self.c.line(
            &[
                (x + w - 14, y + 11),
                (x + w - 11, y + 14),
                (x + w - 8, y + 11),
            ],
            1.2,
            MUTED,
        );
    }
    fn chrome(&mut self) {
        let (w, h) = (self.w, self.h);
        self.c.fill([0, 0, w, 35], BG);
        self.c.text(13, 18, 15, WHITE, "DEVICES");
        if self.m.demo {
            self.c
                .text(100, 18, -12, BLUE, "DEMO  ·  SIMULATED DEVICES")
        }
        for (i, a) in [Pin, Min, Max, Hide].into_iter().enumerate() {
            let x = w - 120 + 34 * i as i32;
            let r = [x - 17, 2, 34, 32];
            if self.hit(r, a) || a == Pin && self.m.pinned {
                self.c.fill(r, if a == Hide { 0x713038 } else { 0x13232b })
            }
            let col = 0xaeb7bc;
            match a {
                Pin => {
                    self.c.line(
                        &[
                            (x - 6, 24),
                            (x - 2, 19),
                            (x - 5, 16),
                            (x, 13),
                            (x + 2, 11),
                            (x + 6, 15),
                            (x + 4, 16),
                            (x + 1, 21),
                            (x - 2, 19),
                        ],
                        1.,
                        col,
                    );
                }
                Min => self.c.line(&[(x - 5, 22), (x + 5, 22)], 1., col),
                Max => self.c.border([x - 5, 13, 11, 11], col),
                _ => {
                    self.c.line(&[(x - 5, 13), (x + 5, 23)], 1., col);
                    self.c.line(&[(x + 5, 13), (x - 5, 23)], 1., col)
                }
            }
        }
        self.c
            .gradient([1, 35, 239, h - 36], 0x070f12, 0x030809, true);
        self.c.fill([240, 35, 1, h - 35], 0x657276);
        let mut y = 47;
        for (k, name, kind) in [
            (false, "Aula SC900 Pro", "Mouse"),
            (true, "Corsair K95 Platinum", "Keyboard"),
        ] {
            if (k && !self.m.has_keyboard) || (!k && self.m.link.is_none()) {
                continue;
            }
            let r = [7, y, 227, 60];
            let hover = self.hit(r, Device(k));
            if k == self.m.keyboard() {
                self.c.gradient(r, 0x0b2231, 0x06131b, true);
                self.c.border(r, BLUE)
            } else if hover {
                self.c.fill(r, 0x0a171c)
            }
            if k {
                self.c.border([18, y + 20, 30, 20], WHITE);
                for j in 0..3 {
                    for i in 0..5 {
                        self.c.dot(23 + i * 5, y + 25 + j * 4, 0.9, WHITE)
                    }
                }
                self.c.fill([25, y + 36, 16, 1], WHITE);
            } else {
                self.c.mouse(33, y + 30, 0.94, WHITE)
            }
            self.c.text(64, y + 20, 13, WHITE, name);
            self.c.text(64, y + 41, 13, MUTED, kind);
            y += 68;
        }
        y += 39;
        if self.hit([7, y - 21, 226, 42], Scan) {
            self.c.fill([7, y - 21, 226, 42], 0x0a171c)
        }
        self.c.line(&[(22, y), (42, y)], 1.5, WHITE);
        self.c.line(&[(32, y - 10), (32, y + 10)], 1.5, WHITE);
        self.c.text(47, y, 13, WHITE, "Add Device (Scanner)");
        self.wrap(17, y + 36, 29, &self.m.scan_error, MUTED);
        for i in 0..3 {
            for j in 0..=i {
                self.c.dot(w - 4 - j * 3, h - 10 + i * 3, 0.7, MUTED)
            }
        }
    }
    fn header(&mut self, k: bool) {
        let m = self.m;
        let w = self.w;
        self.c.text(
            249,
            57,
            20,
            WHITE,
            if k {
                "Corsair K95 RGB Platinum"
            } else {
                "Aula SC900 Pro"
            },
        );
        let (status, col) = if k {
            ("Connected", GREEN)
        } else if m.state.is_some() {
            (
                if m.link == Some(Link::Wired) {
                    "Connected via USB"
                } else {
                    "Connected"
                },
                GREEN,
            )
        } else if m.msg.starts_with("Read failed") {
            ("Mouse unavailable", MUTED)
        } else {
            (
                if m.link == Some(Link::Wired) {
                    "USB detected"
                } else {
                    "Receiver detected"
                },
                GREEN,
            )
        };
        self.c.dot(253, 86, 3., col);
        self.c.text(273, 86, 13, col, status);
        if k {
            self.c.photo(true, (w + 240) / 2, 175);
            self.c
                .text(249, 255, 11, MUTED, "K95 Platinum  ·  USB 1B1C:1B2D");
        } else {
            let r = [w - 94, 74, 86, 24];
            let hover = self.hit(r, Info);
            self.c.dot(w - 83, 86, 8., if hover { BLUE } else { MUTED });
            self.c.dot(w - 83, 86, 6.6, BG);
            self.c.center(w - 83, 86, -12, WHITE, "i");
            self.c.border([w - 66, 81, 18, 10], WHITE);
            self.c.fill([w - 48, 84, 2, 4], WHITE);
            self.c.fill(
                [w - 64, 83, m.battery.map_or(0, |v| 14 * v as i32 / 100), 6],
                if m.battery.is_some_and(|v| v <= 15) {
                    0xe34b59
                } else {
                    GREEN
                },
            );
            self.c.center(
                w - 26,
                86,
                12,
                WHITE,
                &m.battery.map_or("—".to_owned(), |v| format!("{v}%")),
            );
            let r = [w - 341, 101, 173, 26];
            let over = self.hit(r, Tray);
            self.c
                .border([w - 336, 107, 14, 14], if over { BLUE } else { MUTED });
            if m.prefs.tray {
                self.c.fill([w - 333, 110, 8, 8], BLUE)
            }
            self.c.text(w - 315, 114, 12, WHITE, "Show in system tray");
            self.dropdown(
                [w - 160, 101, 151, 26],
                Styles,
                STYLES[m.prefs.style],
                m.prefs.tray,
            );
            self.c.photo(false, 333, 239);
            let hz = m
                .state
                .as_ref()
                .map_or("—".into(), |s| format!("{} Hz", s.hz));
            let lod = m
                .state
                .as_ref()
                .map_or("—".into(), |s| format!("{} mm", s.sensor[0] as u16 + 1));
            for (i, (label, value)) in [
                ("Model", "SC900 Pro"),
                (
                    "Connection",
                    if m.link == Some(Link::Wired) {
                        "USB wired"
                    } else {
                        "2.4 GHz"
                    },
                ),
                ("Sensor", "PAW3395"),
                ("Max DPI", "26000"),
                ("Polling Rate", hz.as_str()),
                ("LOD", lod.as_str()),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 158 + 28 * i as i32;
                self.c.text(423, y, 12, MUTED, label);
                self.c.text(520, y, 12, WHITE, value);
            }
            for (i, label) in TABS.iter().enumerate() {
                self.button(
                    cell(258, 354, w - 276, 4, i, 3, 30),
                    Tab(i),
                    label,
                    m.prefs.tab == i,
                    true,
                );
            }
        }
        self.c.fill([249, self.top - 1, w - 258, 1], LINE);
    }
    fn slider(&mut self, x: i32, y: i32, w: i32, n: u8, enabled: bool) {
        let val = self.m.number(n) as i32;
        let (min, max) = match n {
            9 => (5, 100),
            10 => (10, 100),
            _ => (50, 26000),
        };
        let r = [x, y - 11, w, 22];
        let hover = enabled && self.hit(r, Slide(n));
        let pos = 5 + ((val - min) * (w - 11) / (max - min)).clamp(0, w - 11);
        self.c.fill([x, y - 2, w, 5], 0x42494c);
        if enabled {
            self.c.fill([x, y - 2, pos, 5], BLUE)
        }
        self.c.dot(
            x + pos,
            y,
            if hover { 6.5 } else { 5.5 },
            if enabled { 0xe0e9ef } else { 0x727d82 },
        );
    }
    fn field(&mut self, x: i32, y: i32, w: i32, n: u8, enabled: bool) {
        let r = [x, y - 12, w, 24];
        let hover = enabled && self.hit(r, Edit(n));
        let edit = self.m.edit.as_ref().filter(|e| e.0 == n);
        self.c.fill(
            r,
            if edit.is_some_and(|e| e.2) {
                0x153447
            } else {
                DARK
            },
        );
        self.c.border(
            r,
            if edit.is_some() || hover {
                BLUE
            } else {
                0x59656b
            },
        );
        let v = self.m.number(n).to_string();
        let text = edit.map_or(&v, |e| &e.1);
        self.c.center(x + w / 2, y, 12, WHITE, text);
        if edit.is_some_and(|e| !e.2) {
            self.c
                .fill([x + w / 2 + text.len() as i32 * 4, y - 7, 1, 14], BLUE)
        }
    }
    fn wrap(&mut self, x: i32, y: i32, limit: usize, text: &str, col: u32) {
        let mut chars = text.chars();
        for j in 0..3 {
            let s = chars.by_ref().take(limit).collect::<String>();
            if s.is_empty() {
                break;
            }
            self.c.text(x, y + j * 14, 11, col, &s)
        }
    }
    fn settings(&mut self, mut y: i32) {
        let m = self.m;
        let right = self.right;
        let width = right - 249;
        let enabled = m.pending.is_none();
        let status = if m.msg.starts_with("Failed")
            || m.msg.starts_with("Invalid")
            || m.msg.starts_with("Read failed")
        {
            0xff9483
        } else {
            GREEN
        };
        let refresh = [right - 56, y - 5, 56, 24];
        if enabled && self.hit(refresh, Refresh) {
            self.c.fill(refresh, 0x102b3b)
        }
        self.c.center(right - 28, y + 7, 11, MUTED, "Refresh");
        let Some(s) = &m.state else {
            self.c.text(249, y + 8, 13, WHITE, "Mouse settings");
            self.wrap(
                249,
                y + 35,
                49,
                if m.msg.is_empty() {
                    "Reading mouse…"
                } else {
                    &m.msg
                },
                status,
            );
            return;
        };
        match m.prefs.tab {
            0 => {
                self.c.text(249, y + 7, 13, WHITE, "DPI Stages (Up to 6)");
                self.c.fill([249, y + 20, width, 1], LINE);
                y += 40;
                let colors = [0xe53b2d, 0x1499ed, 0x52d86a, 0xf2cd45, 0xb451e9, WHITE];
                for (i, &color) in colors.iter().enumerate().take(s.dpi.len()) {
                    let n = i as u8 + 1;
                    let active = s.active == n;
                    let val = m.number(n);
                    if active {
                        self.c
                            .gradient([249, y - 17, width / 2, 34], 0x081116, 0x102b3b, true);
                        self.c.gradient(
                            [249 + width / 2, y - 17, width - width / 2, 34],
                            0x102b3b,
                            0x07151d,
                            true,
                        )
                    }
                    self.c.fill([249, y + 18, width, 1], 0x344146);
                    let hover = enabled
                        && !active
                        && self.hit([250, y - 16, 144, 32], Set(Change::Stage(n)));
                    if active || hover {
                        self.c.border([253, y - 9, 18, 18], 0xd2ecff)
                    }
                    self.c.fill([255, y - 7, 14, 14], color);
                    self.c.text(275, y, 12, WHITE, &n.to_string());
                    self.c.text(
                        294,
                        y,
                        11,
                        if active { BLUE } else { WHITE },
                        &format!("{val}{}", if active { " (Current)" } else { "" }),
                    );
                    self.slider(399, y, right - 475, n, enabled);
                    self.field(right - 72, y, 49, n, enabled);
                    if enabled && self.hit([right - 20, y - 14, 20, 28], More(n)) {
                        self.c.fill([right - 20, y - 14, 20, 28], 0x102b3b)
                    }
                    for j in -1..=1 {
                        self.c.dot(right - 11, y + j * 4, 1., MUTED)
                    }
                    y += 38;
                }
                self.c.text(249, y + 10, 13, WHITE, "DPI Configuration");
                self.c.text(249, y + 34, 12, MUTED, "Enabled stages :");
                self.dropdown(
                    [369, y + 21, right - 369, 25],
                    Counts,
                    &s.dpi.len().to_string(),
                    enabled,
                );
                self.c.text(
                    249,
                    y + 65,
                    11,
                    MUTED,
                    "Use the mouse DPI button to cycle stages.",
                );
                self.c.text(
                    249,
                    y + 79,
                    11,
                    MUTED,
                    "Drag finely in 50 DPI steps, or type a value.",
                );
                y += 98;
            }
            1 => {
                self.c.text(249, y + 8, -14, WHITE, "POLLING RATE");
                self.c
                    .text(249, y + 35, 12, MUTED, "Select the mouse report rate");
                y += 52;
                for row in [&[125, 250, 500][..], &[1000, 2000], &[4000, 8000]] {
                    for (i, &hz) in row.iter().enumerate() {
                        let change = Change::Polling(hz);
                        self.button(
                            cell(249, y, width, row.len(), i, 6, 31),
                            Set(change),
                            &format!("{hz} Hz"),
                            m.pending.map_or(hz == s.hz, |c| {
                                if matches!(c, Change::Polling(_)) {
                                    c == change
                                } else {
                                    hz == s.hz
                                }
                            }),
                            enabled,
                        );
                    }
                    y += 41;
                }
                self.c.text(
                    249,
                    y + 7,
                    11,
                    MUTED,
                    "Rate changes briefly pause the mouse.",
                );
                y += 32;
            }
            2 => {
                self.c.text(249, y + 8, -14, WHITE, "SENSOR");
                y += 34;
                for (key, label, choices) in [
                    (5, "Sensor mode", &["LP", "HP", "Corded"][..]),
                    (1, "Lift-off distance", &["1 mm", "2 mm"]),
                    (2, "Ripple control", &["Off", "On"]),
                    (3, "Angle snapping", &["Off", "On"]),
                    (4, "Motion Sync", &["Off", "On"]),
                ] {
                    self.c.text(249, y, 12, MUTED, label);
                    let current = match m.pending {
                        Some(Change::Sensor(k, v)) if key == k => v,
                        _ => s.sensor[key as usize - 1],
                    };
                    for (i, name) in choices.iter().enumerate() {
                        self.button(
                            cell(249, y + 12, width, choices.len(), i, 5, 30),
                            Set(Change::Sensor(key, i as u8)),
                            name,
                            current == i as u8,
                            enabled,
                        )
                    }
                    y += 59;
                }
            }
            _ => {
                self.c.text(249, y + 8, -14, WHITE, "TIMING");
                y += 51;
                for (n, label, unit) in [(7, "Debounce", "ms"), (8, "Dormancy", "seconds")] {
                    self.c.text(249, y, 12, MUTED, label);
                    self.field(right - 207, y, 75, n, enabled);
                    self.c.text(right - 122, y, 11, MUTED, unit);
                    self.button(
                        [right - 61, y - 13, 61, 26],
                        Apply(n),
                        "Apply",
                        false,
                        enabled,
                    );
                    y += 42;
                }
                self.c.text(
                    249,
                    y,
                    11,
                    MUTED,
                    "Debounce 1–30 ms   ·   Dormancy 15–1800 s",
                );
                y += 23;
            }
        }
        self.wrap(249, y, 49, &m.msg, status);
    }
    fn lighting(&mut self, y: i32, time: f64) {
        let m = self.m;
        let l = m.prefs.lighting;
        let w = self.right - 249;
        self.c.text(249, y + 10, -15, WHITE, "LIGHTING EFFECTS");
        self.c.text(
            249,
            y + 30,
            11,
            MUTED,
            "Runs in tray · Quit restores profile",
        );
        for (i, mode) in MODES.into_iter().enumerate() {
            self.button(
                cell(249, y + 42 + 35 * (i as i32 / 3), w, 3, i % 3, 5, 30),
                Effect(mode),
                mode.label(),
                !m.failed_light && mode == l.mode,
                true,
            )
        }
        let preview = [249, y + 147, w, 54];
        self.c.fill(preview, 0x101920);
        self.c.border(preview, 0x344146);
        if l.mode == Mode::Onboard {
            self.c
                .center(249 + w / 2, y + 174, 12, MUTED, "ONBOARD PROFILE");
            self.c.text(
                249,
                y + 212,
                11,
                MUTED,
                "Onboard: use the keyboard brightness key.",
            );
            self.c
                .text(249, y + 225, 11, MUTED, "Speed is saved in its profile.");
        } else {
            for (rect, [r, g, b]) in lighting_bars(m, time, y, w) {
                self.c.fill(rect, u32::from_be_bytes([0, r, g, b]));
            }
            self.c.text(
                249,
                y + 214,
                11,
                MUTED,
                "Lighting is restored when the app starts.",
            );
        }
        self.c.text(249, y + 245, -12, WHITE, "COLOR");
        self.c.fill([249, y + 257, 44, 38], l.color);
        self.c.border([249, y + 257, 44, 38], LINE);
        self.button(
            cell(298, y + 262, w - 49, 2, 0, 5, 28),
            Choose,
            "Choose color",
            false,
            true,
        );
        self.button(
            cell(298, y + 262, w - 49, 2, 1, 5, 28),
            Static,
            "Apply static",
            false,
            true,
        );
        for (i, c) in PRESETS.into_iter().enumerate() {
            let r = cell(249, y + 300, w, 6, i, 5, 27);
            let hover = self.hit(r, Preset(c));
            self.c.fill(r, c);
            self.c.border(r, if hover { WHITE } else { LINE });
        }
        for (n, label, v, enabled) in [
            (9, "BRIGHTNESS", 340, l.mode != Mode::Onboard),
            (10, "ANIMATION SPEED", 380, l.mode.animated()),
        ] {
            self.c.text(249, y + v, -12, WHITE, label);
            self.slider(249, y + v + 19, w - 47, n, enabled);
            self.c.text(
                self.right - 42,
                y + v + 19,
                11,
                MUTED,
                &format!("{}%", m.number(n)),
            );
        }
        self.wrap(
            249,
            y + 422,
            49,
            &m.kmsg,
            if m.failed_light { 0xff9483 } else { GREEN },
        );
        self.c
            .text(249, y + 465, 11, MUTED, "Direct USB lighting · no server");
    }
    fn popups(&mut self) {
        let Some(action) = self.m.popup else { return };
        let Some(([x, y, w, h], _)) = self.hits.iter().find(|(_, a)| *a == action).copied() else {
            return;
        };
        if action == Info {
            let r = [self.w - 358, 100, 349, 60];
            self.c.fill(r, 0x111d24);
            self.c.border(r, BLUE);
            self.c
                .text(r[0] + 11, 118, 12, WHITE, "May read higher while charging.");
            self.c.text(
                r[0] + 11,
                139,
                11,
                MUTED,
                "Allow a few minutes to settle after unplugging.",
            );
            return;
        }
        let entries: Vec<_> = match action {
            Styles => STYLES
                .into_iter()
                .enumerate()
                .map(|(i, n)| (n.to_string(), Style(i)))
                .collect(),
            More(n) => vec![
                ("Increase by 50 DPI".into(), Step(n, 50)),
                ("Decrease by 50 DPI".into(), Step(n, -50)),
                ("Use this stage".into(), Set(Change::Stage(n))),
            ],
            Counts => (1..=6)
                .map(|n| (n.to_string(), Set(Change::Count(n))))
                .collect(),
            _ => return,
        };
        let width = w.max(157);
        let left = (x + w - width).max(249);
        let height = entries.len() as i32 * 26 + 2;
        let top = if y + h + height < self.h {
            y + h
        } else {
            y - height
        };
        let rect = [left, top, width, height];
        self.c.fill(rect, 0x111a20);
        self.c.border(rect, 0x59656b);
        self.hits.clear();
        for (i, (name, a)) in entries.into_iter().enumerate() {
            let r = [left + 1, top + 1 + i as i32 * 26, width - 2, 26];
            if self.hit(r, a) {
                self.c.fill(r, 0x153447)
            }
            self.c.text(left + 9, r[1] + 13, 12, WHITE, &name)
        }
    }
}
fn cell(x: i32, y: i32, w: i32, count: usize, index: usize, gap: i32, h: i32) -> R {
    let start = |i: usize| (w + gap) * i as i32 / count as i32;
    [
        x + start(index),
        y,
        start(index + 1) - start(index) - gap,
        h,
    ]
}

fn lighting_bars(m: &Model, time: f64, y: i32, w: i32) -> [(R, [u8; 3]); 28] {
    let mut light = m.prefs.lighting;
    light.brightness = m.number(9) as u8;
    light.speed = m.number(10) as u8;
    let frame = light.frame(time);
    std::array::from_fn(|i| (cell(259, y + 157, w - 20, 28, i, 2, 34), frame[i * 6]))
}

impl Frame {
    /// Update only the animated bars of a cached Windows DIB, leaving all other pixels intact.
    pub fn animate_bgra(&mut self, m: &Model, s: f32, time: f64) -> Option<R> {
        if !m.keyboard() || !m.prefs.lighting.mode.animated() || m.failed_light || self.top != 268 {
            return None;
        }
        let y = self.top + 10 - m.scroll.clamp(0, self.max_scroll);
        let w = (self.bitmap.width() as f32 / s).round() as i32
            - 258
            - if self.max_scroll > 0 { 6 } else { 0 };
        if y + 157 < self.top || w < 130 {
            return None;
        }
        for ([x, y, w, h], [r, g, b]) in lighting_bars(m, time, y, w) {
            let rect = tiny_skia::Rect::from_xywh(x as f32, y as f32, w as f32, h as f32)?;
            let mut paint = tiny_skia::Paint {
                anti_alias: false,
                ..Default::default()
            };
            paint.set_color_rgba8(b, g, r, 255);
            self.bitmap
                .fill_rect(rect, &paint, tiny_skia::Transform::from_scale(s, s), None);
        }
        Some([249, y + 147, w, 54])
    }
}
