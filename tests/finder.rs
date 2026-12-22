//! Drives the real Finder view with synthetic input against a scratch folder.
use simple_shell::config::Config;
use simple_shell::gfx::*;
use simple_shell::icons::IconStore;
use simple_shell::sys::*;
use simple_shell::theme::Theme;
use simple_shell::ui::*;
use simple_shell::views::finder::Finder;
use std::path::PathBuf;
use std::time::Duration;

struct Rig {
    f: Finder,
    cx: Cx,
    c: Canvas,
    m: Mem,
    i: Input,
}
impl Rig {
    fn new(d: &PathBuf) -> Rig {
        let cfg = Config { reduce_motion: true, ..Default::default() };
        let th = Theme::new(&cfg);
        let wall = Backdrop::new(&std::sync::Arc::new(Pixmap::new(64, 40).unwrap()), 0., 0., 4.);
        let cx = Cx { th, cfg, sys: Sys::default(), cmds: vec![], icons: IconStore::new(|| {}), wall, walls: Default::default(), screen: (1440., 900.), scale: 1., picture: None, runner: None, mods: Default::default() };
        let mut r = Rig { f: Finder::new(&d.to_string_lossy()), cx, c: Canvas::new(1048, 688, 1.), m: Mem::default(), i: Input { focused: true, ..Default::default() } };
        r.settle();
        r
    }
    fn frame(&mut self) {
        let bd = self.cx.wall.clone();
        let mut ui = Ui::new(&mut self.c, &self.i, &mut self.m, &mut self.cx, 0.02, bd);
        self.f.draw(&mut ui, 1048., 688.);
        ui.finish();
        self.i.end();
    }
    fn settle(&mut self) {
        for _ in 0..90 {
            self.frame();
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fn key(&mut self, k: Key) {
        self.i.keys.push(k);
        self.frame()
    }
    fn typed(&mut self, s: &str) {
        for c in s.chars() {
            self.i.text.push(c);
            self.frame()
        }
    }
}
fn scratch(n: &str, files: &[&str]) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ss-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in files {
        std::fs::write(d.join(f), f).unwrap()
    }
    d
}
fn names(d: &PathBuf) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into()).collect();
    v.sort();
    v
}

#[test]
fn enter_renames_once_and_only_the_selected_file() {
    let d = scratch("rename", &["archive.zip", "budget.xlsx", "main.rs", "notes.txt"]);
    let mut r = Rig::new(&d);
    r.typed("main"); // type-select
    r.key(Key::F(2));
    r.frame();
    r.typed("app.rs");
    r.key(Key::Enter);
    r.settle();
    // whatever happens next, no other file may change
    r.i.mouse = (900., 600.);
    r.i.inside = true;
    r.i.pressed = true;
    r.frame();
    r.settle();
    assert_eq!(names(&d), ["app.rs", "archive.zip", "budget.xlsx", "notes.txt"]);
    for f in ["archive.zip", "budget.xlsx", "notes.txt"] {
        assert_eq!(std::fs::read_to_string(d.join(f)).unwrap(), f);
    }
    assert_eq!(std::fs::read_to_string(d.join("app.rs")).unwrap(), "main.rs");
    std::fs::remove_dir_all(&d).unwrap();
}
#[test]
fn a_rename_survives_the_folder_changing_underneath_it() {
    let d = scratch("shift", &["b.txt", "c.txt"]);
    let mut r = Rig::new(&d);
    r.typed("b");
    r.key(Key::F(2));
    r.frame();
    std::fs::write(d.join("a.txt"), "a.txt").unwrap(); // pushes b.txt to a new position
    r.settle();
    r.typed("z.txt");
    r.key(Key::Enter);
    r.settle();
    assert_eq!(names(&d), ["a.txt", "c.txt", "z.txt"]);
    assert_eq!(std::fs::read_to_string(d.join("z.txt")).unwrap(), "b.txt");
    std::fs::remove_dir_all(&d).unwrap();
}
#[test]
fn escape_cancels_a_rename() {
    let d = scratch("esc", &["keep.txt"]);
    let mut r = Rig::new(&d);
    r.typed("k");
    r.key(Key::F(2));
    r.frame();
    r.typed("gone");
    r.key(Key::Esc);
    r.settle();
    assert_eq!(names(&d), ["keep.txt"]);
    std::fs::remove_dir_all(&d).unwrap();
}
#[test]
fn new_folder_gets_a_free_name() {
    let d = scratch("folder", &[]);
    std::fs::create_dir(d.join("untitled folder")).unwrap();
    let mut r = Rig::new(&d);
    r.f.act("newfolder", &mut r.cx);
    r.settle();
    assert_eq!(names(&d), ["untitled folder", "untitled folder 2"]);
    std::fs::remove_dir_all(&d).unwrap();
}
