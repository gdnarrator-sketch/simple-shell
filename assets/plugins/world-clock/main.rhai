// City and hours from UTC. Fixed offsets: adjust for daylight saving time.
const CITIES = [["London", 0], ["Tokyo", 9], ["Sydney", 11], ["New York", -5]];

fn pad(n) { if n < 10 { `0${n}` } else { `${n}` } }

fn widget() {
    let lines = [];
    for c in global::CITIES {
        let m = (now().unix / 60 + c[1] * 60) % 1440;
        lines.push(#{ left: c[0], right: `${pad(m / 60)}:${pad(m % 60)}` });
    }
    #{ title: "World Clock", lines: lines }
}
