fn pill(c, x, w, name, label) {
    let y = c.h - 46;
    let over = button(x, y, w, 38, name);
    let g = ease(name, if over { 1.0 } else { 0.0 }, 14);
    round(x, y, w, 38, 10, `#ff3df0/${(8 + g * 18).to_int()}`);
    text(x, y, w, 38, label, 13, 600, "center", "white");
}

fn taskbar(c) {
    let top = c.h - 54;
    gradient(0, top, c.w, 54, 0, "#150a2ef2", "#0a0518ff");
    gradient(0, top - 10, c.w, 10, 0, "#ff3df000", "#ff3df040");
    rect(0, top, c.w, 2, "#ff3df0");

    pill(c, 10, 70, "start", "START");

    let size = 38;
    let x = 96;
    for i in 0..c.items.len() {
        let it = c.items[i];
        if it.divider { rect(x + 6, top + 14, 2, 26, "#38e8ff/40"); x += 16; continue; }
        let over = app_button(i, x, top, size + 10, 54);
        let up = ease(`up${i}`, if over { 1.0 } else { 0.0 }, 16);
        if up > 0.01 { shadow(x + 9, top + 14, size - 8, size - 12, 14, 18, `#38e8ff/${(up * 90).to_int()}`); }
        app(i, x + 5 - up * 3, top + 7 - up * 10, size + up * 6);
        if it.open {
            let w = ease(`w${i}`, if it.active { 26 } else { 8 }, 14);
            round(x + 5 + size / 2 - w / 2, c.h - 5, w, 3, 1.5, if it.active { "#38e8ff" } else { "#ff3df0" });
        }
        x += size + 10;
    }

    let r = c.w - 20;
    let over = button(r - 92, top, 92, 54, "clock");
    text(r - 92, top + 6, 92, 24, clock(), 17, 700, "right", if over { "#38e8ff" } else { "white" });
    let n = now();
    text(r - 92, top + 28, 92, 18, `${n.day_name.sub_string(0, 3)} ${n.day}`, 11.5, 500, "right", "white/60");

    gauge(r - 128, top + 27, c.cpu, "CPU", "#ff3df0");
    gauge(r - 172, top + 27, c.memory, "RAM", "#38e8ff");
    button(r - 196, top, 90, 54, "monitor");
    pill(c, r - 276, 66, "tray", if c.online { "TRAY" } else { "OFFLINE" });
}

fn gauge(x, y, v, name, col) {
    let v = ease(name, v, 5);
    ring(x, y, 16, 3.5, "white/12");
    arc(x, y, 16, 0, v * 3.6, 3.5, col);
    text(x - 16, y - 9, 32, 18, `${v.to_int()}`, 11, 700, "center", "white");
}
