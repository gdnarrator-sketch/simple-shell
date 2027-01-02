//! The built-in documentation: Markdown pages shipped inside the program.
static PAGES: include_dir::Dir = include_dir::include_dir!("$CARGO_MANIFEST_DIR/assets/docs");
/// file, title, symbol, group
pub const INDEX: &[(&str, &str, &str, &str)] = &[
    ("start.md", "Start here", "book", "Basics"),
    ("theme-maker.md", "Theme Maker", "palette", "Themes"),
    ("themes.md", "Themes by hand", "paintbrush", "Mods"),
    ("taskbar.md", "Make a taskbar or Dock", "dock", "Mods"),
    ("lock.md", "Make a lock screen", "lock", "Mods"),
    ("drawing.md", "Drawing reference", "pencil", "Mods"),
    ("plugins.md", "Make a plugin", "puzzle", "Plugins"),
    ("plugin-api.md", "Plugin reference", "code", "Plugins"),
    ("apps.md", "Make an app", "app-window", "Apps"),
    ("safety.md", "What mods can't do", "shield", "Good to know"),
    ("share.md", "Test and share", "share", "Good to know"),
    ("displays.md", "Displays", "monitor", "Good to know"),
    ("wifi.md", "Wi-Fi", "wifi", "Good to know"),
    ("trouble.md", "Fix problems", "circle-help", "Good to know"),
];
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Head(u8, String),
    Para(String),
    Item(String, String),
    Code(String, Vec<String>),
    Table(Vec<Vec<String>>),
}
pub fn page(f: &str) -> &'static str {
    PAGES.get_file(f).and_then(|f| f.contents_utf8()).unwrap_or("")
}
pub fn parse(s: &str) -> Vec<Block> {
    let mut v = vec![];
    let mut l = s.lines().peekable();
    while let Some(x) = l.next() {
        if let Some(lang) = x.strip_prefix("```") {
            let mut c = vec![];
            for y in l.by_ref() {
                if y.starts_with("```") {
                    break;
                }
                c.push(y.replace('\t', "    "))
            }
            v.push(Block::Code(lang.trim().into(), c))
        } else if x.starts_with('#') {
            let n = x.chars().take_while(|c| *c == '#').count();
            v.push(Block::Head(n as u8, x[n..].trim().into()))
        } else if x.starts_with('|') {
            let mut t = vec![];
            let mut row = |x: &str| {
                let c: Vec<String> = x.trim().trim_matches('|').split('|').map(|c| c.trim().to_string()).collect();
                if !c.iter().all(|c| c.chars().all(|c| c == '-' || c == ':')) {
                    t.push(c)
                }
            };
            row(x);
            while let Some(y) = l.next_if(|y| y.starts_with('|')) {
                row(y)
            }
            v.push(Block::Table(t))
        } else if let Some(t) = x.strip_prefix("- ") {
            v.push(Block::Item("•".into(), t.into()))
        } else if let Some((n, t)) = x.split_once(". ").filter(|(n, _)| !n.is_empty() && n.len() < 3 && n.chars().all(|c| c.is_ascii_digit())) {
            v.push(Block::Item(format!("{n}."), t.into()))
        } else if !x.trim().is_empty() {
            let mut p = x.trim().to_string();
            while let Some(y) = l.next_if(|y| !y.trim().is_empty() && !y.starts_with(['#', '|', '-', '`'])) {
                p += " ";
                p += y.trim()
            }
            v.push(Block::Para(p))
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_page_exists_and_its_examples_work() {
        for (f, ..) in INDEX {
            let b = parse(page(f));
            assert!(b.len() > 3, "{f} is empty");
            for c in b {
                if let Block::Code(lang, l) = c {
                    let s = l.join("\n");
                    match lang.as_str() {
                        "rhai" if f.starts_with("plugin") => crate::plugins::try_out(&s).unwrap_or_else(|e| panic!("{f}: {e}\n{s}")),
                        "rhai" => drop(crate::mods::try_out(&s, 1000., 80.).unwrap_or_else(|e| panic!("{f}: {e}\n{s}"))),
                        "json" => drop(serde_json::from_str::<serde_json::Value>(&s).unwrap_or_else(|e| panic!("{f}: {e}\n{s}"))),
                        _ => {}
                    }
                }
            }
        }
    }
}
