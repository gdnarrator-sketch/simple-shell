fn hand(x, y, k, turn, size, col) {
    let a = turn * 2.0 * PI() - PI() / 2.0;
    let px = x + k * a.cos();
    let py = y + k * a.sin();
    ring(x, y, k, 1.5, "white/14");
    arc(x, y, k, 0, turn * 360, 3, col + "/70");
    shadow(px - size, py - size, size * 2, size * 2, size, 22, col + "/80");
    circle(px, py, size, col);
}

fn lockscreen(c) {
    wallpaper(true, 0.45);
    let n = now();
    let x = c.w / 2;
    let y = c.h * 0.46;
    let u = if c.h < c.w { c.h } else { c.w } * 0.30;
    let s = ease("second", n.second, 12);
    let m = n.minute + s / 60.0;
    let h = (n.hour % 12) + m / 60.0;
    hand(x, y, u, s / 60.0, 6, "#7df9c9");
    hand(x, y, u * 0.80, m / 60.0, 10, "#6fb6ff");
    hand(x, y, u * 0.60, h / 12.0, 15, "#ffb86b");
    text(x - 200, y - 48, 400, 70, clock(), 58, 300, "center", "white");
    text(x - 200, y + 22, 400, 26, `${n.day_name}, ${n.month_name} ${n.day}`, 15, 500, "center", "white/75");
    avatar(x - 22, c.h - 132, 44);
    user_name(x - 200, c.h - 80, 400, 22, 15, "center", "white");
    if c.battery >= 0 { text(c.w - 140, 24, 116, 20, `Battery ${c.battery}%`, 13, 500, "right", "white/75"); }
}
