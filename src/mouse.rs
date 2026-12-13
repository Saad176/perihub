//! SC900 Pro. Stage numbers in the model are one-based, on the wire zero-based.
pub type Report = [u8; 9];
pub type Result<T> = std::result::Result<T, String>;
pub const RATES: [u16; 7] = [1000, 500, 250, 125, 2000, 4000, 8000];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    Receiver,
    Wired,
}
pub fn identify(vid: u16, pid: u16, ifnum: i32, page: u16, name: &str) -> Option<Link> {
    if vid != 0x093a || ifnum != 3 || page != 0xff05 || !name.eq_ignore_ascii_case("SC900PRO") {
        return None;
    }
    match pid {
        0x522c => Some(Link::Receiver),
        0x622c => Some(Link::Wired),
        _ => None,
    }
}
pub fn select<T>(items: impl IntoIterator<Item = (Link, T)>) -> Result<Option<(Link, T)>> {
    let mut all: Vec<_> = items.into_iter().collect();
    if all.iter().any(|p| p.0 == Link::Wired) {
        all.retain(|p| p.0 == Link::Wired);
    }
    if all.len() > 1 {
        return Err("Multiple SC900 Pro devices. Connect only one.".into());
    }
    Ok(all.pop())
}
pub fn battery(report: &[u8]) -> Option<u8> {
    if report.len() != 33 || report[0] != 9 {
        return None;
    }
    let value = report[1] & 127;
    (value <= 100).then_some(value)
}
pub fn snap(raw: i32) -> u16 {
    ((raw.clamp(50, 26000) as f64 / 50.).round_ties_even() as u16) * 50
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub dpi: Vec<u16>,
    pub active: u8,
    pub hz: u16,
    // Lift-off distance, ripple, angle snapping, motion sync, sensor mode.
    pub sensor: [u8; 5],
    pub debounce: u8,
    pub dormancy: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Dpi(u8, u16),
    Stage(u8),
    Count(u8),
    Polling(u16),
    Sensor(u8, u8),
    Debounce(u16),
    Dormancy(u16),
}
use Change::*;
impl Change {
    pub fn packet(self, mut config: [u8; 5]) -> Result<Report> {
        let mut r = [9, 0, 0, 0, 0, 0, 0, 0, 0];
        match self {
            Dpi(s @ 1..=6, d @ 50..=26000) if d % 50 == 0 => {
                r[1] = 12;
                r[2] = s - 1;
                r[3..5].copy_from_slice(&(d / 50 - 1).to_le_bytes());
            }
            Stage(_) | Count(_) => {
                if !(1..=6).contains(&config[0]) || config[1] >= config[0] {
                    return Err("Invalid stage configuration".into());
                }
                match self {
                    Stage(s) if s > 0 && s <= config[0] => config[1] = s - 1,
                    Count(n @ 1..=6) => {
                        config[0] = n;
                        config[1] = config[1].min(n - 1);
                    }
                    _ => return Err("Invalid DPI stage".into()),
                }
                r[1] = 11;
                r[2..7].copy_from_slice(&config);
            }
            Polling(h) => {
                r[1] = 13;
                r[2] = RATES
                    .iter()
                    .position(|&v| v == h)
                    .ok_or("Invalid polling rate")? as u8;
            }
            Sensor(k @ 1..=5, v) if v <= 1 || (k == 5 && v == 2) => {
                r[1..4].copy_from_slice(&[10, k, v]);
            }
            Debounce(v @ 1..=30) => r[1..4].copy_from_slice(&[9, 1, v as u8]),
            Dormancy(v @ 15..=1800) => {
                r[1] = 9;
                r[2] = 3;
                r[3..5].copy_from_slice(&v.to_le_bytes());
            }
            _ => return Err("Setting outside supported range".into()),
        }
        Ok(r)
    }
    pub fn matches(self, s: &State) -> bool {
        match self {
            Dpi(n, d) => s.dpi.get(n.wrapping_sub(1) as usize) == Some(&d),
            Stage(n) => s.active == n,
            Count(n) => s.dpi.len() == n as usize,
            Polling(h) => s.hz == h,
            Sensor(k, v) => s.sensor.get(k.wrapping_sub(1) as usize) == Some(&v),
            Debounce(v) => s.debounce as u16 == v,
            Dormancy(v) => s.dormancy == v,
        }
    }
}
pub trait Transport {
    fn check(&mut self) -> Result<()>;
    fn exchange(&mut self, r: Report) -> Result<Vec<u8>>;
    fn send(&mut self, r: Report) -> Result<()>;
    fn delay(&self, ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms))
    }
}
pub fn query(io: &mut impl Transport, cmd: u8, arg: u8) -> Result<Report> {
    for attempt in 1..=4 {
        let reply = io.exchange([9, cmd, arg, 0, 0, 0, 0, 0, 0])?;
        if let Ok(r) = Report::try_from(reply) {
            if r[..2] == [9, cmd]
                && (!(matches!(cmd, 0x89 | 0x8a | 0x8c) || arg != 0) || r[2] == arg)
            {
                return Ok(r);
            }
        }
        if attempt < 4 {
            io.delay(150 * attempt)
        }
    }
    Err(format!("No valid mouse reply ({cmd:02X}/{arg:02X})"))
}
fn config(io: &mut impl Transport) -> Result<[u8; 5]> {
    let r = query(io, 0x8b, 0)?;
    if !(1..=6).contains(&r[2]) || r[3] >= r[2] {
        return Err("Invalid DPI configuration".into());
    }
    Ok([r[2], r[3], r[4], r[5], r[6]])
}
fn word(r: Report) -> u16 {
    u16::from_le_bytes([r[3], r[4]])
}
fn read_dpi(io: &mut impl Transport, index: u8) -> Result<u16> {
    let d = word(query(io, 0x8c, index)?);
    if d >= 520 {
        return Err("Invalid DPI reply".into());
    }
    Ok((d + 1) * 50)
}
fn rate(io: &mut impl Transport) -> Result<u16> {
    RATES
        .get(query(io, 0x8d, 0)?[2] as usize)
        .copied()
        .ok_or("Unknown polling rate".into())
}
pub fn read(io: &mut impl Transport) -> Result<State> {
    io.check()?;
    let [count, index, ..] = config(io)?;
    let dpi = (0..count)
        .map(|i| read_dpi(io, i))
        .collect::<Result<Vec<_>>>()?;
    let hz = rate(io)?;
    let mut sensor = [0; 5];
    for (i, v) in sensor.iter_mut().enumerate() {
        *v = query(io, 0x8a, i as u8 + 1)?[3];
    }
    let debounce = query(io, 0x89, 1)?[3];
    let dormancy = word(query(io, 0x89, 3)?);
    io.check()?;
    Ok(State {
        dpi,
        active: index + 1,
        hz,
        sensor,
        debounce,
        dormancy,
    })
}
pub fn apply(io: &mut impl Transport, c: Change) -> Result<()> {
    io.check()?;
    let cfg = if matches!(c, Stage(_) | Count(_) | Dpi(..)) {
        config(io)?
    } else {
        [0; 5]
    };
    if matches!(c,Dpi(s,_) if s>cfg[0]) {
        return Err("DPI stage is disabled".into());
    }
    let packet = c.packet(cfg)?;
    io.check()?;
    io.send(packet)?;
    let (wanted, got) = match c {
        Dpi(s, v) => (v, read_dpi(io, s - 1)?),
        Stage(n) => (n as u16, config(io)?[1] as u16 + 1),
        Count(n) => (n as u16, config(io)?[0] as u16),
        Polling(v) => {
            io.delay(750);
            (v, rate(io)?)
        }
        Sensor(k, v) => (v as u16, query(io, 0x8a, k)?[3] as u16),
        Debounce(v) => (v, query(io, 0x89, 1)?[3] as u16),
        Dormancy(v) => (v, word(query(io, 0x89, 3)?)),
    };
    io.check()?;
    if wanted != got {
        return Err(format!("Mouse did not confirm {wanted}. Read back {got}."));
    }
    Ok(())
}
