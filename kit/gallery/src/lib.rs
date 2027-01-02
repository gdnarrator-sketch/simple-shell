//! Every piece of glass in the kit. Copy from here.
use sse::*;

const PAGES: [(&str, &str); 4] = [("layers", "Kinds"), ("mouse-pointer", "Buttons"), ("sliders-horizontal", "Controls"), ("message-square", "Pop-up")];
const KINDS: [(Glass, &str, &str); 4] = [(Glass::Menu, "Menu", "For everything with words"), (Glass::Clear, "Clear", "A few large symbols"), (Glass::Dock, "Dock", "Clear, and takes on color"), (Glass::Control, "Control", "Smoky, with white words")];

struct Gallery {
    page: usize,
    /// Where the lens lies, and from where it is being dragged
    lens: (f32, f32),
    grip: Option<(f32, f32)>,
    sound: f32,
    wifi: bool,
    ask: bool,
    said: String,
}
impl Default for Gallery {
    fn default() -> Gallery {
        Gallery { page: 0, lens: (420., 330.), grip: None, sound: 0.6, wifi: true, ask: false, said: "Nothing clicked yet".into() }
    }
}
/// Something worth looking at through glass.
fn scene(ui: &mut Ui, w: f32, h: f32) {
    ui.shade(area(0., 0., w, h), 0., Color::hex(0x3a1c71), Color::hex(0xff7e5f));
    for i in 0..26 {
        let t = i as f32;
        let (x, y) = ((t * 137.5) % w, (t * 89.3) % h);
        let c = [0xffd166, 0x06d6a0, 0x118ab2, 0xef476f, 0xf8f9fa][i % 5];
        ui.circle(x, y, 18. + (t * 7.) % 46., Color::hex(c).alpha(0.85))
    }
    for i in 0..9 {
        let y = i as f32 * h / 8.;
        ui.line(&[(0., y), (w * 0.35, y - 60.), (w * 0.7, y + 50.), (w, y - 30.)], 2., Color::WHITE.alpha(0.5))
    }
}
impl App for Gallery {
    fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) {
        scene(ui, w, h);
        ui.glass_sidebar(10, area(14., 14., 180., h - 28.), &PAGES, &mut self.page);
        let (x, r) = (214., w - 14.);
        match self.page {
            0 => {
                let cw = (r - x - 14.) / 2.;
                for (i, (kind, name, what)) in KINDS.iter().enumerate() {
                    let a = area(x + (i % 2) as f32 * (cw + 14.), 14. + (i / 2) as f32 * 134., cw, 120.);
                    ui.glass_card(a, *kind, |ui, a| {
                        let ink = ui.glass_ink(*kind);
                        ui.text(area(a.x, a.y, a.w, 26.), name, Font::new(20.).bold(), ink, Side::Left);
                        ui.text(area(a.x, a.y + 30., a.w, 20.), what, Font::new(13.), ink.alpha(0.75), Side::Left);
                    })
                }
                // a lens that follows the mouse
                let a = area(self.lens.0, self.lens.1, 150., 150.);
                let t = ui.touch(30, a);
                let p = ui.pointer();
                if t.held && self.grip.is_none() { self.grip = Some((p.0 - a.x, p.1 - a.y)) }
                if !ui.down() { self.grip = None }
                if let Some(g) = self.grip { self.lens = ((p.0 - g.0).clamp(0., w - 150.), (p.1 - g.1).clamp(0., h - 150.)) }
                let held = ui.ease(31, self.grip.is_some() as u32 as f32, 14.);
                ui.glass_held(a, 46., Glass::Clear, Color::CLEAR, held);
                ui.symbol("move", a.x + 75., a.y + 75., 30., ui.glass_ink(Glass::Clear));
            }
            1 => {
                for (i, (kind, name, _)) in KINDS.iter().enumerate() {
                    let y = 20. + i as f32 * 56.;
                    if ui.glass_button(40 + i as u32 * 10, area(x, y, 120., 36.), name, *kind, false) { self.said = format!("{name}, the button") }
                    if ui.glass_tool(41 + i as u32 * 10, area(x + 134., y, 36., 36.), "heart", *kind) { self.said = format!("{name}, the heart") }
                    if let Some(n) = ui.glass_tools(42 + i as u32 * 10, area(x + 184., y, 200., 36.), &["share", "copy", "trash-2"], *kind) { self.said = format!("{name}, symbol {}", n + 1) }
                }
                if ui.glass_button(90, area(x, 250., 170., 36.), "The main one", Glass::Menu, true) { self.said = "The main one".into() }
                ui.glass_tinted(area(x + 184., 250., 200., 36.), 18., Glass::Menu, Color::hex(0xff375f).alpha(0.45));
                ui.text(area(x + 184., 250., 200., 36.), "Tinted", Font::new(13.).medium(), Color::WHITE, Side::Middle);
                ui.glass_card(area(x, 306., r - x, 60.), Glass::Menu, |ui, a| { ui.text(a, &self.said, Font::new(14.), ui.glass_ink(Glass::Menu), Side::Left); })
            }
            2 => {
                let ink = ui.glass_ink(Glass::Control);
                let a = area(x, 14., 300., 64.);
                ui.glass(a, 32., Glass::Control);
                ui.symbol("wifi", a.x + 32., a.y + 32., 22., ink);
                ui.text(area(a.x + 60., a.y, 150., a.h), "Wi-Fi", Font::new(14.).medium(), ink, Side::Left);
                ui.toggle(100, a.x + a.w - 18., a.y + 32., &mut self.wifi);
                let a = area(x, 92., 300., 84.);
                ui.glass(a, 26., Glass::Control);
                ui.text(area(a.x + 18., a.y + 10., 200., 22.), "Sound", Font::new(14.).medium(), ink, Side::Left);
                ui.symbol("volume-2", a.x + 30., a.y + 54., 20., ink);
                ui.slider(101, area(a.x + 52., a.y + 42., a.w - 74., 24.), &mut self.sound);
                // a list that runs under a bar
                let list = area(x + 318., 14., r - x - 318., h - 28.);
                if list.w > 120. {
                    ui.fill(list, 18., ui.tone(Tone::Window));
                    ui.scroll(102, list, 40. * 34. + 60., |ui, y| for i in 0..40 {
                        let c = [0xef476f, 0xffd166, 0x06d6a0, 0x118ab2][i % 4];
                        ui.fill(area(list.x + 14., y + 58. + i as f32 * 34., 24., 24.), 7., Color::hex(c));
                        ui.text(area(list.x + 48., y + 56. + i as f32 * 34., list.w - 60., 28.), &format!("Row {}", i + 1), Font::new(13.), ui.ink(), Side::Left);
                    });
                    let bar = area(list.x + 8., list.y + 8., list.w - 16., 40.);
                    ui.glass(bar, 20., Glass::Menu);
                    ui.text(bar, "Scroll me", Font::new(13.).bold(), ui.glass_ink(Glass::Menu), Side::Middle);
                }
            }
            _ => {
                if ui.glass_button(110, area(x, 20., 170., 36.), "Ask something", Glass::Menu, true) { self.ask = true }
                ui.glass_card(area(x, 72., r - x, 60.), Glass::Menu, |ui, a| { ui.text(a, &self.said, Font::new(14.), ui.glass_ink(Glass::Menu), Side::Left); })
            }
        }
        let said = &mut self.said;
        ui.glass_popup(120, &mut self.ask, area(w / 2. - 135., h / 2. - 90., 270., 180.), |ui, a, open| {
            let ink = ui.glass_ink(Glass::Menu);
            ui.para(area(a.x, a.y, a.w, 40.), "Do you like this glass?", Font::new(16.).bold(), ink);
            ui.para(area(a.x, a.y + 34., a.w, 60.), "It bends and blurs what lies under it, and the app never sees what that is.", Font::new(13.), ink.alpha(0.8));
            let bw = (a.w - 8.) / 2.;
            if ui.glass_button(121, area(a.x, a.y + a.h - 30., bw, 30.), "Not yet", Glass::Menu, false) { *said = "Not yet".into(); *open = false }
            if ui.glass_button(122, area(a.x + bw + 8., a.y + a.h - 30., bw, 30.), "Yes", Glass::Menu, true) { *said = "Yes!".into(); *open = false }
        });
    }
}
sse::start!(Gallery);
