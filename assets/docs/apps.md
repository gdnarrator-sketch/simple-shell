# Make an app

An `.sse` app is one file with a small program in it. It runs in a sealed box: it can draw in its own window, hear clicks and keys there, and keep files of its own. It can't see other windows, your files or the internet. Buttons, colors and glass follow the look somebody chose, so an app fits in everywhere.

Apps are written in Rust with the kit in the `kit` folder of the SimpleOS source code.

## Your first app

1. Get Rust from rustup.rs, then run `rustup target add wasm32-unknown-unknown`.
2. Download the source code of SimpleOS and copy `kit/gallery` to `kit/hello`. Put `hello` in `members` in `kit/Cargo.toml`, and as the `name` in `kit/hello/Cargo.toml`.
3. Put this into `kit/hello/src/lib.rs`:

```rust
use sse::*;

#[derive(Default)]
struct Hello { clicks: u32 }

impl App for Hello {
    fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let a = area(20., 20., w - 40., 120.);
        ui.glass_card(a, Glass::Menu, |ui, a| {
            let said = format!("{} clicks", self.clicks);
            let big = Font::new(20.).bold();
            ui.text(a, &said, big, ui.ink(), Side::Middle);
        });
        let b = area(w / 2. - 60., 160., 120., 34.);
        if ui.glass_button(1, b, "Click", Glass::Menu, true) {
            self.clicks += 1
        }
    }
}
sse::start!(Hello);
```

4. Write who you are in `kit/hello/app.json`:

```json
{
  "id": "yourname.hello",
  "name": "Hello",
  "version": "1.0",
  "author": "Your name",
  "about": "Counts clicks.",
  "size": [420, 300],
  "min": [300, 240]
}
```

5. Build it in the `kit` folder, and pack it in the folder above:

```sh
cargo build --release --target wasm32-unknown-unknown -p hello
cargo run --release --bin preview -- --sse-pack kit/hello/app.json kit/target/wasm32-unknown-unknown/release/hello.wasm hello.sse
```

Double-click `hello.sse` to add it. To see it without adding it, run `cargo run --release --bin preview -- sse hello.sse picture.png`.

## How drawing works

`draw` runs once for every picture. Draw everything each time, from back to front, and ask controls right there whether they were used. Each control has a number that stays the same from picture to picture. Nothing runs while nothing changes.

| You want | Use |
|---|---|
| Words | `text`, `para`, `measure` |
| Shapes | `fill`, `shade`, `outline`, `circle`, `arc`, `line`, `shape` |
| One of the symbols | `symbol("heart", ...)`, by its name at lucide.dev |
| A picture from your `.sse` file | `picture` |
| Controls | `button`, `tool`, `toggle`, `slider`, `field`, `scroll` |
| Something of your own to press | `touch`, and `ease` for movement |
| Colors of the look | `ink`, `accent`, `tone`, `dark` |

## Liquid Glass

This needs SimpleOS 27 Beta 5 or later. Glass bends, blurs and colors what your app has drawn so far, so draw it after what lies under it. It is the same glass as in the Dock and the menus.

| Kind | For |
|---|---|
| `Glass::Menu` | Milky and easy to read on. For bars, cards and everything with words |
| `Glass::Clear` | The clearest. For a few large symbols over pictures |
| `Glass::Dock` | Clear, and takes on the colors under it |
| `Glass::Control` | Smoky, as in Control Center |

| Piece | What it does |
|---|---|
| `glass` | A plain piece |
| `glass_tinted` | One in a color: `ui.accent().alpha(0.3)` is a breath of it |
| `glass_held` | One that swells while it is pressed, for controls of your own |
| `glass_button`, `glass_tool` | Buttons with a word or a symbol |
| `glass_tools` | Several symbols on one piece, as in a toolbar |
| `glass_card`, `glass_sidebar` | A card, and a list at the side |
| `glass_popup` | A question above everything else. It pops up, and what is under it can't be clicked until it closes |

- **Words**: take their color from `ui.glass_ink(kind)`. It is white on everything but `Menu`
- **Bright pictures under clear glass**: tint it with `Color::BLACK.alpha(0.3)`, or white words get lost
- **Not glass on glass**: one layer looks best. Buttons on a pop-up are the exception
- **Looks without Liquid Glass**: everything turns into their ordinary panels and buttons. You don't have to do anything
- **How much**: about four windows full in one picture. What is beyond that is drawn plain

`kit/gallery` shows every piece, and `kit/gallery/gallery.sse` is the same, ready to open.

## What an app may not do

- Take longer than a moment for one picture. It is stopped then, and its window says so
- Learn anything about you. `sign_in` asks for your name, and only you say yes
- Open a web page by itself: `open` works right after a click
