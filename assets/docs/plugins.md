# Make a plugin

A plugin adds something to the menu bar or panel, the notification area, or search.

## Start one

1. Open **Settings > Plugins** and press **New Plugin**. A folder called `my-plugin` opens.
2. Turn on **My Plugin**. A counter appears in the menu bar or panel.
3. Open `main.rhai`, change something, save, and press **Reload**.

## The two files

`plugin.json` says what it is:

```json
{
  "id": "coin-flip",
  "name": "Coin Flip",
  "author": "You",
  "version": "1.0",
  "icon": "circle",
  "description": "Heads or tails, one click away.",
  "permissions": ["notify"]
}
```

`main.rhai` does the work:

```rhai
fn menubar() {
    #{ icon: "circle", text: store_get("last", "Flip"), menu: [ #{ label: "Flip the coin", action: "flip" } ] }
}

fn on_action(name) {
    let side = if now().second % 2 == 0 { "Heads" } else { "Tails" };
    store_set("last", side);
    notify("Coin flip", side);
}
```

## A widget

Add `fn widget()` and it appears with the calendar and notifications.

```rhai
fn widget() {
    let s = sys();
    #{
        title: "This computer",
        lines: [ #{ left: "CPU", right: `${s.cpu}%` }, #{ left: "Memory", right: `${s.mem}%` } ],
        progress: s.cpu / 100.0
    }
}
```

## Answers in search

This needs the `search` permission, because it shows your plugin what is typed.

```rhai
fn search(q) {
    if q != "dice" { return []; }
    [ #{ title: `You rolled ${now().second % 6 + 1}`, subtitle: "Dice" } ]
}
```
