fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    if a.is_empty() { eprintln!("ferry [--look] program [arguments]"); std::process::exit(64) }
    if a[0] == "--look" {
        match ferry::look(std::path::Path::new(&a[1])) { Ok(r) => print!("{r}"), Err(e) => { eprintln!("{e}"); std::process::exit(1) } }
        return
    }
    let p = a.remove(0);
    match ferry::run(std::path::Path::new(&p), &a) { Ok(c) => std::process::exit(c), Err(e) => { eprintln!("{e}"); std::process::exit(126) } }
}
