// Click the menu bar item to start or stop.
fn left() { store_get("end", 0) - now().unix }

fn menubar() {
    let l = left();
    if l > 0 {
        let s = l % 60;
        return #{ icon: "clock", text: `${l / 60}:${if s < 10 { "0" } else { "" }}${s}`,
                  menu: [#{ label: "Stop", action: "stop" }] };
    }
    if store_get("on", false) {
        store_set("on", false);
        notify("Time for a break", "25 minutes done.");
    }
    #{ icon: "clock", text: "", menu: [
        #{ label: "Focus for 25 minutes", action: "25" },
        #{ label: "Break for 5 minutes", action: "5" } ] }
}

fn on_action(name) {
    if name == "stop" { store_set("end", 0); store_set("on", false); return; }
    store_set("end", now().unix + parse_int(name) * 60);
    store_set("on", true);
}
