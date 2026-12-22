// Shows a click counter in the menu bar or panel.

fn menubar() {
    #{
        icon: "puzzle",
        text: `${store_get("clicks", 0)}`,
        menu: [
            #{ label: "Count one more", action: "add" },
            #{ label: "Start again", action: "reset" }
        ]
    }
}

fn on_action(name) {
    if name == "reset" { store_set("clicks", 0); return; }
    let n = store_get("clicks", 0) + 1;
    store_set("clicks", n);
    if n % 10 == 0 { notify("Nice", `${n} clicks so far`); }
}
