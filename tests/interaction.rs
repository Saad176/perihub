use perihub::{
    input::Input,
    keyboard::{Mode, MODES},
    model::{Action::*, Event::*, Model, Prefs, Request, STYLES},
    mouse::{Change::*, Link::*, State},
    paint::{self, Art, Icon},
    ui,
};
use std::sync::OnceLock;
fn art() -> &'static Art {
    static ART: OnceLock<Art> = OnceLock::new();
    ART.get_or_init(|| Art::load().unwrap())
}
fn state() -> State {
    State {
        dpi: vec![400, 800, 1600, 3200, 6400, 26000],
        active: 2,
        hz: 1000,
        sensor: [0, 1, 0, 1, 1],
        debounce: 8,
        dormancy: 60,
    }
}
fn ready() -> Model {
    let mut m = Model::default();
    m.receive(Devices(1, Some(Receiver), true));
    m.receive(Read(1, Ok(state())));
    m
}
fn draw(m: &Model) -> ui::Frame {
    ui::render(art(), m, 620, 800, 1., (-1, -1), 0.)
}
#[test]
fn old_link_events_ignored() {
    let mut m = ready();
    m.receive(Battery(1, Some(69)));
    m.act(Set(Polling(2000)));
    m.receive(Devices(2, Some(Wired), true));
    m.receive(Applied(1, Ok(())));
    m.receive(Read(1, Ok(state())));
    m.receive(Battery(1, Some(88)));
    assert!(m.battery.is_none() && m.state.is_none() && m.pending.is_none());
    m.receive(Battery(2, Some(71)));
    assert_eq!(m.battery, Some(71));
    m.receive(Devices(3, None, true));
    assert!(m.battery.is_none() && m.keyboard());
}
#[test]
fn missing_mouse_blocks_writes_and_recovers() {
    let mut m = ready();
    m.receive(Read(1, Err("asleep".into())));
    assert_eq!(m.act(Set(Stage(1))), None);
    m.receive(Read(1, Ok(state())));
    assert_eq!(m.act(Set(Stage(1))), Some(Request::Write(1, Stage(1))))
}
#[test]
fn pending_selection_resolved_by_readback() {
    let mut m = ready();
    assert!(m.act(Set(Polling(1000))).is_none());
    assert_eq!(
        m.act(Set(Polling(4000))),
        Some(Request::Write(1, Polling(4000)))
    );
    assert!(m.act(Set(Polling(8000))).is_none());
    m.act(Device(true));
    m.receive(Applied(1, Err("mismatch".into())));
    assert_eq!(m.state.unwrap().hz, 1000);
    assert!(m.msg.contains("mismatch"))
}
#[test]
fn tab_switch_does_not_write() {
    let mut m = ready();
    for i in 0..4 {
        assert_eq!(m.act(Tab(i)), None)
    }
    assert_eq!(m.prefs.tab, 3)
}
#[test]
fn edit_and_arrow_steps() {
    let mut m = ready();
    m.act(Edit(2));
    for c in "1260".chars() {
        m.type_digit(c)
    }
    assert_eq!(m.finish_edit(true), Some(Request::Write(1, Dpi(2, 1250))));
    m.receive(Applied(1, Ok(())));
    assert_eq!(m.number(2), 1250);
    assert_eq!(m.act(Step(2, -50)), Some(Request::Write(1, Dpi(2, 1200))));
}
#[test]
fn timing_requires_apply() {
    let mut m = ready();
    m.act(Edit(8));
    m.type_digit('8');
    assert_eq!(m.finish_edit(false), None);
    assert_eq!(m.act(Apply(8)), None);
    m.act(Edit(8));
    m.type_digit('6');
    m.type_digit('1');
    assert_eq!(m.finish_edit(true), Some(Request::Write(1, Dormancy(61))))
}
#[test]
fn settings_survive_restart() {
    for mode in MODES {
        for i in 0..STYLES.len() {
            let mut m = ready();
            m.act(Device(true));
            m.act(Tab(3));
            m.act(Tray);
            m.act(Style(i));
            m.act(Effect(mode));
            m.act(Custom(0x123abc));
            let p = m.prefs;
            let restored =
                Prefs::load(|path| p.entries().into_iter().find(|e| e.0 == path).unwrap().1);
            assert_eq!(restored, p)
        }
    }
}
#[test]
fn corrupt_settings() {
    let p = Prefs::load(|path| {
        match path {
            "keyboard/brightness" => "-75",
            "keyboard/speed" => "200",
            "mouse/combine_tray_icons" => "true",
            _ => "invalid",
        }
        .into()
    });
    assert_eq!(p.lighting.mode, Mode::Onboard);
    assert_eq!(p.lighting.color, 0x4caceb);
    assert_eq!(
        (p.lighting.brightness, p.lighting.speed, p.style),
        (5, 100, 1)
    )
}
#[test]
fn remembered_lighting_after_error_and_hotplug() {
    let mut m = ready();
    let r = m.act(Effect(Mode::Wave));
    let l = m.prefs.lighting;
    assert_eq!(r, Some(Request::Light(l)));
    m.receive(Lighting(l, Err("failure".into())));
    assert!(m.failed_light);
    m.receive(Devices(1, Some(Receiver), false));
    m.receive(Devices(1, Some(Receiver), true));
    assert_eq!(m.prefs.lighting, l);
    m.act(Effect(Mode::Onboard));
    m.receive(Lighting(l, Err("stale".into())));
    assert!(!m.failed_light);
    assert_eq!(m.prefs.lighting.mode, Mode::Onboard)
}
#[test]
fn dpi_drag_no_jump_one_write() {
    let mut m = ready();
    let f = draw(&m);
    let mut input = Input::default();
    input.motion(&mut m, &f, (495, 447));
    assert_eq!(input.down(&mut m, &f), None);
    assert_eq!(m.number(1), 400);
    assert_eq!(input.up(&mut m, &f), None);
    input.down(&mut m, &f);
    input.motion(&mut m, &f, (499, 447));
    assert_eq!(m.number(1), 450);
    assert!(m.pending.is_none());
    assert_eq!(input.up(&mut m, &f), Some(Request::Write(1, Dpi(1, 450))));
    assert_eq!(input.up(&mut m, &f), None)
}
#[test]
fn empty_and_keyboard_only() {
    let mut m = Model::default();
    assert!(!draw(&m)
        .hits
        .iter()
        .any(|(_, a)| matches!(a, Device(_) | Tab(_) | Effect(_))));
    m.receive(Devices(0, None, true));
    let f = draw(&m);
    assert!(f.hits.iter().any(|(_, a)| *a == Device(true)));
    assert!(!f
        .hits
        .iter()
        .any(|(_, a)| matches!(a, Device(false) | Slide(_))));
}
#[test]
fn only_visible_stages_interactive() {
    let mut m = ready();
    m.state.as_mut().unwrap().dpi.truncate(3);
    let f = draw(&m);
    assert!(!f
        .hits
        .iter()
        .any(|(_, a)| matches!(a, Edit(4..=6) | Slide(4..=6))));
    m.act(Counts);
    let f = draw(&m);
    assert_eq!(f.hits.len(), 6);
    assert!(f.hits.iter().all(|(_, a)| matches!(a, Set(Count(_)))))
}
#[test]
fn scrolling_and_scale_bounds() {
    let mut m = ready();
    for scale in [1., 1.25, 1.5, 2.] {
        for k in [false, true] {
            m.act(Device(k));
            m.act(Effect(Mode::Rainbow));
            for scroll in [0, 1000] {
                m.scroll = scroll;
                let f = ui::render(
                    art(),
                    &m,
                    (620. * scale) as u32,
                    (640. * scale) as u32,
                    scale,
                    (-1, -1),
                    0.,
                );
                assert!(f.max_scroll > 0);
                for (r, a) in &f.hits {
                    let [x, y, w, h] = *r;
                    assert!(
                        x >= 0 && x + w <= 620 && y >= 0 && y + h <= 640,
                        "{a:?} {r:?}"
                    );
                }
                if scroll > 0 {
                    assert!(f
                        .hits
                        .iter()
                        .any(|(_, a)| *a == if k { Slide(10) } else { Counts }));
                }
            }
        }
    }
}
#[test]
fn popup_options_and_modes() {
    let mut m = ready();
    m.act(Tray);
    m.act(Styles);
    assert_eq!(draw(&m).hits.len(), 3);
    m.act(Device(true));
    m.act(Effect(Mode::Static));
    let f = draw(&m);
    assert!(f.hits.iter().any(|e| e.1 == Slide(9)));
    assert!(!f.hits.iter().any(|e| e.1 == Slide(10)));
    assert_eq!(
        f.hits.iter().filter(|e| matches!(e.1, Effect(_))).count(),
        9
    )
}
#[test]
fn tray_rejects_nonadjacent_and_overflow() {
    let bar = [0, 960, 1920, 1000];
    let a = [1300, 960, 1332, 1000];
    let b = [1334, 960, 1366, 1000];
    assert_eq!(paint::adjacent(b, a, bar, 4), Some([1300, 960, 66, 40]));
    for bad in [
        [1338, 960, 1370, 1000],
        [1334, 920, 1366, 960],
        [1330, 960, 1362, 1000],
        [1334, 965, 1366, 1005],
    ] {
        assert_eq!(paint::adjacent(a, bad, bar, 4), None)
    }
}
#[test]
fn combined_widget_ignores_overflow_arrow_and_recovers_in_either_order() {
    // Measured at 125% scaling. Explorer reports the button even for a
    // hidden icon when the overflow flyout is closed.
    let tray = [2174, 1380, 2560, 1440];
    let arrow = [2173, 1380, 2213, 1440];
    let a = [2213, 1380, 2253, 1440];
    let b = [2253, 1380, 2293, 1440];
    let popup = [2200, 1260, 2250, 1310];
    let layout = |slots| paint::widget_area(slots, None, tray, false, 5);
    for hidden in [Some(arrow), Some(popup), None] {
        for i in 0..2 {
            let mut slots = [hidden; 2];
            slots[i] = Some(a);
            let compact = layout(slots).unwrap();
            assert_eq!(compact.single, Some(i));
            assert_eq!(compact.bounds, [2213, 1380, 40, 60]);
            slots[1 - i] = Some(b);
            let wide = layout(slots).unwrap();
            assert_eq!(wide.single, None);
            assert_eq!(wide.bounds, [2213, 1380, 80, 60]);
        }
    }
    assert_eq!(layout([Some(arrow); 2]), None);
    assert_eq!(layout([Some(a); 2]), None);
    let with_gap = layout([Some(a), Some([2293, 1380, 2333, 1440])]).unwrap();
    assert_eq!(with_gap.single, Some(0));
    let shared = paint::widget_area([Some(a), Some(b)], Some(a), tray, false, 5).unwrap();
    assert_eq!(shared.single, Some(1));
    let mirrored =
        paint::widget_area([Some(a), Some(b)], None, [2000, 1380, 2293, 1440], true, 5).unwrap();
    assert_eq!(mirrored.single, Some(0));
}

