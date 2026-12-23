//! "Convert File" in the file manager: the same thing in another format, beside the original, which stays as it is.
//! Pictures, archives and tables are done here. Sound and films go through the converters Windows and macOS have.
use crate::pack::{self, words, Job, Kind};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Group {
    Picture,
    Archive,
    Sound,
    Film,
    Table,
    Text,
    Paper,
}
/// What a file is, judged by its name.
pub fn group(name: &str) -> Option<Group> {
    if pack::stem(name).is_some() {
        return Some(Group::Archive);
    }
    Some(match name.rsplit_once('.')?.1.to_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "jfif" | "webp" | "bmp" | "gif" | "ico" | "tif" | "tiff" | "tga" | "qoi" | "heic" | "heif" | "svg" | "icns" => Group::Picture,
        "mp3" | "wav" | "flac" | "m4a" | "aac" | "wma" | "aif" | "aiff" | "ogg" | "oga" | "opus" | "caf" => Group::Sound,
        "mp4" | "m4v" | "mov" | "mkv" | "avi" | "wmv" | "webm" | "3gp" | "mpg" | "mpeg" | "ts" => Group::Film,
        "csv" | "tsv" | "json" => Group::Table,
        "md" | "markdown" => Group::Text,
        "docx" | "doc" | "rtf" | "odt" | "txt" | "html" | "htm" if crate::plat::mac() => Group::Paper,
        _ => return None,
    })
}
/// (what the menu says, the ending)
type To = (&'static str, &'static str);
fn all(g: Group) -> Vec<To> {
    let mac = crate::plat::mac();
    match g {
        Group::Picture => {
            let mut v = vec![("PNG", "png"), ("JPEG", "jpg"), ("WebP", "webp"), ("GIF", "gif"), ("TIFF", "tiff"), ("BMP", "bmp"), ("ICO (icon)", "ico"), ("PDF", "pdf")];
            if mac { v.insert(3, ("HEIC", "heic")) }
            v
        }
        Group::Archive => {
            let mut v = vec![("ZIP", "zip"), ("7z", "7z"), ("TAR.GZ", "tar.gz"), ("TAR.XZ", "tar.xz"), ("TAR.BZ2", "tar.bz2"), ("TAR", "tar")];
            if pack::rar().is_some() { v.insert(1, ("RAR", "rar")) }
            v
        }
        Group::Sound if mac => vec![("M4A (AAC)", "m4a"), ("M4A (lossless)", "alac.m4a"), ("WAV", "wav"), ("FLAC", "flac"), ("AIFF", "aiff")],
        Group::Sound => vec![("MP3", "mp3"), ("M4A (AAC)", "m4a"), ("M4A (lossless)", "alac.m4a"), ("WAV", "wav"), ("FLAC", "flac"), ("WMA", "wma")],
        Group::Film if mac => vec![("MP4", "mp4"), ("MOV", "mov"), ("M4A (sound only)", "m4a")],
        Group::Film => vec![("MP4", "mp4"), ("WMV", "wmv"), ("MP3 (sound only)", "mp3"), ("M4A (sound only)", "m4a"), ("WAV (sound only)", "wav")],
        Group::Table => vec![("CSV", "csv"), ("TSV", "tsv"), ("JSON", "json")],
        Group::Text => vec![("Web page (HTML)", "html")],
        Group::Paper => vec![("Word (DOCX)", "docx"), ("Rich Text (RTF)", "rtf"), ("OpenDocument (ODT)", "odt"), ("Web page (HTML)", "html"), ("Plain Text", "txt")],
    }
}
/// What all of these can become. Nothing when they are of different kinds.
pub fn targets(names: &[&str]) -> Vec<To> {
    let mut g = names.iter().map(|n| group(n));
    let Some(Some(a)) = g.next() else { return vec![] };
    if !g.all(|b| b == Some(a)) {
        return vec![];
    }
    let same = |to: &str| names.iter().all(|n| { let l = n.to_lowercase(); l.ends_with(&format!(".{to}")) || matches!(to, "jpg") && l.ends_with(".jpeg") || to == "tiff" && l.ends_with(".tif") || to == "tar.gz" && l.ends_with(".tgz") || to == "html" && l.ends_with(".htm") });
    all(a).into_iter().filter(|t| !same(t.1)).collect()
}
/// Converts each in the background, next to where it is.
pub fn start(files: Vec<String>, to: &str) {
    for p in files {
        let p = PathBuf::from(p);
        let Some(name) = p.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
        let Some(g) = group(&name) else { continue };
        if !all(g).iter().any(|t| t.1 == to) {
            continue;
        }
        let base = pack::stem(&name).or(name.rsplit_once('.').map(|x| x.0)).unwrap_or(&name).to_string();
        let (to, dir) = (to.to_string(), p.parent().unwrap_or(Path::new("")).to_path_buf());
        let shown = all(g).iter().find(|t| t.1 == to).map_or("", |t| t.0).split(" (").next().unwrap_or("").to_string();
        pack::start(Job::new(format!("Converting “{name}” to {shown}")), move |j| {
            let end = to.strip_prefix("alac.").unwrap_or(&to);
            let out = pack::free(&dir, &base, &format!(".{end}"));
            // it gets its name once it is whole; the ending stays, as some converters go by it
            let part = pack::free(&dir, &format!(".{base}.converting"), &format!(".{end}"));
            one(g, &p, &base, &to, &part, j).and_then(|_| std::fs::rename(&part, &out).map_err(words)).map(|_| out).inspect_err(|_| drop(std::fs::remove_file(&part)))
        })
    }
}
fn one(g: Group, p: &Path, base: &str, to: &str, out: &Path, job: &Job) -> Result<(), String> {
    match g {
        Group::Picture => picture(p, to, out, job),
        Group::Archive => archive(p, base, to, out, job),
        Group::Sound | Group::Film => media(g, p, to, out, job),
        Group::Table => table(p, to, out),
        Group::Text => std::fs::write(out, html(&text(p)?, base)).map_err(words),
        Group::Paper => {
            let mut c = std::process::Command::new("/usr/bin/textutil");
            c.args(["-convert", to, "-output"]).arg(out).arg(p);
            if pack::run(c, job)? { Ok(()) } else { Err("The Mac couldn't read this document.".into()) }
        }
    }
}
fn text(p: &Path) -> Result<String, String> {
    if std::fs::metadata(p).map_err(words)?.len() > 256 << 20 {
        return Err("It's too large to convert.".into());
    }
    let b = std::fs::read(p).map_err(words)?;
    // files written by Windows programs may start with a mark, and be two bytes wide
    Ok(match b.as_slice() {
        [0xff, 0xfe, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        [0xef, 0xbb, 0xbf, r @ ..] => String::from_utf8_lossy(r).into_owned(),
        b => String::from_utf8_lossy(b).into_owned(),
    })
}

// ---------------------------------------------------------------- pictures

fn picture(p: &Path, to: &str, out: &Path, job: &Job) -> Result<(), String> {
    use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage};
    let b = std::fs::read(p).map_err(words)?;
    job.total.store(3, Relaxed);
    let bad = || "This picture can't be read. It may be damaged.".to_string();
    let flat = |p: tiny_skia::Pixmap| {
        let d = p.pixels().iter().flat_map(|c| { let c = c.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
        RgbaImage::from_raw(p.width(), p.height(), d).map(DynamicImage::ImageRgba8)
    };
    let name = p.to_string_lossy().to_lowercase();
    let own = crate::heic::is_heic(&b) || name.ends_with(".svg") || name.ends_with(".icns") || name.ends_with(".tga");
    let im = if own {
        crate::gfx::decode(&b, if name.ends_with(".svg") { 2048 } else { 16384 }).and_then(flat).ok_or_else(bad)?
    } else {
        // the picture's own way: every size, every depth, and turned the way it was taken
        let mut d = ImageReader::new(std::io::Cursor::new(&b[..])).with_guessed_format().ok().and_then(|r| r.into_decoder().ok()).ok_or_else(bad)?;
        let turn = d.orientation().ok();
        let mut im = DynamicImage::from_decoder(d).map_err(|_| bad())?;
        if let Some(t) = turn {
            im.apply_orientation(t)
        }
        im
    };
    job.done.store(1, Relaxed);
    if job.stop.load(Relaxed) {
        return Err("Stopped".into());
    }
    // formats that know no transparency get white paper
    let solid = |im: &DynamicImage| {
        if !im.color().has_alpha() {
            return im.to_rgb8();
        }
        let a = im.to_rgba8();
        image::RgbImage::from_fn(a.width(), a.height(), |x, y| {
            let c = a.get_pixel(x, y).0;
            let k = c[3] as u32;
            image::Rgb([0, 1, 2].map(|i| ((c[i] as u32 * k + 255 * (255 - k) + 127) / 255) as u8))
        })
    };
    let jpeg = |im: &DynamicImage, q: u8| {
        let mut v = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut v, q).encode_image(&solid(im)).map(|_| v).map_err(words)
    };
    let write = |im: &DynamicImage, f: ImageFormat| im.save_with_format(out, f).map_err(words);
    match to {
        "jpg" => std::fs::write(out, jpeg(&im, 93)?).map_err(words)?,
        "png" => write(&im, ImageFormat::Png)?,
        "webp" => write(&DynamicImage::ImageRgba8(im.to_rgba8()), ImageFormat::WebP)?,
        "gif" => write(&DynamicImage::ImageRgba8(im.to_rgba8()), ImageFormat::Gif)?,
        "tiff" => write(&im, ImageFormat::Tiff)?,
        "bmp" => write(&DynamicImage::ImageRgb8(solid(&im)), ImageFormat::Bmp)?,
        "ico" => {
            // square, and in the sizes Windows asks for
            let s = im.width().max(im.height());
            let mut q = RgbaImage::new(s, s);
            image::imageops::overlay(&mut q, &im.to_rgba8(), ((s - im.width()) / 2) as i64, ((s - im.height()) / 2) as i64);
            let q = DynamicImage::ImageRgba8(q);
            let l: Result<Vec<_>, _> = [16u32, 24, 32, 48, 64, 128, 256].iter().filter(|z| **z <= s.max(16)).map(|z| { let i = q.resize_exact(*z, *z, image::imageops::FilterType::Lanczos3).to_rgba8(); image::codecs::ico::IcoFrame::as_png(i.as_raw(), *z, *z, image::ExtendedColorType::Rgba8) }).collect();
            image::codecs::ico::IcoEncoder::new(std::fs::File::create(out).map_err(words)?).encode_images(&l.map_err(words)?).map_err(words)?
        }
        "pdf" => std::fs::write(out, pdf(&jpeg(&im, 93)?, im.width(), im.height())).map_err(words)?,
        "heic" => {
            let t = out.with_extension("png");
            im.save_with_format(&t, ImageFormat::Png).map_err(words)?;
            let mut c = std::process::Command::new("/usr/bin/sips");
            c.args(["-s", "format", "heic", "-s", "formatOptions", "85"]).arg(&t).arg("--out").arg(out).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            let r = pack::run(c, job);
            let _ = std::fs::remove_file(t);
            if !r? { return Err("The Mac couldn't write this picture.".into()) }
        }
        _ => return Err("There is no such format.".into()),
    }
    Ok(())
}
/// One page, as large as the picture.
fn pdf(jpg: &[u8], w: u32, h: u32) -> Vec<u8> {
    // no page longer than A3 at 72 points an inch
    let k = (1191. / w.max(h) as f32).min(0.75);
    let (pw, ph) = (w as f32 * k, h as f32 * k);
    let draw = format!("q {pw:.2} 0 0 {ph:.2} 0 0 cm /P Do Q");
    let mut o = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut at = vec![];
    let parts: [(String, &[u8]); 5] = [
        ("<</Type/Catalog/Pages 2 0 R>>".into(), b""),
        ("<</Type/Pages/Kids[3 0 R]/Count 1>>".into(), b""),
        (format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 {pw:.2} {ph:.2}]/Resources<</XObject<</P 4 0 R>>>>/Contents 5 0 R>>"), b""),
        (format!("<</Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/DCTDecode/Length {}>>", jpg.len()), jpg),
        (format!("<</Length {}>>", draw.len()), draw.as_bytes()),
    ];
    for (i, (head, body)) in parts.iter().enumerate() {
        at.push(o.len());
        o.extend(format!("{} 0 obj\n{head}\n", i + 1).bytes());
        if !body.is_empty() {
            o.extend(b"stream\n");
            o.extend_from_slice(body);
            o.extend(b"\nendstream\n")
        }
        o.extend(b"endobj\n")
    }
    let x = o.len();
    o.extend(b"xref\n0 6\n0000000000 65535 f \n");
    for a in at {
        o.extend(format!("{a:010} 00000 n \n").bytes())
    }
    o.extend(format!("trailer\n<</Size 6/Root 1 0 R>>\nstartxref\n{x}\n%%EOF\n").bytes());
    o
}

// ---------------------------------------------------------------- archives

fn archive(p: &Path, base: &str, to: &str, out: &Path, job: &Job) -> Result<(), String> {
    let kind = match to { "zip" => Kind::Zip, "7z" => Kind::Seven, "tar" => Kind::Tar, "tar.gz" => Kind::Gz, "tar.xz" => Kind::Xz, "tar.bz2" => Kind::Bz2, "rar" => Kind::Rar, _ => return Err("There is no such format.".into()) };
    let root = pack::free(out.parent().unwrap_or(Path::new("")), &format!(".{base}.unpacked"), "");
    std::fs::create_dir(&root).map_err(|e| format!("Couldn't write there: {e}"))?;
    let l = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let r = pack::pour(p, base, &l, &root, job).and_then(|_| {
        let mut l: Vec<PathBuf> = std::fs::read_dir(&root).map_err(words)?.flatten().map(|e| e.path()).collect();
        l.sort();
        if l.is_empty() {
            return Err("There is nothing in this archive.".into());
        }
        job.done.store(0, Relaxed);
        pack::pack_as(kind, &l, out, job)
    });
    let _ = std::fs::remove_dir_all(&root);
    r?;
    // what came from the internet still did
    if cfg!(windows) {
        let mark = |p: &Path| PathBuf::from(format!("{}:Zone.Identifier", p.display()));
        if let Ok(m) = std::fs::read(mark(p)) {
            let _ = std::fs::write(mark(out), m);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- tables and text

fn cells(s: &str, sep: char) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut cell, mut quoted) = (vec![], vec![], String::new(), false);
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                cell.push('"');
                it.next();
            }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            c if c == sep && !quoted => row.push(std::mem::take(&mut cell)),
            '\r' if !quoted && it.peek() == Some(&'\n') => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row))
            }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row)
    }
    rows
}
fn sheet(rows: &[Vec<String>], sep: char) -> String {
    let q = |c: &String| if c.contains([sep, '"', '\n', '\r']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.clone() };
    rows.iter().map(|r| r.iter().map(q).collect::<Vec<_>>().join(&sep.to_string()) + "\r\n").collect()
}
fn table(p: &Path, to: &str, out: &Path) -> Result<(), String> {
    use serde_json::{Map, Value};
    let s = text(p)?;
    let l = p.to_string_lossy().to_lowercase();
    let rows = if l.ends_with(".json") {
        let v: Value = serde_json::from_str(&s).map_err(|e| format!("This JSON file has a mistake in line {}.", e.line()))?;
        let list = match v { Value::Array(a) => a, v @ Value::Object(_) => vec![v], _ => return Err("Only a list can become a table.".into()) };
        let mut heads: Vec<String> = vec![];
        for o in &list {
            for k in o.as_object().into_iter().flat_map(|o| o.keys()) {
                if !heads.contains(k) { heads.push(k.clone()) }
            }
        }
        let show = |v: Option<&Value>| match v { None | Some(Value::Null) => String::new(), Some(Value::String(s)) => s.clone(), Some(v) => v.to_string() };
        if heads.is_empty() {
            list.iter().map(|r| r.as_array().map_or_else(|| vec![show(Some(r))], |a| a.iter().map(|v| show(Some(v))).collect())).collect()
        } else {
            std::iter::once(heads.clone()).chain(list.iter().map(|o| heads.iter().map(|h| show(o.get(h))).collect())).collect()
        }
    } else {
        // some countries write their CSV files with semicolons
        let first = s.lines().next().unwrap_or("");
        let sep = if l.ends_with(".tsv") { '\t' } else if first.matches(';').count() > first.matches(',').count() { ';' } else { ',' };
        cells(&s, sep)
    };
    let r = match to {
        "json" => {
            let Some(h) = rows.first() else { return Err("There is nothing in this table.".into()) };
            let v: Vec<Value> = rows[1..].iter().map(|r| Value::Object(h.iter().enumerate().map(|(i, k)| (k.clone(), r.get(i).map_or(Value::Null, |c| {
                // numbers become numbers, unless something would get lost, as in 007
                c.parse::<serde_json::Number>().ok().filter(|n| n.to_string() == *c).map_or_else(|| Value::String(c.clone()), Value::Number)
            }))).collect::<Map<_, _>>())).collect();
            serde_json::to_string_pretty(&v).map_err(words)?
        }
        "tsv" => sheet(&rows, '\t'),
        _ => sheet(&rows, ','),
    };
    std::fs::write(out, r).map_err(words)
}
/// Markdown as a page that opens in any browser: headings, lists, quotes, code, links and emphasis.
fn html(md: &str, title: &str) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let inline = |s: &str| {
        let mut o = String::new();
        for (i, part) in s.split('`').enumerate() {
            if i % 2 == 1 {
                o += &format!("<code>{}</code>", esc(part));
                continue;
            }
            let mut t = esc(part);
            for (m, tag) in [("**", "strong"), ("__", "strong"), ("~~", "del"), ("*", "em")] {
                let v: Vec<&str> = t.split(m).collect();
                if v.len() > 2 {
                    let odd = v.len() % 2 == 0;
                    let n = v.len();
                    t = v.into_iter().enumerate().map(|(i, x)| if i == 0 { x.to_string() } else if odd && i == n - 1 { format!("{m}{x}") } else if i % 2 == 1 { format!("<{tag}>{x}") } else { format!("</{tag}>{x}") }).collect()
                }
            }
            // [words](address), and only addresses that can do no harm
            let mut rest = t.as_str();
            let mut u = String::new();
            while let Some(a) = rest.find('[') {
                let Some((w, l)) = rest[a..].find("](").and_then(|m| { let e = rest[a + m..].find(')')?; Some((&rest[a + 1..a + m], &rest[a + m + 2..a + m + e])) }) else { break };
                let end = a + 1 + w.len() + 2 + l.len() + 1;
                let ok = ["http://", "https://", "mailto:", "#"].iter().any(|p| l.starts_with(p)) || !l.contains(':');
                let img = rest[..a].ends_with('!');
                u += &rest[..a - img as usize];
                u += &if !ok { w.to_string() } else if img { format!("<img src=\"{l}\" alt=\"{w}\">") } else { format!("<a href=\"{l}\">{w}</a>") };
                rest = &rest[end..]
            }
            o += &(u + rest)
        }
        o
    };
    let (mut o, mut open, mut para, mut code) = (String::new(), "", String::new(), false);
    let shut = |o: &mut String, para: &mut String| if !para.is_empty() { *o += &format!("<p>{}</p>\n", inline(para.trim())); para.clear() };
    for l in md.lines() {
        if l.trim_start().starts_with("```") {
            shut(&mut o, &mut para);
            o += if code { "</code></pre>\n" } else { "<pre><code>" };
            code = !code;
            continue;
        }
        if code {
            o += &(esc(l) + "\n");
            continue;
        }
        let t = l.trim();
        let item = t.strip_prefix("- ").or(t.strip_prefix("* ")).or(t.strip_prefix("+ ")).map(|x| ("ul", x)).or_else(|| t.split_once(". ").filter(|x| !x.0.is_empty() && x.0.chars().all(|c| c.is_ascii_digit())).map(|x| ("ol", x.1)));
        if item.map_or("", |i| i.0) != open {
            shut(&mut o, &mut para);
            if !open.is_empty() { o += &format!("</{open}>\n") }
            open = item.map_or("", |i| i.0);
            if !open.is_empty() { o += &format!("<{open}>\n") }
        }
        let n = t.chars().take_while(|c| *c == '#').count();
        if let Some((_, x)) = item {
            o += &format!("<li>{}</li>\n", inline(x))
        } else if (1..=6).contains(&n) && t[n..].starts_with(' ') {
            shut(&mut o, &mut para);
            o += &format!("<h{n}>{}</h{n}>\n", inline(t[n..].trim().trim_end_matches('#').trim()))
        } else if t.len() > 2 && (t.chars().all(|c| c == '-') || t.chars().all(|c| c == '*')) {
            shut(&mut o, &mut para);
            o += "<hr>\n"
        } else if let Some(x) = t.strip_prefix('>') {
            shut(&mut o, &mut para);
            o += &format!("<blockquote>{}</blockquote>\n", inline(x.trim()))
        } else if t.is_empty() {
            shut(&mut o, &mut para)
        } else {
            para += t;
            para.push(' ')
        }
    }
    shut(&mut o, &mut para);
    if !open.is_empty() { o += &format!("</{open}>\n") }
    if code { o += "</code></pre>\n" }
    format!("<!doctype html>\n<html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{}</title>\n<style>body{{max-width:44rem;margin:3rem auto;padding:0 1rem;font:17px/1.6 system-ui,sans-serif}}pre{{padding:1rem;overflow:auto;background:#8881;border-radius:8px}}code{{font-family:ui-monospace,monospace}}blockquote{{margin:0;padding-left:1rem;border-left:3px solid #8886}}img{{max-width:100%}}:root{{color-scheme:light dark}}</style></head>\n<body>\n{o}</body></html>\n", esc(title))
}

