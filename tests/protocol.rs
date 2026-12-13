use perihub::mouse::{Change::*, *};
use std::collections::VecDeque;
#[derive(Default)]
struct Fake {
    replies: VecDeque<Vec<u8>>,
    sent: Vec<Report>,
    queries: Vec<Report>,
    checks: u8,
    disconnect: u8,
}
impl Transport for Fake {
    fn check(&mut self) -> Result<()> {
        self.checks += 1;
        if self.checks == self.disconnect {
            Err("transport changed".into())
        } else {
            Ok(())
        }
    }
    fn exchange(&mut self, p: Report) -> Result<Vec<u8>> {
        self.queries.push(p);
        self.replies
            .pop_front()
            .ok_or_else(|| "no more data".into())
    }
    fn send(&mut self, p: Report) -> Result<()> {
        self.sent.push(p);
        Ok(())
    }
    fn delay(&self, _: u64) {}
}
fn reply(cmd: u8, arg: u8, value: u16) -> Vec<u8> {
    vec![9, cmd, arg, value as u8, (value >> 8) as u8, 0, 0, 0, 0]
}
fn feed(frames: Vec<Vec<u8>>) -> Fake {
    Fake {
        replies: frames.into(),
        ..Default::default()
    }
}
#[test]
fn wired_priority() {
    use Link::*;
    assert_eq!(
        select([(Receiver, 0), (Wired, 1)]).unwrap(),
        Some((Wired, 1))
    );
    assert_eq!(select([(Receiver, 0)]).unwrap(), Some((Receiver, 0)));
    assert!(select([(Wired, 1), (Wired, 2)]).is_err());
    assert!(select([(Receiver, 1), (Receiver, 2)]).is_err())
}
#[test]
fn strict_identity() {
    for (pid, l) in [(0x522c, Link::Receiver), (0x622c, Link::Wired)] {
        assert_eq!(identify(0x93a, pid, 3, 0xff05, "sc900pro"), Some(l));
        assert_eq!(identify(0x93a, pid, 2, 0xff05, "SC900PRO"), None);
        assert_eq!(identify(0x93a, pid, 3, 0xff05, "SC900"), None);
        assert_eq!(identify(0x93a, pid, 3, 0xff04, "SC900PRO"), None);
        assert_eq!(identify(0x1234, pid, 3, 0xff05, "SC900PRO"), None)
    }
}
#[test]
fn battery_all_bytes() {
    let mut b = [0; 33];
    b[0] = 9;
    for n in 0..=255 {
        b[1] = n;
        assert_eq!(battery(&b), ((n & 127) <= 100).then_some(n & 127))
    }
    b[1] = 0xcc;
    assert_eq!(battery(&b), Some(76));
    assert_eq!(battery(&b[..9]), None);
    b[0] = 8;
    assert_eq!(battery(&b), None);
    assert_eq!(battery(&[]), None)
}
#[test]
fn all_dpis() {
    for n in 1..=6 {
        for v in (50..=26000).step_by(50) {
            let p = Dpi(n, v).packet([0; 5]).unwrap();
            assert_eq!(p[..3], [9, 12, n - 1]);
            assert_eq!((u16::from_le_bytes([p[3], p[4]]) + 1) * 50, v);
            assert_eq!(p[5..], [0; 4])
        }
    }
}
#[test]
fn invalid_inputs_never_write() {
    for bad in [
        Dpi(0, 400),
        Dpi(7, 400),
        Dpi(1, 0),
        Dpi(1, 799),
        Dpi(1, 26050),
        Stage(0),
        Stage(4),
        Count(7),
        Count(0),
        Polling(300),
        Sensor(1, 2),
        Sensor(5, 3),
        Sensor(0, 1),
        Debounce(0),
        Debounce(31),
        Dormancy(14),
        Dormancy(1801),
    ] {
        let mut d = feed(vec![reply(0x8b, 3, 0)]);
        assert!(apply(&mut d, bad).is_err());
        assert!(d.sent.is_empty())
    }
}
#[test]
fn stage_preserves_opaque_bytes() {
    let cfg = [6, 5, 0x33, 0x44, 0x55];
    assert_eq!(
        Stage(3).packet(cfg).unwrap(),
        [9, 11, 6, 2, 0x33, 0x44, 0x55, 0, 0]
    );
    assert_eq!(
        Count(2).packet(cfg).unwrap(),
        [9, 11, 2, 1, 0x33, 0x44, 0x55, 0, 0]
    );
}
#[test]
fn retries_wrong_first_stage() {
    let good = reply(0x8c, 0, 7);
    let mut d = feed(vec![
        reply(0x8c, 5, 7),
        vec![9],
        reply(0x8b, 0, 0),
        good.clone(),
    ]);
    assert_eq!(query(&mut d, 0x8c, 0).unwrap().to_vec(), good);
    assert_eq!(d.queries.len(), 4)
}
#[test]
fn retries_are_bounded() {
    let mut d = feed(vec![vec![]; 5]);
    assert!(query(&mut d, 0x8b, 0).is_err());
    assert_eq!(d.queries.len(), 4)
}
#[test]
fn rates_and_readback() {
    for (code, hz) in [1000, 500, 250, 125, 2000, 4000, 8000]
        .into_iter()
        .enumerate()
    {
        let mut d = feed(vec![reply(0x8d, code as u8, 0)]);
        apply(&mut d, Polling(hz)).unwrap();
        assert_eq!(d.sent, [[9, 13, code as u8, 0, 0, 0, 0, 0, 0]])
    }
}
#[test]
fn verified_writes() {
    for (c, resp, bytes) in [
        (Dpi(2, 26000), reply(0x8c, 1, 519), [9, 12, 1, 7, 2]),
        (Stage(2), reply(0x8b, 3, 1), [9, 11, 3, 1, 0]),
        (Count(2), reply(0x8b, 2, 0), [9, 11, 2, 0, 0]),
        (Debounce(30), reply(0x89, 1, 30), [9, 9, 1, 30, 0]),
        (Dormancy(1800), reply(0x89, 3, 1800), [9, 9, 3, 8, 7]),
        (Sensor(5, 2), reply(0x8a, 5, 2), [9, 10, 5, 2, 0]),
    ] {
        let mut d = feed(vec![resp]);
        if matches!(c, Dpi(..) | Stage(_) | Count(_)) {
            d.replies.push_front(reply(0x8b, 3, 0))
        }
        apply(&mut d, c).unwrap();
        assert_eq!(d.sent.len(), 1);
        assert_eq!(d.sent[0][..5], bytes);
    }
}
#[test]
fn incorrect_readback() {
    for sub in 1..=5 {
        let mut d = feed(vec![reply(0x8a, sub, 0)]);
        assert!(apply(&mut d, Sensor(sub, 1))
            .unwrap_err()
            .contains("did not confirm"));
    }
}
#[test]
fn transport_switches() {
    for check in 1..=3 {
        let mut d = feed(vec![reply(0x8a, 1, 1)]);
        d.disconnect = check;
        assert!(apply(&mut d, Sensor(1, 1)).is_err());
        assert_eq!(d.sent.len(), usize::from(check == 3))
    }
}
#[test]
fn invalid_dpi_or_stage_data() {
    for cfg in [
        reply(0x8b, 0, 0),
        reply(0x8b, 7, 0),
        reply(0x8b, 1, 1),
        reply(0x8b, 1, 0),
    ] {
        let mut d = feed(vec![cfg, reply(0x8c, 0, 65535)]);
        assert!(read(&mut d).is_err());
        assert!(d.sent.is_empty());
    }
}
#[test]
fn full_state_is_read_only() {
    let mut d = feed(vec![
        reply(0x8b, 2, 1),
        reply(0x8c, 0, 7),
        reply(0x8c, 1, 15),
        reply(0x8d, 6, 0),
        reply(0x8a, 1, 0),
        reply(0x8a, 2, 1),
        reply(0x8a, 3, 0),
        reply(0x8a, 4, 1),
        reply(0x8a, 5, 2),
        reply(0x89, 1, 8),
        reply(0x89, 3, 600),
    ]);
    let s = read(&mut d).unwrap();
    assert_eq!(
        s,
        State {
            dpi: vec![400, 800],
            active: 2,
            hz: 8000,
            sensor: [0, 1, 0, 1, 2],
            debounce: 8,
            dormancy: 600
        }
    );
    assert!(d.sent.is_empty());
    assert_eq!(d.queries.len(), 11)
}