#[test]
fn tray_renders_numbers() {
    for size in [16, 20, 24, 32, 48, 64] {
        for v in [0, 9, 10, 75, 99, 100] {
            for number in [true, false] {
                let icon = paint::icon(art(), Icon::Charge(v, number), size);
                assert!(icon.pixels().iter().any(|px| px.alpha() > 100))
            }
            let widget = paint::widget(art(), size * 4, size * 2, v, size as f32 / 16.);
            assert!(widget.pixels().iter().any(|px| px.alpha() > 100));
            for value in [Some(v), None] {
                let compact =
                    paint::compact_widget(art(), size * 2, size * 3, value, size as f32 / 16.);
                let icon = paint::icon(art(), Icon::Compact(value), size);
                for image in [compact, icon] {
                    let (top, bottom) = image.pixels().split_at(image.pixels().len() / 2);
                    assert!(top.iter().any(|px| px.alpha() > 100));
                    assert!(bottom.iter().any(|px| px.alpha() > 100));
                }
            }
        }
    }
}
#[test]
fn demo_only_uses_simulated_state() {
    let mut m = Model::demo();
    for a in [
        Set(Count(1)),
        Set(Count(5)),
        Set(Dpi(4, 2100)),
        Set(Stage(4)),
        Set(Polling(8000)),
        Effect(Mode::Rainbow),
        Scan,
        Refresh,
    ] {
        let r = m.act(a).unwrap();
        m.simulate(r);
    }
    let s = m.state.unwrap();
    assert_eq!(s.dpi.len(), 5);
    assert_eq!(s.active, 4);
    assert_eq!(s.dpi[3], 2100);
    assert_eq!(s.hz, 8000);
    assert!(m.pending.is_none());
    let mut live = ready();
    let r = live.act(Set(Count(1))).unwrap();
    live.simulate(r);
    assert_eq!(live.state.unwrap().dpi.len(), 6);
}
#[test]
fn incremental_lighting_matches_full_redraw() {
    let mut m = ready();
    m.act(Device(true));
    m.act(Effect(Mode::Rainbow));
    m.scroll = 90;
    let render = |t| {
        let mut f = ui::render(art(), &m, 775, 800, 1.25, (-1, -1), t);
        for p in f.bitmap.data_mut().chunks_exact_mut(4) {
            p.swap(0, 2)
        }
        f
    };
    let mut a = render(0.);
    assert!(a.animate_bgra(&m, 1.25, 1.).is_some());
    let b = render(1.);
    assert_eq!(
        a.bitmap
            .data()
            .iter()
            .zip(b.bitmap.data())
            .filter(|(x, y)| x != y)
            .count(),
        0
    );
}
