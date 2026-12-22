# Make a lock screen

Set `lockscreen` to true and write `fn lockscreen(c)`. You get the whole screen.

```json
{ "id": "calm-lock", "name": "Calm Lock", "fps": 1, "lockscreen": true }
```

```rhai
fn lockscreen(c) {
    wallpaper(true, 0.3);          // blurred, darkened by 30%
    let n = now();
    text(0, c.h / 2 - 90, c.w, 120, clock(), 110, 200, "center", "white");
    text(0, c.h / 2 + 40, c.w, 30, `${n.day_name}, ${n.month_name} ${n.day}`, 22, 400, "center", "white/80");
    avatar(c.w / 2 - 24, c.h - 150, 48);
    user_name(0, c.h - 94, c.w, 22, 15, "center", "white");
}
```

`user_name` and `avatar` are filled in by the shell. Your script never learns the name.

## See it without signing out

Open **Settings > Lock Screen** and press **Preview**. Esc leaves.

## What this screen is

It is the welcome page Simple Shell shows after you have signed in to your computer. It never asks for a password, and any key or click leaves it, whatever a mod draws. The real lock stays with Windows or macOS, where no mod can reach it.
