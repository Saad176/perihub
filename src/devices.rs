//! Three independent owners for settings/discovery, passive reports and K95 frames.
use hidapi::{HidApi, HidDevice};
use perihub::{
    keyboard::{self, Lighting, Mode},
    model::{Event, Request},
    mouse::{self, Link, Report, Result, Transport},
};
use std::{
    ffi::CString,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
pub const WAKE: u32 = WM_APP + 7;
#[derive(Clone)]
struct Events(usize, Sender<Event>);
impl Events {
    fn post(&self, e: Event) {
        if self.1.send(e).is_ok() {
            unsafe {
                PostMessageW(self.0 as _, WAKE, 0, 0);
            }
        }
    }
}
type Mouse = (Link, CString);
fn err(e: hidapi::HidError) -> String {
    e.to_string()
}
fn find_mouse(api: &mut HidApi) -> Result<Option<Mouse>> {
    api.reset_devices().map_err(err)?;
    api.add_devices(0x093a, 0).map_err(err)?;
    mouse::select(api.device_list().filter_map(|d| {
        mouse::identify(
            d.vendor_id(),
            d.product_id(),
            d.interface_number(),
            d.usage_page(),
            d.product_string().unwrap_or(""),
        )
        .map(|l| (l, d.path().to_owned()))
    }))
}
fn find_keys(api: &mut HidApi) -> Result<Option<CString>> {
    api.reset_devices().map_err(err)?;
    api.add_devices(0x1b1c, 0x1b2d).map_err(err)?;
    Ok(api
        .device_list()
        .find(|d| {
            d.vendor_id() == 0x1b1c
                && d.product_id() == 0x1b2d
                && d.interface_number() == 1
                && d.usage_page() == 0xffc2
        })
        .map(|d| d.path().to_owned()))
}
struct Session<'a> {
    api: &'a mut HidApi,
    endpoint: &'a Mouse,
}
impl Transport for Session<'_> {
    fn check(&mut self) -> Result<()> {
        if find_mouse(self.api)?.as_ref() != Some(self.endpoint) {
            return Err("Mouse connection changed. Try again.".into());
        }
        Ok(())
    }
    fn send(&mut self, r: Report) -> Result<()> {
        self.api
            .open_path(&self.endpoint.1)
            .map_err(err)?
            .send_feature_report(&r)
            .map_err(err)
    }
    fn exchange(&mut self, r: Report) -> Result<Vec<u8>> {
        let d = self.api.open_path(&self.endpoint.1).map_err(err)?;
        d.send_feature_report(&r).map_err(err)?;
        self.delay(100);
        let mut data = [0; 9];
        data[0] = 9;
        let n = d.get_feature_report(&mut data).map_err(err)?;
        if n > 9 {
            return Err("Oversized mouse report".into());
        }
        Ok(data[..n].to_vec())
    }
}
enum KeyRequest {
    Connect(Option<CString>),
    Set(Lighting),
    Stop,
}
pub struct Workers {
    pub events: Receiver<Event>,
    tx: Sender<Option<Request>>,
    keys: Sender<KeyRequest>,
    threads: Vec<JoinHandle<()>>,
}
impl Workers {
    pub fn new(hwnd: usize, l: Lighting) -> Self {
        HidApi::disable_device_discovery();
        let (out, events) = mpsc::channel();
        let out = Events(hwnd, out);
        let (tx, rx) = mpsc::channel();
        let (keys, kr) = mpsc::channel();
        let (battery, br) = mpsc::channel();
        let a = out.clone();
        let b = out.clone();
        let k = keys.clone();
        let threads = vec![
            thread::spawn(move || scanner(rx, k, battery, a)),
            thread::spawn(move || power(br, b)),
            thread::spawn(move || lighting(kr, out, l)),
        ];
        Self {
            events,
            tx,
            keys,
            threads,
        }
    }
    pub fn submit(&self, r: Request) {
        match r {
            Request::Light(l) => {
                let _ = self.keys.send(KeyRequest::Set(l));
            }
            _ => {
                let _ = self.tx.send(Some(r));
            }
        }
    }
}
impl Drop for Workers {
    fn drop(&mut self) {
        let _ = self.keys.send(KeyRequest::Stop);
        let _ = self.tx.send(None);
        for t in self.threads.drain(..).rev() {
            let _ = t.join();
        }
    }
}
fn scanner(
    rx: Receiver<Option<Request>>,
    keys: Sender<KeyRequest>,
    battery: Sender<(u64, Option<CString>)>,
    out: Events,
) {
    let mut api = match HidApi::new() {
        Ok(a) => a,
        Err(e) => {
            out.post(Event::ScanError(err(e)));
            return;
        }
    };
    let (mut mouse, mut kb, mut id) = (None, None, 0u64);
    let mut retry = None;
    let mut job = Request::Scan;
    let mut next = Instant::now();
    loop {
        let mut read = false;
        if matches!(job, Request::Scan) || Instant::now() >= next {
            let m = find_mouse(&mut api);
            let k = find_keys(&mut api);
            let issue = m.as_ref().err().or(k.as_ref().err()).cloned();
            let (m, k) = (m.unwrap_or_default(), k.unwrap_or_default());
            let changed = m != mouse;
            if changed {
                id += 1;
                mouse = m;
                retry = None;
                read = mouse.is_some();
            }
            out.post(Event::Devices(id, mouse.as_ref().map(|p| p.0), k.is_some()));
            if let Some(e) = issue {
                out.post(Event::ScanError(e))
            }
            if k != kb {
                kb = k;
                let _ = keys.send(KeyRequest::Connect(kb.clone()));
            }
            if changed {
                let _ = battery.send((id, mouse.as_ref().map(|p| p.1.clone())));
            }
            next = Instant::now() + Duration::from_secs(3);
        }
        if let Some(m) = &mouse {
            let mut io = Session {
                api: &mut api,
                endpoint: m,
            };
            match job {
                Request::Write(epoch, c) if epoch == id => {
                    let result = mouse::apply(&mut io, c);
                    out.post(Event::Applied(id, result));
                    read = true;
                }
                Request::Read(epoch) if epoch == id => read = true,
                _ => {}
            }
            if read || retry.is_some_and(|at| Instant::now() >= at) {
                let result = mouse::read(&mut io);
                retry = result
                    .is_err()
                    .then(|| Instant::now() + Duration::from_secs(10));
                out.post(Event::Read(id, result));
            }
        }
        job = match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Ok(Some(r)) => r,
            Err(RecvTimeoutError::Timeout) => Request::Scan,
            _ => break,
        };
    }
}
fn power(rx: Receiver<(u64, Option<CString>)>, out: Events) {
    let Ok(api) = HidApi::new() else { return };
    let (mut id, mut path) = (0, None::<CString>);
    let mut device = None;
    let mut last = Instant::now();
    let mut level = None;
    loop {
        let wait = if device.is_some() {
            Duration::ZERO
        } else {
            Duration::from_secs(3)
        };
        match rx.recv_timeout(wait) {
            Ok((i, p)) => {
                id = i;
                path = p;
                device = None;
                level = None;
            }
            Err(RecvTimeoutError::Disconnected) => break,
            _ => {}
        }
        let Some(p) = &path else { continue };
        if device.is_none() {
            device = api.open_path(p).ok()
        }
        let Some(d) = &device else { continue };
        let mut data = [0; 64];
        let value = match d.read_timeout(&mut data, 250) {
            Ok(n) => {
                if let Some(v) = mouse::battery(&data[..n]) {
                    last = Instant::now();
                    Some(v)
                } else if last.elapsed() > Duration::from_secs(120) {
                    None
                } else {
                    continue;
                }
            }
            Err(_) => {
                device = None;
                None
            }
        };
        if value != level {
            level = value;
            out.post(Event::Battery(id, value));
        }
    }
}
fn write(d: &HidDevice, p: &keyboard::Packet) -> Result<()> {
    // hidapi 2.6.7 windows-native returns Ok(0) on synchronous WriteFile success.
    match d.write(p).map_err(err)? {
        65 | 0 => Ok(()),
        n => Err(format!("Short K95 write ({n}/65)")),
    }
}
fn lighting(rx: Receiver<KeyRequest>, out: Events, mut l: Lighting) {
    let Ok(api) = HidApi::new() else {
        out.post(Event::ScanError("HID lighting unavailable".into()));
        return;
    };
    let mut path = None::<CString>;
    let mut dev = None::<HidDevice>;
    let mut start = Instant::now();
    let mut active = false;
    loop {
        let timeout = if active && l.mode.animated() {
            Duration::from_millis(100)
        } else {
            Duration::from_secs(3600)
        };
        let mut announce = true;
        match rx.recv_timeout(timeout) {
            Ok(KeyRequest::Connect(p)) => {
                dev = None;
                active = false;
                path = p;
                start = Instant::now();
                if l.mode == Mode::Onboard {
                    continue;
                }
            }
            Ok(KeyRequest::Set(v)) => {
                if l.mode != v.mode {
                    start = Instant::now()
                }
                l = v;
            }
            Err(RecvTimeoutError::Timeout) => {
                if !active || !l.mode.animated() {
                    continue;
                }
                announce = false;
            }
            _ => {
                if let Some(d) = dev.take() {
                    let _ = write(&d, &keyboard::restore());
                }
                break;
            }
        }
        let Some(p) = &path else { continue };
        let result = (|| -> Result<()> {
            if l.mode == Mode::Onboard {
                let d = match dev.take() {
                    Some(d) => d,
                    None => api.open_path(p).map_err(err)?,
                };
                return write(&d, &keyboard::restore());
            }
            if dev.is_none() {
                let d = api.open_path(p).map_err(err)?;
                dev = Some(d);
                for packet in keyboard::setup() {
                    write(dev.as_ref().unwrap(), &packet)?;
                }
            }
            for packet in keyboard::packets(&l.frame(start.elapsed().as_secs_f64())) {
                write(dev.as_ref().unwrap(), &packet)?
            }
            Ok(())
        })();
        active = result.is_ok() && l.mode != Mode::Onboard;
        if result.is_err() {
            if let Some(d) = dev.take() {
                let _ = write(&d, &keyboard::restore());
            }
        }
        if announce || result.is_err() {
            out.post(Event::Lighting(l, result))
        }
    }
}
