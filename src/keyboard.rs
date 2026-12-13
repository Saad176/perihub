//! K95 RGB Platinum lighting. Keep packet order and the ANSI mapping from 0.6.16.
use std::f64::consts::{FRAC_PI_2, TAU};
pub type Packet = [u8; 65];
pub type Frame = [[u8; 3]; 168];
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Onboard,
    SoftRainbow,
    Static,
    Breathe,
    Rainbow,
    Wave,
    Spectrum,
    Twinkle,
    Off,
}
use Mode::*;
pub const MODES: [Mode; 9] = [
    Onboard,
    SoftRainbow,
    Static,
    Breathe,
    Rainbow,
    Wave,
    Spectrum,
    Twinkle,
    Off,
];
impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Onboard => "Onboard",
            SoftRainbow => "Soft Rainbow",
            Static => "Static",
            Breathe => "Breathe",
            Rainbow => "Rainbow",
            Wave => "Wave",
            Spectrum => "Spectrum",
            Twinkle => "Twinkle",
            Off => "Off",
        }
    }
    pub fn key(self) -> String {
        self.label().replace(' ', "_").to_ascii_lowercase()
    }
    pub fn animated(self) -> bool {
        !matches!(self, Onboard | Off | Static)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lighting {
    pub mode: Mode,
    pub color: u32,
    pub brightness: u8,
    pub speed: u8,
}
impl Default for Lighting {
    fn default() -> Self {
        Self {
            mode: Onboard,
            color: 0x4caceb,
            brightness: 80,
            speed: 50,
        }
    }
}
fn hsv(h: f64, s: f64, b: f64) -> [u8; 3] {
    let x = h.rem_euclid(1.) * 6.;
    let f = x.fract();
    let (p, q, t) = (1. - s, 1. - s * f, 1. - s * (1. - f));
    (match x as u8 {
        0 => [1., t, p],
        1 => [q, 1., p],
        2 => [p, 1., t],
        3 => [p, q, 1.],
        4 => [t, p, 1.],
        _ => [1., p, q],
    })
    .map(|v| (v * 255. * b).round_ties_even() as u8)
}
impl Lighting {
    pub fn frame(self, elapsed: f64) -> Frame {
        let [_, r, g, bl] = self.color.to_be_bytes();
        let b = f64::from(self.brightness) / 100.;
        let t = elapsed * (f64::from(self.speed) / 50.);
        let pulse = |x: f64| 0.08 + 0.92 * (0.5 + 0.5 * x.sin());
        let rgb =
            |strength: f64| [r, g, bl].map(|v| (v as f64 * b * strength).round_ties_even() as u8);
        match self.mode {
            Onboard | Off => [[0; 3]; 168],
            Static => [rgb(1.); 168],
            Breathe => {
                [[r, g, bl].map(|v| {
                    (v as f64 * (b * pulse(t * TAU / 3. - FRAC_PI_2))).round_ties_even() as u8
                }); 168]
            }
            Spectrum => [hsv(t / 8., 1., b); 168],
            Wave => std::array::from_fn(|i| rgb(pulse(i as f64 * TAU / 52. - t * TAU / 3.))),
            Rainbow => std::array::from_fn(|i| hsv(i as f64 / 168. + t / 7., 1., b)),
            SoftRainbow => std::array::from_fn(|i| hsv(i as f64 / 210. + t / 14., 0.58, b)),
            Twinkle => std::array::from_fn(|i| {
                let n = ((i as u64 * 1103515245) ^ ((t * 9.) as u64).wrapping_mul(12345)) & 0xffff;
                rgb(if n % 29 == 0 { 1. } else { 0.1 })
            }),
        }
    }
}
fn packet(header: &[u8]) -> Packet {
    let mut data = [0; 65];
    data[1..=header.len()].copy_from_slice(header);
    data
}
pub fn restore() -> Packet {
    packet(&[7, 4, 1])
}
pub fn setup() -> [Packet; 7] {
    let mut out = [[0; 65]; 7];
    out[0] = packet(&[7, 4, 2]);
    out[1] = packet(&[7, 5, 2, 0, 3]);
    out[2] = packet(&[7, 5, 8, 0, 1]);
    let mut id = 0;
    for p in &mut out[3..] {
        *p = packet(&[7, 0x40, 30]);
        for pair in p[5..].chunks_exact_mut(2) {
            while [
                0x31, 0x3f, 0x41, 0x42, 0x51, 0x53, 0x55, 0x6f, 0x7e, 0x7f, 0x80, 0x81,
            ]
            .contains(&id)
            {
                id += 1;
            }
            pair.copy_from_slice(&[id, 0xc0]);
            id += 1;
        }
    }
    out
}
pub fn packets(frame: &Frame) -> [Packet; 12] {
    let mut out = [[0; 65]; 12];
    for c in 0..3 {
        for (i, chunk) in frame.chunks(60).enumerate() {
            let p = &mut out[c * 4 + i];
            *p = packet(&[0x7f, i as u8 + 1, chunk.len() as u8]);
            for (v, pixel) in p[5..].iter_mut().zip(chunk) {
                *v = pixel[c]
            }
        }
        out[c * 4 + 3] = packet(&[7, 0x28, c as u8 + 1, 3, if c == 2 { 2 } else { 1 }]);
    }
    out
}