// ---------------------------------------------------------------- sound and films

#[cfg(target_os = "macos")]
fn media(g: Group, p: &Path, to: &str, out: &Path, job: &Job) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let quiet = |mut c: Command| { c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()); c };
    let film = |how: &str, out: &Path| {
        let mut c = Command::new("/usr/bin/avconvert");
        c.args(["--replace", "-p", how, "-s"]).arg(p).arg("-o").arg(out);
        quiet(c)
    };
    let ok = match (g, to) {
        (Group::Film, "m4a") => pack::run(film("PresetAppleM4A", out), job)?,
        // the same film in another wrapping loses nothing; only when that can't be is it packed anew
        (Group::Film, _) => pack::run(film("PresetPassthrough", out), job)? || pack::run(film("PresetHighestQuality", out), job)?,
        _ => {
            let how: &[&str] = match to {
                "m4a" => &["-f", "m4af", "-d", "aac", "-b", "256000", "-q", "127"],
                "alac.m4a" => &["-f", "m4af", "-d", "alac"],
                "wav" => &["-f", "WAVE", "-d", "LEI16"],
                "flac" => &["-f", "flac", "-d", "flac"],
                _ => &["-f", "AIFF", "-d", "BEI16"],
            };
            let mut c = Command::new("/usr/bin/afconvert");
            c.args(how).arg(p).arg(out);
            pack::run(quiet(c), job)?
        }
    };
    if ok { Ok(()) } else { Err("The Mac has no reader for this kind of file.".into()) }
}
#[cfg(windows)]
fn media(g: Group, p: &Path, to: &str, out: &Path, job: &Job) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows_future::AsyncStatus;
    use windows::Media::MediaProperties::{AudioEncodingQuality as A, MediaEncodingProfile as P, VideoEncodingQuality as V};
    use windows::Media::Transcoding::{MediaTranscoder, TranscodeFailureReason as F};
    use windows::Storage::{CreationCollisionOption, StorageFile, StorageFolder};
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    let r = (|| -> windows::core::Result<Result<(), String>> {
        let dir = out.parent().unwrap_or(Path::new(""));
        let src = StorageFile::GetFileFromPathAsync(&HSTRING::from(p.as_os_str()))?.join()?;
        let dst = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(dir.as_os_str()))?.join()?.CreateFileAsync(&HSTRING::from(out.file_name().unwrap_or_default()), CreationCollisionOption::ReplaceExisting)?.join()?;
        let how = match to {
            "mp3" => P::CreateMp3(A::High)?,
            "m4a" => P::CreateM4a(A::High)?,
            "alac.m4a" => P::CreateAlac(A::High)?,
            "wav" => P::CreateWav(A::High)?,
            "flac" => P::CreateFlac(A::High)?,
            "wma" => P::CreateWma(A::High)?,
            // as large and as fast as the film already is
            "wmv" => P::CreateWmv(V::Auto)?,
            _ => P::CreateMp4(V::Auto)?,
        };
        let t = MediaTranscoder::new()?;
        let ready = t.PrepareFileTranscodeAsync(&src, &dst, &how)?.join()?;
        if !ready.CanTranscode()? {
            return Ok(Err(match ready.FailureReason()? {
                F::CodecNotFound => "Windows has no reader for this kind of file. The free “Web Media Extensions” in the Microsoft Store add OGG, Opus and WebM.".into(),
                F::InvalidProfile => "Windows can't make this kind of file here.".into(),
                _ => if g == Group::Film { "This film can't be read." } else { "This sound can't be read." }.to_string(),
            }));
        }
        let go = ready.TranscodeAsync()?;
        job.total.store(1000, Relaxed);
        let done = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let d = done.clone();
        go.SetProgress(&windows_future::AsyncActionProgressHandler::new(move |_, v: windows::core::Ref<'_, f64>| {
            d.store((*v * 10.) as u64, Relaxed);
            Ok(())
        }))?;
        while go.Status()? == AsyncStatus::Started {
            job.done.store(done.load(Relaxed), Relaxed);
            if job.stop.load(Relaxed) {
                go.Cancel()?;
                return Ok(Err("Stopped".into()));
            }
            std::thread::sleep(std::time::Duration::from_millis(50))
        }
        go.GetResults()?;
        Ok(Ok(()))
    })();
    r.unwrap_or_else(|e| Err(format!("Windows couldn't convert it. ({})", e.message().lines().next().unwrap_or("").trim())))
}
#[cfg(not(any(windows, target_os = "macos")))]
fn media(_: Group, _: &Path, _: &str, _: &Path, _: &Job) -> Result<(), String> {
    Err("There is no converter for sound here.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scratch(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ss-convert-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn go(p: &Path, to: &str) -> Result<PathBuf, String> {
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        let base = pack::stem(&name).or(name.rsplit_once('.').map(|x| x.0)).unwrap().to_string();
        let out = p.with_file_name(format!("{base}-out.{}", to.strip_prefix("alac.").unwrap_or(to)));
        one(group(&name).unwrap(), p, &base, to, &out, &Job::new(String::new())).map(|_| out)
    }
    #[test]
    fn only_what_fits() {
        let t = |n: &[&str]| targets(n).iter().map(|t| t.1).collect::<Vec<_>>();
        assert!(t(&["a.zip"]).contains(&"tar.gz") && !t(&["a.zip"]).contains(&"zip") && !t(&["a.zip"]).iter().any(|x| matches!(*x, "mp3" | "png")));
        assert!(t(&["b.rar", "c.tar.xz"]).contains(&"zip"));
        assert!(t(&["song.flac"]).contains(&"m4a") && !t(&["song.flac"]).contains(&"zip"));
        assert!(t(&["a.jpeg"]).contains(&"png") && !t(&["a.jpeg"]).contains(&"jpg"));
        assert!(t(&["a.png", "a.mp3"]).is_empty() && t(&["program.exe"]).is_empty() && t(&["noending"]).is_empty());
    }
    #[test]
    fn pictures_of_every_kind() {
        let d = scratch("pic");
        let p = d.join("a.png");
        image::RgbaImage::from_fn(40, 24, |x, y| image::Rgba([x as u8 * 6, y as u8 * 10, 90, if x < 20 { 255 } else { 0 }])).save(&p).unwrap();
        for to in ["jpg", "webp", "gif", "tiff", "bmp", "ico", "pdf"] {
            let o = go(&p, to).unwrap_or_else(|e| panic!("{to}: {e}"));
            let b = std::fs::read(&o).unwrap();
            if to == "pdf" {
                assert!(b.starts_with(b"%PDF-") && b.ends_with(b"%%EOF\n"));
                continue;
            }
            let i = image::load_from_memory(&b).unwrap().to_rgba8();
            assert_eq!(i.dimensions(), if to == "ico" { (32, 32) } else { (40, 24) }, "{to}");
            if to == "jpg" || to == "bmp" { assert!(i.get_pixel(35, 10).0[..3].iter().all(|c| *c > 240), "{to}: clear parts turn white") }
        }
        let h = d.join("w.heic");
        std::fs::write(&h, include_bytes!("../tests/dynamic.heic")).unwrap();
        assert!(image::open(go(&h, "png").unwrap()).unwrap().width() > 10);
        std::fs::remove_dir_all(d).unwrap()
    }
    #[test]
    fn archives_round_and_round() {
        let d = scratch("pack");
        std::fs::create_dir_all(d.join("in/things/empty")).unwrap();
        std::fs::write(d.join("in/things/a.txt"), "hello ".repeat(5000)).unwrap();
        std::fs::write(d.join("in/ünïcode b.bin"), (0..70_000u32).map(|i| (i.wrapping_mul(i) >> 7) as u8).collect::<Vec<_>>()).unwrap();
        let look = |r: &Path| {
            let (mut l, mut todo) = (vec![], vec![r.to_path_buf()]);
            while let Some(p) = todo.pop() {
                for e in std::fs::read_dir(p).unwrap().flatten() {
                    let n = e.path().strip_prefix(r).unwrap().to_string_lossy().replace('\\', "/");
                    if e.path().is_dir() { todo.push(e.path()); l.push((n, vec![])) } else { l.push((n, std::fs::read(e.path()).unwrap())) }
                }
            }
            l.sort();
            l
        };
        let want = look(&d.join("in"));
        let l: Vec<PathBuf> = std::fs::read_dir(d.join("in")).unwrap().flatten().map(|e| e.path()).collect();
        let mut at = d.join("x.zip");
        pack::pack_as(Kind::Zip, &l, &at, &Job::new(String::new())).unwrap();
        for to in ["7z", "tar.gz", "tar.xz", "tar.bz2", "tar", "zip"] {
            at = go(&at, to).unwrap_or_else(|e| panic!("{to}: {e}"));
            let r = d.join(format!("see-{to}"));
            std::fs::create_dir(&r).unwrap();
            let n = at.file_name().unwrap().to_string_lossy().into_owned();
            pack::pour(&at, pack::stem(&n).unwrap(), &n, &r, &Job::new(String::new())).unwrap();
            assert_eq!(look(&r), want, "{to}")
        }
        assert!(!std::fs::read_dir(&d).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("unpacked")), "nothing is left behind");
        std::fs::remove_dir_all(d).unwrap()
    }
    #[test]
    fn tables_and_pages() {
        let d = scratch("table");
        let p = d.join("t.csv");
        std::fs::write(&p, "name,age,zip\r\n\"Ann, B.\",31,007\r\n\"say \"\"hi\"\"\",2.5,\r\n").unwrap();
        let j = go(&p, "json").unwrap();
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&j).unwrap()).unwrap();
        assert_eq!((v[0]["name"].as_str(), v[0]["age"].as_i64(), v[0]["zip"].as_str(), v[1]["name"].as_str()), (Some("Ann, B."), Some(31), Some("007"), Some("say \"hi\"")));
        let c = cells(&std::fs::read_to_string(go(&j, "csv").unwrap()).unwrap(), ',');
        let col = |n: &str| c[0].iter().position(|x| x == n).unwrap();
        assert_eq!((c[1][col("name")].as_str(), c[2][col("age")].as_str()), ("Ann, B.", "2.5"));
        let h = html("# Hi *you*\n\ntext with `a<b` and [link](https://x.y) and [bad](javascript:alert(1))\n\n- one\n- **two**\n", "t");
        assert!(h.contains("<h1>Hi <em>you</em></h1>") && h.contains("<code>a&lt;b</code>") && h.contains("<a href=\"https://x.y\">link</a>") && !h.contains("javascript") && h.contains("<li><strong>two</strong></li>"), "{h}");
        std::fs::remove_dir_all(d).unwrap()
    }
    /// The system's own converters, where there are any.
    #[test]
    #[cfg(any(windows, target_os = "macos"))]
    fn sound_through_the_system() {
        let d = scratch("sound");
        let p = d.join("tone.wav");
        let s: Vec<u8> = (0..44100 * 2).flat_map(|i| (((i as f32 * 440. * std::f32::consts::TAU / 44100.).sin() * 12000.) as i16).to_le_bytes()).collect();
        let mut w = b"RIFF".to_vec();
        w.extend((36 + s.len() as u32).to_le_bytes());
        w.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        w.extend(44100u32.to_le_bytes());
        w.extend(88200u32.to_le_bytes());
        w.extend(b"\x02\0\x10\0data");
        w.extend((s.len() as u32).to_le_bytes());
        w.extend(s);
        std::fs::write(&p, w).unwrap();
        for (_, to) in targets(&["tone.wav"]) {
            match go(&p, to) {
                Ok(o) => {
                    let n = std::fs::metadata(&o).unwrap().len();
                    eprintln!("wav to {to}: {n} bytes");
                    assert!(n > 3000, "{to}")
                }
                // Windows Server comes without its media parts
                Err(e) if std::env::var_os("CI").is_some() && cfg!(windows) => eprintln!("wav to {to}: {e}"),
                Err(e) => panic!("{to}: {e}"),
            }
        }
        std::fs::remove_dir_all(d).unwrap()
    }
}
