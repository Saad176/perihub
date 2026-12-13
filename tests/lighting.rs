use perihub::keyboard::*;
#[test]
fn matches_python_0616_usb_trace() {
    let expected = include_bytes!("data/k95.bin");
    let mut actual = setup().concat();
    for mode in MODES[1..].iter().copied() {
        for t in [0., 0.125, 1.5, 8.25] {
            let l = Lighting {
                mode,
                ..Default::default()
            };
            actual.extend(packets(&l.frame(t)).concat());
        }
    }
    assert_eq!(actual.len(), expected.len());
    for (i, (a, b)) in actual.iter().zip(expected).enumerate() {
        assert_eq!(a, b, "byte {i}")
    }
}
#[test]
fn restore_command() {
    assert_eq!(restore()[..4], [0, 7, 4, 1]);
    assert_eq!(restore()[4..], [0; 61])
}
#[test]
fn animation_changes() {
    for mode in MODES.into_iter().filter(|m| m.animated()) {
        let l = Lighting {
            mode,
            ..Default::default()
        };
        assert_ne!(l.frame(0.), l.frame(1.));
    }
}
