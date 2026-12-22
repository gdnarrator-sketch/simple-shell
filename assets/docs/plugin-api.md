# Plugin reference

## Functions you write

Write only the ones you need.

| Function | When it runs | What to give back |
|---|---|---|
| `menubar()` | Every second | `#{ icon, text, menu: [#{ label, action }] }`. Empty text shows only the icon |
| `widget()` | Every second | `#{ title, lines: [#{ left, right }], progress }`. Progress is 0 to 1, or left out |
| `on_action(name)` | When a menu entry or search result with an `action` is clicked | Nothing |
| `search(text)` | While someone types in search | Up to four of `#{ title, subtitle, action }` |

## Functions you can use

| Function | What it does | Permission |
|---|---|---|
| `now()` | `unix`, `hour`, `minute`, `second`, `day`, `month`, `year`, `weekday` | None |
| `sys()` | `cpu`, `mem` and `battery` as 0 to 100. Battery is -1 without one | None |
| `store_get(key, default)` | Reads something you saved | None |
| `store_set(key, value)` | Saves a number, text or true/false | None |
| `notify(title, body)` | Shows a notification | `notify` |
| `open(address)` | Opens a web page. Only works inside `on_action` | `open` |
| `copy(text)` | Copies text. Only works inside `on_action` | `clipboard` |

## Permissions

People see these, in plain words, before a plugin is turned on.

- `search` and `open` can't be used together. Otherwise a plugin could put what someone typed into a link.
- Without a permission the function does nothing. It doesn't stop your script.

## Icons

Use the name of a line icon, such as `activity`, `clock`, `bell`, `globe`, `moon`, `puzzle`, `star` or `sun`. An unknown name shows nothing.

## Limits

| Limit | Amount |
|---|---|
| Steps in one run | 200,000 |
| Saved values | 200 |
| Things asked for at once | 5 |
