fn menubar() { #{ icon: "activity", text: `${sys().cpu}%`, menu: [#{ label: `Memory in use: ${sys().mem}%` }] } }

fn search(q) {
    if q != "pulse" { return []; }
    [#{ title: `CPU ${sys().cpu}%, memory ${sys().mem}%`, subtitle: "System Pulse" }]
}
