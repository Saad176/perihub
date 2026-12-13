//! Logical pixel interaction rules, shared by the Windows shell and regression tests.
use crate::{
    model::{
        Action::{self, *},
        Model, Request,
    },
    mouse,
    paint::R,
    ui::Frame,
};
#[derive(Default)]
pub struct Input {
    pub over: (i32, i32),
    press: Option<(Action, R, i32, i32)>,
    pub focus: Option<Action>,
}
impl Input {
    pub fn cancel(&mut self, m: &mut Model) {
        self.press = None;
        self.focus = None;
        m.slide = None
    }
    pub fn down(&mut self, m: &mut Model, f: &Frame) -> Option<Request> {
        let hit = f.hit(self.over);
        let action = hit.map(|p| p.1);
        if m.popup.is_some() && (hit.is_none() || m.popup == Some(Info)) {
            m.popup = None;
            self.press = None;
            return None;
        }
        let mut result = None;
        if m.edit.is_some() && !matches!(action,Some(Edit(n))if m.edit.as_ref().unwrap().0==n) {
            result = m.finish_edit(false);
        }
        self.focus = action;
        if let Some((r, a)) = hit {
            let anchor = if let Slide(n) = a {
                m.number(n) as i32
            } else {
                0
            };
            self.press = Some((a, r, self.over.0, anchor));
            if matches!(a, Slide(_) | Scroll) {
                self.motion(m, f, self.over);
            }
        } else {
            self.press = None
        }
        result
    }
    pub fn motion(&mut self, m: &mut Model, f: &Frame, pt: (i32, i32)) -> bool {
        let changed = f.hit(pt) != f.hit(self.over);
        self.over = pt;
        match self.press {
            Some((Scroll, [_, y, _, h], _, _)) => {
                m.scroll =
                    ((pt.1 - y) * (h + f.max_scroll) / h.max(1) - h / 2).clamp(0, f.max_scroll);
                true
            }
            Some((Slide(n), [x, _, w, _], origin, value)) => {
                let new = if n <= 6 {
                    mouse::snap(value + ((pt.0 - origin) as f64 / 4.).round_ties_even() as i32 * 50)
                } else {
                    let min = if n == 9 { 5 } else { 10 };
                    let width = (w - 11).max(1);
                    (min + ((pt.0 - x - 5).clamp(0, width) * (100 - min) + width / 2) / width)
                        as u16
                };
                m.slide = Some((n, new));
                true
            }
            _ => changed,
        }
    }
    pub fn up(&mut self, m: &mut Model, f: &Frame) -> Option<Request> {
        let (a, _, _, _) = self.press.take()?;
        if !matches!(a, Slide(_)) && f.hit(self.over).map(|v| v.1) != Some(a) {
            return None;
        }
        m.act(a)
    }
    pub fn navigate(&mut self, m: &mut Model, f: &Frame, back: bool) -> Option<Request> {
        let r = m.finish_edit(false);
        if f.hits.is_empty() {
            return r;
        }
        let next = match f.hits.iter().position(|v| Some(v.1) == self.focus) {
            Some(i) if back => (i + f.hits.len() - 1) % f.hits.len(),
            Some(i) => (i + 1) % f.hits.len(),
            None => 0,
        };
        self.focus = Some(f.hits[next].1);
        if let Some(a @ Edit(_)) = self.focus {
            m.act(a);
        }
        r
    }
    pub fn step(&mut self, m: &mut Model, d: i32) -> Option<Request> {
        match self.focus? {
            Edit(n @ 1..=6) | Slide(n @ 1..=6) => m.act(Step(n, d * 50)),
            Slide(n @ 9..=10) => {
                let v = (m.number(n) as i32 + d).clamp(if n == 9 { 5 } else { 10 }, 100);
                m.slide = Some((n, v as u16));
                m.act(Slide(n))
            }
            _ => None,
        }
    }
}
