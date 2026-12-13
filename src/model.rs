//! UI-independent state machine. Connection epochs invalidate stale input and replies.
use crate::{
    keyboard::{Lighting, Mode, MODES},
    mouse::{self, Change, Link, State},
};
pub const TABS: [&str; 4] = ["DPI", "Polling", "Sensor", "Timing"];
pub const STYLES: [&str; 3] = ["Separate icons", "Combined widget", "Number only"];
pub const STYLE_KEYS: [&str; 3] = ["separate", "widget", "number"];
pub const PRESETS: [u32; 6] = [0x4caceb, 0xe34b59, 0xf7bf46, 0x55d076, 0xa869e8, 0xffffff];
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prefs {
    pub lighting: Lighting,
    pub keyboard: bool,
    pub tab: usize,
    pub tray: bool,
    pub style: usize,
    pub hint: bool,
}
impl Prefs {
    pub fn load(get: impl Fn(&str) -> String) -> Self {
        let mut p = Self::default();
        let flag = |s| matches!(get(s).as_str(), "true" | "1");
        p.keyboard = get("ui/device") == "keyboard";
        p.tab = TABS
            .iter()
            .position(|v| *v == get("ui/mouse_tab"))
            .unwrap_or(0);
        p.tray = flag("mouse/show_battery_in_tray");
        p.hint = flag("ui/tray_hint_seen");
        p.style = STYLE_KEYS
            .iter()
            .position(|v| *v == get("mouse/tray_style"))
            .unwrap_or_else(|| flag("mouse/combine_tray_icons") as usize);
        let l = &mut p.lighting;
        l.mode = MODES
            .into_iter()
            .find(|m| m.key() == get("keyboard/mode"))
            .unwrap_or(Mode::Onboard);
        let c = get("keyboard/color");
        if c.len() == 7 && c.starts_with('#') {
            l.color = u32::from_str_radix(&c[1..], 16).unwrap_or(l.color);
        }
        l.brightness = get("keyboard/brightness")
            .parse::<i32>()
            .unwrap_or(80)
            .clamp(5, 100) as u8;
        l.speed = get("keyboard/speed")
            .parse::<i32>()
            .unwrap_or(50)
            .clamp(10, 100) as u8;
        p
    }
    pub fn entries(&self) -> [(&'static str, String); 9] {
        let l = self.lighting;
        [
            (
                "ui/device",
                if self.keyboard { "keyboard" } else { "mouse" }.into(),
            ),
            ("ui/mouse_tab", TABS[self.tab].into()),
            ("ui/tray_hint_seen", self.hint.to_string()),
            ("mouse/show_battery_in_tray", self.tray.to_string()),
            ("mouse/tray_style", STYLE_KEYS[self.style].into()),
            ("keyboard/color", format!("#{:06x}", l.color)),
            ("keyboard/mode", l.mode.key()),
            ("keyboard/brightness", l.brightness.to_string()),
            ("keyboard/speed", l.speed.to_string()),
        ]
    }
}
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Action {
    Pin,
    Min,
    Max,
    Hide,
    Device(bool),
    Scan,
    Info,
    Tray,
    Styles,
    Style(usize),
    Tab(usize),
    Refresh,
    Set(Change),
    Edit(u8),
    Slide(u8),
    More(u8),
    Step(u8, i32),
    Counts,
    Apply(u8),
    Effect(Mode),
    Preset(u32),
    Choose,
    Custom(u32),
    Static,
    Scroll,
}
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Request {
    Scan,
    Read(u64),
    Write(u64, Change),
    Light(Lighting),
    Window(Action),
}
#[derive(Debug)]
pub enum Event {
    Devices(u64, Option<Link>, bool),
    Battery(u64, Option<u8>),
    Read(u64, mouse::Result<State>),
    Applied(u64, mouse::Result<()>),
    Lighting(Lighting, mouse::Result<()>),
    ScanError(String),
}
#[derive(Default)]
pub struct Model {
    pub demo: bool,
    pub prefs: Prefs,
    pub link: Option<Link>,
    pub epoch: u64,
    pub has_keyboard: bool,
    pub state: Option<State>,
    pub battery: Option<u8>,
    pub pending: Option<Change>,
    pub msg: String,
    pub kmsg: String,
    pub scan_error: String,
    pub popup: Option<Action>,
    pub pinned: bool,
    pub scroll: i32,
    pub edit: Option<(u8, String, bool)>,
    pub timing: [Option<u16>; 2],
    pub slide: Option<(u8, u16)>,
    pub failed_light: bool,
}
impl Model {
    pub fn keyboard(&self) -> bool {
        self.has_keyboard && (self.prefs.keyboard || self.link.is_none())
    }
    pub fn reset_focus(&mut self) {
        self.scroll = 0;
        self.popup = None;
        self.edit = None;
        self.slide = None;
    }
    pub fn receive(&mut self, e: Event) {
        let old = self.keyboard();
        match e {
            Event::Devices(id, m, k) => {
                if self.epoch != id {
                    self.state = None;
                    self.battery = None;
                    self.msg.clear();
                    self.pending = None;
                    self.timing = [None; 2];
                    if !old {
                        self.reset_focus();
                    }
                }
                if k != self.has_keyboard {
                    self.kmsg.clear();
                    self.failed_light = false;
                }
                self.epoch = id;
                self.link = m;
                self.has_keyboard = k;
                self.scan_error.clear();
                if old != self.keyboard() {
                    self.reset_focus()
                }
            }
            Event::Battery(id, v) if id == self.epoch && self.link.is_some() => {
                self.battery = v.filter(|v| *v <= 100)
            }
            Event::Read(id, r)
                if id == self.epoch && self.link.is_some() && self.pending.is_none() =>
            {
                match r {
                    Ok(s) => {
                        if self.msg.starts_with("Read failed") || self.msg == "Reading mouse…" {
                            self.msg.clear()
                        }
                        if self.state.as_ref().map(|s| s.dpi.len()) != Some(s.dpi.len())
                            && !self.keyboard()
                        {
                            self.reset_focus()
                        }
                        self.state = Some(s);
                    }
                    Err(e) => {
                        self.state = None;
                        self.msg = format!("Read failed: {e}");
                        if !self.keyboard() {
                            self.reset_focus()
                        }
                    }
                }
            }
            Event::Applied(id, r) if id == self.epoch => {
                if let Some(change) = self.pending.take() {
                    self.msg = match r {
                        Ok(()) => {
                            if let Some(s) = self.state.as_mut() {
                                use Change::*;
                                match change {
                                    Dpi(n, v) => {
                                        if let Some(d) = s.dpi.get_mut(n.wrapping_sub(1) as usize) {
                                            *d = v
                                        }
                                    }
                                    Stage(n) => s.active = n,
                                    Count(_) => self.state = None,
                                    Polling(h) => s.hz = h,
                                    Sensor(k, v) => {
                                        if let Some(d) =
                                            s.sensor.get_mut(k.wrapping_sub(1) as usize)
                                        {
                                            *d = v
                                        }
                                    }
                                    Debounce(v) => {
                                        s.debounce = v as u8;
                                        self.timing[0] = None
                                    }
                                    Dormancy(v) => {
                                        s.dormancy = v;
                                        self.timing[1] = None
                                    }
                                }
                            }
                            "Mouse setting verified".into()
                        }
                        Err(e) => format!("Failed: {e}"),
                    };
                }
            }
            Event::Lighting(l, r) if l == self.prefs.lighting && self.has_keyboard => {
                self.failed_light = r.is_err();
                self.kmsg = match r {
                    Err(e) => format!("Lighting error: {e}"),
                    Ok(()) if l.mode == Mode::Onboard => "Keyboard profile restored".into(),
                    Ok(()) => format!("{} effect active", l.mode.label()),
                };
            }
            Event::ScanError(e) => self.scan_error = e,
            _ => {}
        }
    }
    pub fn number(&self, n: u8) -> u16 {
        if let Some((k, v)) = self.slide {
            if k == n {
                return v;
            }
        }
        match n {
            1..=6 => self
                .state
                .as_ref()
                .and_then(|s| s.dpi.get(n as usize - 1))
                .copied()
                .unwrap_or(0),
            7 | 8 => self.timing[n as usize - 7]
                .or_else(|| {
                    self.state.as_ref().map(|s| {
                        if n == 7 {
                            s.debounce as u16
                        } else {
                            s.dormancy
                        }
                    })
                })
                .unwrap_or(0),
            9 => self.prefs.lighting.brightness as u16,
            _ => self.prefs.lighting.speed as u16,
        }
    }
    pub fn type_digit(&mut self, c: char) {
        if let Some((_, v, selected)) = &mut self.edit {
            if *selected {
                v.clear();
                *selected = false;
            }
            if c == '\u{8}' {
                v.pop();
            } else if v.len() < 5 && c.is_ascii_digit() {
                v.push(c)
            }
        }
    }
    pub fn finish_edit(&mut self, apply: bool) -> Option<Request> {
        let (n, v, _) = self.edit.take()?;
        let Ok(raw) = v.parse::<i32>() else {
            self.msg = "Enter a number".into();
            return None;
        };
        if n <= 6 {
            return self.act(Action::Set(Change::Dpi(n, mouse::snap(raw))));
        }
        self.timing[n as usize - 7] = Some(raw.min(65535) as u16);
        if apply {
            self.act(Action::Apply(n))
        } else {
            None
        }
    }
    pub fn act(&mut self, a: Action) -> Option<Request> {
        use Action::*;
        let previous = self.popup.take();
        match a {
            Device(k) => {
                self.prefs.keyboard = k;
                self.reset_focus();
            }
            Tab(i) => {
                self.prefs.tab = i;
                self.reset_focus();
            }
            Info | Styles | Counts | More(_) => {
                if previous != Some(a) {
                    self.popup = Some(a)
                }
            }
            Tray => self.prefs.tray = !self.prefs.tray,
            Style(i) => self.prefs.style = i,
            Scan => {
                self.scan_error = "Scanning…".into();
                return Some(Request::Scan);
            }
            Refresh if self.link.is_some() && self.pending.is_none() => {
                self.msg = "Reading mouse…".into();
                return Some(Request::Read(self.epoch));
            }
            Edit(n) => self.edit = Some((n, self.number(n).to_string(), true)),
            Step(n, d) => {
                let raw = self
                    .edit
                    .take()
                    .filter(|(i, _, _)| *i == n)
                    .and_then(|(_, v, _)| v.parse::<i32>().ok())
                    .unwrap_or(self.number(n) as i32);
                return self.act(Set(Change::Dpi(n, mouse::snap(raw + d))));
            }
            Apply(n) => {
                let val = self.number(n);
                if (n == 7 && !(1..=30).contains(&val)) || (n == 8 && !(15..=1800).contains(&val)) {
                    self.msg = "Invalid timing value".into();
                    return None;
                }
                return self.act(Set(if n == 7 {
                    Change::Debounce(val)
                } else {
                    Change::Dormancy(val)
                }));
            }
            Set(c) if self.pending.is_none() => {
                let s = self.state.as_ref()?;
                if c.matches(s) {
                    return None;
                }
                self.pending = Some(c);
                self.msg = "Applying mouse settings…".into();
                return Some(Request::Write(self.epoch, c));
            }
            Effect(_) | Preset(_) | Custom(_) | Static | Slide(9 | 10) if self.has_keyboard => {
                let l = &mut self.prefs.lighting;
                match a {
                    Effect(m) => l.mode = m,
                    Static => {
                        l.mode = if l.color == 0 {
                            Mode::Off
                        } else {
                            Mode::Static
                        }
                    }
                    Custom(c) => {
                        l.color = c;
                        if l.mode == Mode::Onboard {
                            return None;
                        }
                    }
                    Preset(c) => {
                        l.color = c;
                        if matches!(l.mode, Mode::Off | Mode::Onboard) {
                            l.mode = Mode::Static
                        }
                    }
                    Slide(_) => {
                        let (n, v) = self.slide.take()?;
                        if n == 9 {
                            l.brightness = v as u8
                        } else {
                            l.speed = v as u8
                        }
                    }
                    _ => {}
                }
                self.kmsg = "Applying lighting…".into();
                return Some(Request::Light(*l));
            }
            Slide(n @ 1..=6) => {
                let (_, v) = self.slide.take()?;
                return self.act(Set(Change::Dpi(n, v)));
            }
            Pin | Min | Max | Hide | Choose => return Some(Request::Window(a)),
            _ => {}
        }
        None
    }
}

impl Model {
    /// Offline mode uses neither the HID API nor persisted settings.
    pub fn demo() -> Self {
        let mut m = Model {
            demo: true,
            ..Default::default()
        };
        m.receive(Event::Devices(1, Some(Link::Receiver), true));
        m.receive(Event::Battery(1, Some(61)));
        m.receive(Event::Read(
            1,
            Ok(State {
                dpi: vec![400, 800, 1600, 3200, 6400, 26000],
                active: 2,
                hz: 1000,
                sensor: [0, 0, 0, 1, 1],
                debounce: 8,
                dormancy: 60,
            }),
        ));
        m
    }
    pub fn simulate(&mut self, r: Request) {
        if !self.demo {
            return;
        }
        match r {
            Request::Light(l) => self.receive(Event::Lighting(l, Ok(()))),
            Request::Write(id, c) => {
                if let Change::Count(n) = c {
                    let Some(mut next) = self.state.clone() else {
                        return;
                    };
                    next.active = next.active.min(n);
                    next.dpi.resize(n as usize, 800);
                    self.receive(Event::Applied(id, Ok(())));
                    self.receive(Event::Read(id, Ok(next)));
                } else {
                    self.receive(Event::Applied(id, Ok(())))
                }
                self.msg = "Demo setting applied".into()
            }
            Request::Scan => self.scan_error.clear(),
            Request::Read(_) => self.msg = "Demo settings refreshed".into(),
            _ => {}
        }
    }
}
