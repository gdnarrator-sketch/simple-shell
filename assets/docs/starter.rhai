// A small taskbar and lock screen to start from.
// Change something, save, then press Reload in Settings > Mods.

fn taskbar(c) {
    // c.w and c.h are the size of the strip you may draw in
    let size = 40;
    let gap = 8;
    let n = c.items.len();
    let wide = n * (size + gap) + 24 + 90;
    let x = (c.w - wide) / 2;
    glass(x, 4, wide, c.h - 8, 16, "panel/70");
    outline(x, 4, wide, c.h - 8, 16, 1, "white/25");
    x += 12;

    for i in 0..n {
        let it = c.items[i];
        if it.divider {
            rect(x + size / 2, 14, 1, c.h - 28, "text/25");
        } else {
            let over = app_button(i, x, 4, size + gap, c.h - 8);
            // ease() slides from one value to the next instead of jumping
            let lift = ease(`lift${i}`, if over { 4 } else { 0 }, 16);
            app(i, x + gap / 2, 8 - lift, size);
            if it.open { circle(x + (size + gap) / 2, c.h - 8, 2, "accent"); }
        }
        x += size + gap;
    }

    let over = button(x, 4, 84, c.h - 8, "clock");
    if over { round(x, 9, 80, c.h - 18, 10, "text/10"); }
    text(x, 4, 80, c.h - 8, clock(), 15, 600, "center", "text");
}

fn lockscreen(c) {
    wallpaper(false, 0.25);
    let n = now();
    text(0, c.h * 0.28, c.w, 150, clock(), 130, 700, "center", "white");
    text(0, c.h * 0.28 + 150, c.w, 40, `${n.day_name}, ${n.month_name} ${n.day}`, 24, 400, "center", "white/85");
    avatar(c.w / 2 - 28, c.h - 170, 56);
    user_name(0, c.h - 106, c.w, 24, 16, "center", "white");
}
