# Contributing

Bug reports, mods, plugins and code are all welcome.

- **A bug**: use the bug form. The version, the look you were using, and `slow.log` or `crash.log` help most.
- **A mod or plugin**: you don't need to change this project. Open the documentation in Settings, or start with [Make things for Simple Shell](assets/docs/start.md).
- **Code**: run `cargo test --release` first. The tests click through every screen of every look. For anything visible, add a picture from `cargo run --release --bin preview -- out 1 <look>`.

## Artwork

Draw it yourself. Don't add logos, icons, wallpapers, fonts or sounds from Apple, Microsoft, KDE, GNOME or anyone else, even slightly changed.

## Mods and plugins must stay contained

A change that gives scripts a new ability needs a good reason and a test. Mods must never be able to learn who someone is, or have anywhere to send it. See `a_script_has_no_way_out` in `src/mods.rs`.
