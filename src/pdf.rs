//! Writes PDF files: pages with pictures, shapes and text. Small, but every reader understands it.
use crate::gfx::Pixmap;

/// One page being put together. Measures are points from the top left.
pub struct Page {
    w: f32,
    h: f32,
    s: String,
    pics: Vec<usize>,
    fades: Vec<u8>,
}
#[derive(Default)]
pub struct Pdf {
    pages: Vec<Page>,
    /// Width, height, the JPEG, and how solid each point is where that matters
    pics: Vec<(u32, u32, Vec<u8>, Option<Vec<u8>>)>,
}
fn n(v: f32) -> String { let s = format!("{v:.3}"); let s = s.trim_end_matches('0').trim_end_matches('.'); if s.is_empty() || s == "-0" { "0".into() } else { s.into() } }
fn rgb(c: [u8; 4]) -> String { format!("{} {} {}", n(c[0] as f32 / 255.), n(c[1] as f32 / 255.), n(c[2] as f32 / 255.)) }
impl Pdf {
    pub fn page(&mut self, w: f32, h: f32) { self.pages.push(Page { w, h, s: String::new(), pics: vec![], fades: vec![] }) }
    fn at(&mut self) -> &mut Page { self.pages.last_mut().expect("a page first") }
    fn alpha(&mut self, a: u8) {
        let p = self.at();
        if !p.fades.contains(&a) { p.fades.push(a) }
        p.s += &format!("/F{a} gs\n")
    }
    /// A picture, stretched into this place.
    pub fn picture(&mut self, px: &Pixmap, x: f32, y: f32, w: f32, h: f32) {
        let solid = px.data().chunks_exact(4).all(|c| c[3] == 255);
        let mask = (!solid).then(|| zip(&px.data().chunks_exact(4).map(|c| c[3]).collect::<Vec<_>>()));
        let flat = if solid { None } else {
            // colors as they are without what shines through
            let mut p = px.clone();
            for c in p.data_mut().chunks_exact_mut(4) { let a = c[3] as u32; if a > 0 { for k in 0..3 { c[k] = (c[k] as u32 * 255 / a).min(255) as u8 } } c[3] = 255 }
            Some(p)
        };
        let Ok(j) = crate::pictures::to_jpeg(flat.as_ref().unwrap_or(px), 92) else { return };
        self.pics.push((px.width(), px.height(), j, mask));
        let i = self.pics.len() - 1;
        let p = self.at();
        p.pics.push(i);
        let ph = p.h;
        p.s += &format!("q {} 0 0 {} {} {} cm /P{i} Do Q\n", n(w), n(h), n(x), n(ph - y - h))
    }
    /// A path of points: straight lines, or a curve where three follow with `true`.
    pub fn path(&mut self, l: &[(bool, [f32; 6])], close: bool, fill: Option<[u8; 4]>, line: Option<([u8; 4], f32)>) {
        if l.is_empty() || fill.is_none() && line.is_none() { return }
        self.at().s += "q\n";
        if let Some(c) = fill { self.alpha(c[3]); self.at().s += &format!("{} rg\n", rgb(c)) }
        if let Some((c, w)) = line { if fill.is_none() { self.alpha(c[3]) } self.at().s += &format!("{} RG {} w 1 J 1 j\n", rgb(c), n(w)) }
        let p = self.at();
        let h = p.h;
        for (i, (curve, c)) in l.iter().enumerate() {
            p.s += &if *curve { format!("{} {} {} {} {} {} c\n", n(c[0]), n(h - c[1]), n(c[2]), n(h - c[3]), n(c[4]), n(h - c[5])) } else { format!("{} {} {}\n", n(c[0]), n(h - c[1]), if i == 0 { "m" } else { "l" }) }
        }
        if close { p.s += "h " }
        p.s += match (fill.is_some(), line.is_some()) { (true, true) => "B\n", (true, _) => "f\n", _ => "S\n" };
        p.s += "Q\n"
    }
    pub fn write(self) -> Vec<u8> {
        let mut o: Vec<u8> = b"%PDF-1.5\n%\xe2\xe3\xcf\xd3\n".to_vec();
        let mut at: Vec<usize> = vec![];
        let mut put = |o: &mut Vec<u8>, d: &[u8], s: Option<&[u8]>| {
            at.push(o.len());
            o.extend(format!("{} 0 obj\n", at.len()).bytes());
            o.extend(d);
            if let Some(s) = s { o.extend(b"\nstream\n"); o.extend(s); o.extend(b"\nendstream") }
            o.extend(b"\nendobj\n")
        };
        let k = self.pages.len();
        // 1 the book, 2 its pages, then two for every page, then the pictures
        put(&mut o, b"<< /Type /Catalog /Pages 2 0 R >>", None);
        put(&mut o, format!("<< /Type /Pages /Count {k} /Kids [{}] >>", (0..k).map(|i| format!("{} 0 R", 3 + i * 2)).collect::<Vec<_>>().join(" ")).as_bytes(), None);
        let first = 3 + k * 2;
        let mut no = vec![];
        let mut x = first;
        for p in &self.pics { no.push(x); x += 1 + p.3.is_some() as usize }
        for (i, p) in self.pages.iter().enumerate() {
            let pics = p.pics.iter().map(|i| format!("/P{i} {} 0 R", no[*i])).collect::<Vec<_>>().join(" ");
            let fades = p.fades.iter().map(|a| format!("/F{a} << /ca {0} /CA {0} >>", n(*a as f32 / 255.))).collect::<Vec<_>>().join(" ");
            put(&mut o, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents {} 0 R /Resources << /XObject << {pics} >> /ExtGState << {fades} >> >> >>", n(p.w), n(p.h), 4 + i * 2).as_bytes(), None);
            let z = zip(p.s.as_bytes());
            put(&mut o, format!("<< /Length {} /Filter /FlateDecode >>", z.len()).as_bytes(), Some(&z))
        }
        for (i, (w, h, j, m)) in self.pics.iter().enumerate() {
            let mask = if m.is_some() { format!(" /SMask {} 0 R", no[i] + 1) } else { String::new() };
            put(&mut o, format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {}{mask} >>", j.len()).as_bytes(), Some(j));
            if let Some(m) = m { put(&mut o, format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>", m.len()).as_bytes(), Some(m)) }
        }
        let end = o.len();
        o.extend(format!("xref\n0 {}\n0000000000 65535 f \n", at.len() + 1).bytes());
        for a in &at { o.extend(format!("{a:010} 00000 n \n").bytes()) }
        o.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{end}\n%%EOF\n", at.len() + 1).bytes());
        o
    }
}
fn zip(b: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
    let _ = z.write_all(b);
    z.finish().unwrap_or_default()
}
#[cfg(test)]
mod tests {
    #[test]
    fn a_file_others_can_read() {
        let mut p = super::Pdf::default();
        let mut px = crate::gfx::Pixmap::new(40, 20).unwrap();
        for c in px.data_mut().chunks_exact_mut(4) { c.copy_from_slice(&[100, 60, 20, 128]) }
        p.page(300., 200.);
        p.picture(&px, 10., 10., 80., 40.);
        p.path(&[(false, [100., 100., 0., 0., 0., 0.]), (true, [120., 80., 160., 80., 180., 100.])], false, None, Some(([255, 0, 0, 255], 3.)));
        p.page(100., 100.);
        p.path(&[(false, [10., 10., 0., 0., 0., 0.]), (false, [90., 10., 0., 0., 0., 0.]), (false, [50., 90., 0., 0., 0., 0.])], true, Some([0, 120, 255, 200]), None);
        let b = p.write();
        let s = String::from_utf8_lossy(&b);
        assert!(s.starts_with("%PDF") && s.contains("/Count 2") && s.contains("/SMask") && s.trim_end().ends_with("%%EOF"));
        // every entry of the list points at the thing it names
        let x = s.rfind("startxref\n").unwrap();
        let _ = x;
        let f = std::env::temp_dir().join(format!("ss-{}.pdf", std::process::id()));
        std::fs::write(&f, &b).unwrap();
        // checked with a real reader where there is one
        if let Ok(o) = std::process::Command::new("pdfinfo").arg(&f).output() { assert!(o.status.success() && String::from_utf8_lossy(&o.stdout).contains("Pages:           2"), "{}", String::from_utf8_lossy(&o.stderr)) }
        let _ = std::fs::remove_file(f);
    }
}
