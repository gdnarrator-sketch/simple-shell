//! Puts the icon and version into the Windows program. Skipped where no resource compiler is found.
use std::process::Command;
/// The words iSender looks for to keep younger people safe. The full list isn't in the repository, so it can't be
/// read up on; whoever builds without it gets a short one. Stirred, so it doesn't lie open in the program either.
fn words() {
    println!("cargo:rerun-if-env-changed=SS_WORDS");
    println!("cargo:rerun-if-changed=assets/private/words.txt");
    println!("cargo:rerun-if-changed=src/sender/words.txt");
    let own = std::env::var("SS_WORDS").ok().map(|s| unpack(&s).unwrap_or(s)).filter(|s| s.lines().count() > 20);
    let full = own.or_else(|| std::fs::read_to_string("assets/private/words.txt").ok());
    // a release without the real list would be a mistake
    println!("cargo:rerun-if-env-changed=SS_NEED_WORDS");
    assert!(full.is_some() || std::env::var("SS_NEED_WORDS").is_err(), "the full word list is missing");
    println!("cargo:rustc-check-cfg=cfg(full_words)");
    if full.is_some() {
        println!("cargo:rustc-cfg=full_words")
    }
    let t = full.unwrap_or_else(|| std::fs::read_to_string("src/sender/words.txt").unwrap());
    let mut x = 0x5au8;
    let b: Vec<u8> = t.bytes().map(|b| { x = x.wrapping_mul(29).wrapping_add(71); b ^ x }).collect();
    std::fs::write(format!("{}/words.bin", std::env::var("OUT_DIR").unwrap()), b).unwrap()
}
/// A list that was packed to fit into a build secret: "z:" and base64 of its deflated bytes.
fn unpack(s: &str) -> Option<String> {
    use std::io::Read;
    let mut b = vec![];
    let (mut n, mut k) = (0u32, 0);
    for c in s.trim().strip_prefix("z:")?.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        n = n << 6 | b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".iter().position(|x| *x == c)? as u32;
        k += 6;
        if k >= 8 {
            k -= 8;
            b.push((n >> k) as u8)
        }
    }
    let mut t = String::new();
    flate2::read::ZlibDecoder::new(&b[..]).read_to_string(&mut t).ok()?;
    Some(t)
}
fn main() {
    words();
    println!("cargo:rerun-if-changed=assets/app/app.ico");
    println!("cargo:rerun-if-env-changed=SS_REPO");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::env::var("OUT_DIR").unwrap();
    let ico = std::fs::canonicalize("assets/app/app.ico").unwrap().to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "/");
    let v = std::env::var("CARGO_PKG_VERSION").unwrap();
    let n: String = v.split(['.', '-']).take(3).collect::<Vec<_>>().join(",");
    let rc = format!("{out}/app.rc");
    std::fs::write(
        &rc,
        format!("1 ICON \"{ico}\"\n1 VERSIONINFO\nFILEVERSION {n},0\nPRODUCTVERSION {n},0\nBEGIN\n BLOCK \"StringFileInfo\"\n BEGIN\n  BLOCK \"040904b0\"\n  BEGIN\n   VALUE \"FileDescription\", \"Simple Shell\"\n   VALUE \"ProductName\", \"Simple Shell\"\n   VALUE \"FileVersion\", \"{v}\"\n   VALUE \"ProductVersion\", \"{v}\"\n  END\n END\n BLOCK \"VarFileInfo\"\n BEGIN\n  VALUE \"Translation\", 0x409, 1200\n END\nEND\n"),
    )
    .unwrap();
    let gnu = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu");
    let obj = format!("{out}/app.{}", if gnu { "o" } else { "res" });
    let ok = if gnu {
        ["x86_64-w64-mingw32-windres", "windres"].iter().any(|w| Command::new(w).args([&rc, "-O", "coff", "-o", &obj]).status().map_or(false, |s| s.success()))
    } else {
        rc_exe().map_or(false, |p| Command::new(p).args(["/nologo", "/fo", &obj, &rc]).status().map_or(false, |s| s.success()))
    };
    if ok {
        println!("cargo:rustc-link-arg-bin=simple-shell={obj}")
    } else {
        println!("cargo:warning=no resource compiler found, so the program has no icon")
    }
}
/// The newest rc.exe in the Windows SDK.
fn rc_exe() -> Option<std::path::PathBuf> {
    let d = std::path::Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut v: Vec<_> = std::fs::read_dir(d).ok()?.flatten().map(|e| e.path().join(r"x64\rc.exe")).filter(|p| p.is_file()).collect();
    v.sort();
    v.pop()
}
