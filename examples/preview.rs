//! Fixture-only previews. Never opens a device or changes preferences.
use perihub::{keyboard::Mode, model::*, mouse::*, paint::Art, ui};
fn main() {
    let art = Art::load().unwrap();
    let mut m = Model::default();
    std::fs::create_dir_all("target/previews").unwrap();
    let save = |name: &str, m: &Model| {
        let f = ui::render(&art, m, 620, 800, 1., (-1, -1), 1.);
        f.bitmap
            .save_png(format!("target/previews/{name}.png"))
            .unwrap();
    };
    save("empty", &m);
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
    m.prefs.tray = true;
    for (i, t) in TABS.iter().enumerate() {
        m.act(Action::Tab(i));
        save(t, &m);
    }
    m.act(Action::Device(true));
    save("keyboard", &m);
    m.act(Action::Effect(Mode::SoftRainbow));
    m.receive(Event::Lighting(m.prefs.lighting, Ok(())));
    save("rainbow", &m);
}
