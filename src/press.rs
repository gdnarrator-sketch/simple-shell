//! News: what papers and broadcasters of a country publish as feeds, fetched straight from them. Nobody in between
//! learns what somebody reads, and no program decides what they see: the newest comes first.
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

/// Name, address.
pub type Source = (&'static str, &'static str);
/// Country, and the feeds of papers and broadcasters there: public ones and large private ones, of more than one view.
pub const LANDS: &[(&str, &[Source])] = &[
    ("AR", &[("La Nación", "https://www.lanacion.com.ar/arc/outboundfeeds/rss/?outputType=xml"), ("Clarín", "https://www.clarin.com/rss/lo-ultimo/"), ("Página 12", "https://www.pagina12.com.ar/rss/portada")]),
    ("AU", &[("ABC News", "https://www.abc.net.au/news/feed/51120/rss.xml"), ("Sydney Morning Herald", "https://www.smh.com.au/rss/feed.xml"), ("SBS News", "https://www.sbs.com.au/news/topic/latest/feed")]),
    ("AT", &[("ORF", "https://rss.orf.at/news.xml"), ("Der Standard", "https://www.derstandard.at/rss"), ("Die Presse", "https://www.diepresse.com/rss/")]),
    ("BE", &[("VRT NWS", "https://www.vrt.be/vrtnws/nl.rss.articles.xml"), ("RTBF", "https://rss.rtbf.be/article/rss/highlight_rtbf_info.xml?source=internal"), ("De Standaard", "https://www.standaard.be/rss/section/1f2838d4-99ea-49f0-9102-138784c7ea7c")]),
    ("BR", &[("G1", "https://g1.globo.com/rss/g1/"), ("Folha de S.Paulo", "https://feeds.folha.uol.com.br/emcimadahora/rss091.xml"), ("Agência Brasil", "https://agenciabrasil.ebc.com.br/rss/ultimasnoticias/feed.xml")]),
    ("CA", &[("CBC News", "https://www.cbc.ca/webfeed/rss/rss-topstories"), ("Global News", "https://globalnews.ca/feed/"), ("National Post", "https://nationalpost.com/feed/")]),
    ("CL", &[("Cooperativa", "https://www.cooperativa.cl/noticias/site/tax/port/all/rss_3___1.xml"), ("La Tercera", "https://www.latercera.com/arc/outboundfeeds/rss/?outputType=xml")]),
    ("CN", &[("China News Service", "https://www.chinanews.com.cn/rss/scroll-news.xml"), ("BBC 中文", "https://feeds.bbci.co.uk/zhongwen/simp/rss.xml")]),
    ("CO", &[("El Tiempo", "https://www.eltiempo.com/rss/colombia.xml"), ("El Espectador", "https://www.elespectador.com/arc/outboundfeeds/rss/?outputType=xml")]),
    ("CZ", &[("ČT24", "https://ct24.ceskatelevize.cz/rss/hlavni-zpravy"), ("iDNES", "https://servis.idnes.cz/rss.aspx?c=zpravodaj"), ("Novinky", "https://www.novinky.cz/rss")]),
    ("DK", &[("DR", "https://www.dr.dk/nyheder/service/feeds/allenyheder"), ("Politiken", "https://politiken.dk/rss/senestenyt.rss"), ("Berlingske", "https://www.berlingske.dk/content/rss")]),
    ("EG", &[("Egypt Independent", "https://egyptindependent.com/feed/"), ("Daily News Egypt", "https://www.dailynewsegypt.com/feed/"), ("Youm7", "https://www.youm7.com/rss/SectionRss?SectionID=65")]),
    ("FI", &[("Yle", "https://feeds.yle.fi/uutiset/v1/majorHeadlines/YLE_UUTISET.rss"), ("Helsingin Sanomat", "https://www.hs.fi/rss/tuoreimmat.xml"), ("Iltalehti", "https://www.iltalehti.fi/rss/uutiset.xml")]),
    ("FR", &[("Le Monde", "https://www.lemonde.fr/rss/une.xml"), ("France Info", "https://www.francetvinfo.fr/titres.rss"), ("Le Figaro", "https://www.lefigaro.fr/rss/figaro_actualites.xml")]),
    ("DE", &[("Tagesschau", "https://www.tagesschau.de/index~rss2.xml"), ("Die Zeit", "https://newsfeed.zeit.de/index"), ("FAZ", "https://www.faz.net/rss/aktuell/"), ("Spiegel", "https://www.spiegel.de/schlagzeilen/index.rss")]),
    ("GR", &[("Kathimerini", "https://www.kathimerini.gr/feed/"), ("Naftemporiki", "https://www.naftemporiki.gr/feed/"), ("EfSyn", "https://www.efsyn.gr/rss.xml")]),
    ("IN", &[("The Hindu", "https://www.thehindu.com/feeder/default.rss"), ("Times of India", "https://timesofindia.indiatimes.com/rssfeedstopstories.cms"), ("Indian Express", "https://indianexpress.com/feed/")]),
    ("ID", &[("Antara", "https://www.antaranews.com/rss/terkini.xml"), ("Tempo", "https://rss.tempo.co/nasional"), ("CNN Indonesia", "https://www.cnnindonesia.com/nasional/rss")]),
    ("IE", &[("RTÉ", "https://www.rte.ie/feeds/rss/?index=/news/"), ("The Journal", "https://www.thejournal.ie/feed/"), ("Irish Independent", "https://www.independent.ie/rss")]),
    ("IL", &[("Times of Israel", "https://www.timesofisrael.com/feed/"), ("Ynet", "https://www.ynet.co.il/Integration/StoryRss2.xml"), ("Haaretz", "https://www.haaretz.com/srv/haaretz-latest-headlines")]),
    ("IT", &[("ANSA", "https://www.ansa.it/sito/ansait_rss.xml"), ("la Repubblica", "https://www.repubblica.it/rss/homepage/rss2.0.xml"), ("Il Sole 24 Ore", "https://www.ilsole24ore.com/rss/italia.xml")]),
    ("JP", &[("NHK", "https://www3.nhk.or.jp/rss/news/cat0.xml"), ("Asahi", "https://www.asahi.com/rss/asahi/newsheadlines.rdf"), ("Mainichi", "https://mainichi.jp/rss/etc/mainichi-flash.rss")]),
    ("MX", &[("El Universal", "https://www.eluniversal.com.mx/arc/outboundfeeds/rss/?outputType=xml"), ("La Jornada", "https://www.jornada.com.mx/rss/edicion.xml?v=1"), ("Excélsior", "https://www.excelsior.com.mx/rss.xml")]),
    ("NL", &[("NOS", "https://feeds.nos.nl/nosnieuwsalgemeen"), ("NU.nl", "https://www.nu.nl/rss/Algemeen"), ("de Volkskrant", "https://www.volkskrant.nl/voorpagina/rss.xml")]),
    ("NZ", &[("RNZ", "https://www.rnz.co.nz/rss/national.xml"), ("NZ Herald", "https://www.nzherald.co.nz/arc/outboundfeeds/rss/curated/78/?outputType=xml"), ("Stuff", "https://www.stuff.co.nz/rss")]),
    ("NG", &[("Punch", "https://punchng.com/feed/"), ("Premium Times", "https://www.premiumtimesng.com/feed"), ("Vanguard", "https://www.vanguardngr.com/feed/")]),
    ("NO", &[("NRK", "https://www.nrk.no/toppsaker.rss"), ("VG", "https://www.vg.no/rss/feed"), ("Aftenposten", "https://www.aftenposten.no/rss")]),
    ("PH", &[("Rappler", "https://www.rappler.com/feed/"), ("Inquirer", "https://www.inquirer.net/fullfeed"), ("Philstar", "https://www.philstar.com/rss/headlines")]),
    ("PL", &[("TVN24", "https://tvn24.pl/najnowsze.xml"), ("RMF24", "https://www.rmf24.pl/feed"), ("Rzeczpospolita", "https://www.rp.pl/rss_main")]),
    ("PT", &[("RTP", "https://www.rtp.pt/noticias/rss"), ("Público", "https://feeds.feedburner.com/PublicoRSS"), ("Observador", "https://observador.pt/feed/")]),
    ("RO", &[("Digi24", "https://www.digi24.ro/rss"), ("HotNews", "https://hotnews.ro/feed"), ("Agerpres", "https://www.agerpres.ro/rss")]),
    ("ZA", &[("News24", "https://feeds.24.com/articles/news24/TopStories/rss"), ("Daily Maverick", "https://www.dailymaverick.co.za/dmrss/"), ("SABC News", "https://www.sabcnews.com/sabcnews/feed/")]),
    ("KR", &[("Yonhap", "https://www.yna.co.kr/rss/news.xml"), ("Chosun Ilbo", "https://www.chosun.com/arc/outboundfeeds/rss/?outputType=xml"), ("Hankyoreh", "https://www.hani.co.kr/rss/")]),
    ("ES", &[("El País", "https://feeds.elpais.com/mrss-s/pages/ep/site/elpais.com/portada"), ("El Mundo", "https://e00-elmundo.uecdn.es/elmundo/rss/portada.xml"), ("ABC", "https://www.abc.es/rss/2.0/portada/")]),
    ("SE", &[("SVT", "https://www.svt.se/nyheter/rss.xml"), ("Dagens Nyheter", "https://www.dn.se/rss/"), ("Svenska Dagbladet", "https://www.svd.se/feed/articles.rss")]),
    ("CH", &[("SRF", "https://www.srf.ch/news/bnf/rss/1646"), ("NZZ", "https://www.nzz.ch/recent.rss"), ("RTS", "https://www.rts.ch/info/?format=rss/news")]),
    ("TR", &[("TRT Haber", "https://www.trthaber.com/sondakika.rss"), ("Hürriyet", "https://www.hurriyet.com.tr/rss/anasayfa"), ("BBC Türkçe", "https://feeds.bbci.co.uk/turkce/rss.xml")]),
    ("UA", &[("Ukrainska Pravda", "https://www.pravda.com.ua/rss/"), ("Ukrinform", "https://www.ukrinform.ua/rss/block-lastnews"), ("NV", "https://nv.ua/rss/all.xml")]),
    ("GB", &[("BBC News", "https://feeds.bbci.co.uk/news/rss.xml"), ("The Guardian", "https://www.theguardian.com/uk/rss"), ("Sky News", "https://feeds.skynews.com/feeds/rss/home.xml"), ("The Telegraph", "https://www.telegraph.co.uk/rss.xml")]),
    ("US", &[("NPR", "https://feeds.npr.org/1001/rss.xml"), ("The New York Times", "https://rss.nytimes.com/services/xml/rss/nyt/HomePage.xml"), ("Fox News", "https://moxie.foxnews.com/google-publisher/latest.xml"), ("CBS News", "https://www.cbsnews.com/latest/rss/main"), ("PBS NewsHour", "https://www.pbs.org/newshour/feeds/rss/headlines")]),
];
pub fn land(code: &str) -> &'static [Source] {
    LANDS.iter().find(|l| l.0 == code).map_or(&[], |l| l.1)
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    /// Empty: where the computer is set to
    pub land: String,
    /// Sources that are switched off, by address
    pub off: Vec<String>,
    /// Sources somebody added: name, address
    pub own: Vec<(String, String)>,
    /// Kept for later
    pub kept: Vec<Story>,
}
impl Choice {
    pub fn sources(&self, land_: &str) -> Vec<(String, String)> {
        land(if self.land.is_empty() { land_ } else { &self.land }).iter().map(|s| (s.0.to_string(), s.1.to_string())).chain(self.own.iter().cloned()).collect()
    }
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Story {
    pub title: String,
    pub about: String,
    pub link: String,
    pub pic: String,
    pub from: String,
    /// Seconds since 1970, 0 if the feed doesn't say
    pub at: i64,
}

// ---------------------------------------------------------------- reading a feed

/// Turns `&amp;` and its kind into letters, once.
fn plain(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut r = s;
    while let Some(i) = r.find('&') {
        o.push_str(&r[..i]);
        r = &r[i..];
        let e = r.as_bytes().iter().take(12).position(|b| *b == b';');
        let c = e.and_then(|e| {
            let n = &r[1..e];
            Some(match n {
                "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', "nbsp" => ' ',
                "ndash" => '–', "mdash" => '—', "hellip" => '…', "rsquo" => '’', "lsquo" => '‘', "rdquo" => '”', "ldquo" => '“',
                "eacute" => 'é', "egrave" => 'è', "agrave" => 'à', "ccedil" => 'ç', "uuml" => 'ü', "ouml" => 'ö', "auml" => 'ä', "szlig" => 'ß', "ntilde" => 'ñ', "aacute" => 'á', "iacute" => 'í', "oacute" => 'ó', "uacute" => 'ú',
                _ => {
                    let d = n.strip_prefix('#')?;
                    char::from_u32(match d.strip_prefix(['x', 'X']) { Some(h) => u32::from_str_radix(h, 16).ok()?, None => d.parse().ok()? })?
                }
            })
        });
        match (c, e) {
            (Some(c), Some(e)) => {
                if !c.is_control() || c == '\n' { o.push(c) }
                r = &r[e + 1..]
            }
            _ => {
                o.push('&');
                r = &r[1..]
            }
        }
    }
    o.push_str(r);
    o
}
/// Only the words: no markup, one space between them.
fn words(s: &str, most: usize) -> String {
    let s = s.replace("<![CDATA[", "").replace("]]>", "");
    let s = if s.contains("&lt;") { plain(&s) } else { s };
    let mut o = String::new();
    let mut inside = false;
    for c in s.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => {
                inside = false;
                o.push(' ')
            }
            c if !inside => o.push(c),
            _ => {}
        }
    }
    let o = plain(&o);
    let o = o.split_whitespace().collect::<Vec<_>>().join(" ");
    if o.chars().count() > most {
        let c: String = o.chars().take(most).collect();
        return format!("{}…", c.rsplit_once(' ').map_or(c.as_str(), |x| x.0));
    }
    o
}
/// What stands in the first `<name …>…</name>`, whatever comes before its colon.
fn tag<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let mut at = 0;
    while let Some(i) = s[at..].find(&format!("<{name}")) {
        let a = at + i;
        let rest = &s[a + 1 + name.len()..];
        let ok = rest.starts_with(['>', ' ', '\n', '\t', '\r', '/']);
        let e = rest.find('>')?;
        at = a + 1 + name.len();
        if !ok {
            continue;
        }
        if rest[..e].ends_with('/') {
            continue;
        }
        let from = at + e + 1;
        return s[from..].find(&format!("</{name}")).map(|z| &s[from..from + z]);
    }
    None
}
/// An attribute of the first `<name …>` that has it.
fn attr(s: &str, name: &str, key: &str, want: impl Fn(&str) -> bool) -> Option<String> {
    let mut r = s;
    while let Some(i) = r.find(&format!("<{name}")) {
        r = &r[i + 1 + name.len()..];
        let e = r.find('>')?;
        let t = &r[..e];
        for q in ['"', '\''] {
            if let Some(v) = t.split(&format!("{key}={q}")).nth(1).and_then(|v| v.split(q).next()) {
                if want(t) {
                    return Some(plain(v));
                }
            }
        }
        r = &r[e..]
    }
    None
}
fn when(s: &str) -> i64 {
    let s = s.trim();
    let s = s.replace("GMT", "+0000").replace("UTC", "+0000").replace(" Z", " +0000").replace("EST", "-0500").replace("EDT", "-0400");
    chrono::DateTime::parse_from_rfc2822(&s).or_else(|_| chrono::DateTime::parse_from_rfc3339(&s)).map(|d| d.timestamp()).unwrap_or(0)
}
/// Only addresses of the web, so nothing in a feed can open a file or a program.
fn web(s: &str) -> Option<String> {
    let s = plain(s.replace("<![CDATA[", "").replace("]]>", "").trim());
    let ok = (s.starts_with("https://") || s.starts_with("http://")) && s.len() < 2000 && !s.contains(['"', '<', '>', ' ', '\n', '\\', '\'']);
    ok.then_some(s)
}
/// The stories in a feed: RSS, RDF or Atom.
pub fn read(s: &str, from: &str) -> Vec<Story> {
    let kind = if s.contains("<item") { "item" } else { "entry" };
    let mut out = vec![];
    let mut r = s;
    while let Some(i) = r.find(&format!("<{kind}")) {
        r = &r[i..];
        let Some(e) = r.find(&format!("</{kind}>")) else { break };
        let (one, rest) = r.split_at(e);
        r = &rest[kind.len() + 3..];
        // <items> in RDF isn't a story
        if !one[1 + kind.len()..].starts_with(['>', ' ', '\n', '\t', '\r']) {
            continue;
        }
        let title = words(tag(one, "title").unwrap_or(""), 180);
        let link = tag(one, "link").and_then(web).or_else(|| attr(one, "link", "href", |t| !t.contains("rel=") || t.contains("alternate")).and_then(|l| web(&l))).or_else(|| tag(one, "guid").and_then(web));
        let (Some(link), false) = (link, title.is_empty()) else { continue };
        let long = tag(one, "description").or(tag(one, "summary")).or(tag(one, "content:encoded")).or(tag(one, "content")).unwrap_or("");
        let pic = attr(one, "media:content", "url", |t| !t.contains("video") && !t.contains("audio"))
            .or_else(|| attr(one, "media:thumbnail", "url", |_| true))
            .or_else(|| attr(one, "enclosure", "url", |t| t.contains("image") || t.contains(".jpg") || t.contains(".png") || t.contains(".webp")))
            .or_else(|| attr(&plain(&long.replace("<![CDATA[", "")), "img", "src", |_| true))
            .or_else(|| tag(one, "content:encoded").and_then(|c| attr(&plain(&c.replace("<![CDATA[", "")), "img", "src", |_| true)))
            .and_then(|p| web(&p)).unwrap_or_default();
        let at = ["pubDate", "dc:date", "published", "updated"].iter().filter_map(|t| tag(one, t)).map(when).find(|t| *t > 0).unwrap_or(0);
        out.push(Story { title, about: words(long, 260), link, pic, from: from.into(), at });
        if out.len() >= 40 {
            break;
        }
    }
    out
}
/// All feeds together, the newest first, and never three of one source in a row when others have something too.
pub fn mix(mut all: Vec<Story>, now: i64) -> Vec<Story> {
    let mut seen = std::collections::HashSet::new();
    all.retain(|s| seen.insert(s.link.clone()) && s.at < now + 3600 && (s.at == 0 || s.at > now - 4 * 86_400));
    // one without a time counts as a few hours old
    all.sort_by_key(|s| std::cmp::Reverse(if s.at == 0 { now - 4 * 3600 } else { s.at }));
    let mut out: Vec<Story> = vec![];
    while !all.is_empty() {
        let n = out.len();
        let stuck = n >= 2 && out[n - 1].from == out[n - 2].from;
        let i = if stuck { all.iter().take(24).position(|s| s.from != out[n - 1].from).unwrap_or(0) } else { 0 };
        out.push(all.remove(i));
        if out.len() >= 160 {
            break;
        }
    }
    out
}
pub fn ago(at: i64, now: i64) -> String {
    let d = (now - at).max(0);
    match d {
        _ if at == 0 => String::new(),
        0..=89 => "Just now".into(),
        90..=3599 => format!("{} min ago", d / 60),
        3600..=7199 => "1 hour ago".into(),
        7200..=86_399 => format!("{} hours ago", d / 3600),
        86_400..=172_799 => "Yesterday".into(),
        _ => format!("{} days ago", d / 86_400),
    }
}

// ---------------------------------------------------------------- fetching

#[derive(Default)]
pub struct Desk {
    pub all: Vec<Story>,
    /// Which sources didn't answer
    pub quiet: Vec<String>,
    pub open: usize,
    pub turn: u64,
}
/// Asks every source at the same time. What arrives shows up at once.
pub fn gather(desk: &Arc<Mutex<Desk>>, from: Vec<(String, String)>, wake: impl Fn() + Clone + Send + 'static) {
    let turn = {
        let mut d = desk.lock().unwrap();
        d.turn += 1;
        d.open = from.len();
        d.quiet.clear();
        d.turn
    };
    for (name, url) in from {
        let (desk, wake) = (desk.clone(), wake.clone());
        std::thread::spawn(move || {
            let l = web(&url).and_then(|u| crate::plat::ask(&u, 4 << 20)).map(|b| read(&String::from_utf8_lossy(&b), &name)).unwrap_or_default();
            let mut d = desk.lock().unwrap();
            if d.turn != turn {
                return;
            }
            d.open -= 1;
            if l.is_empty() {
                d.quiet.push(name)
            } else {
                d.all.retain(|s| s.from != name);
                let all = std::mem::take(&mut d.all).into_iter().chain(l).collect();
                d.all = mix(all, chrono::Utc::now().timestamp())
            }
            drop(d);
            wake()
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_feeds() {
        let rss = r#"<?xml version="1.0"?><rss><channel><title>Paper</title><item><title><![CDATA[Rain &amp; wind]]></title><link>https://a.example/1?x=1&amp;y=2</link><description>&lt;p&gt;Much &lt;b&gt;rain&lt;/b&gt; today&lt;/p&gt;</description><pubDate>Tue, 29 Dec 2026 18:00:00 GMT</pubDate><media:content url="https://a.example/p.jpg" medium="image"/></item>
<item><title>Bad</title><link>file:///c:/windows/system32/calc.exe</link></item><item><title>Two</title><link>https://a.example/2</link></item></channel></rss>"#;
        let l = read(rss, "Paper");
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].title.as_str(), l[0].link.as_str(), l[0].about.as_str(), l[0].pic.as_str()), ("Rain & wind", "https://a.example/1?x=1&y=2", "Much rain today", "https://a.example/p.jpg"));
        assert_eq!(l[0].at, 1_798_567_200);
        let atom = r#"<feed><entry><title type="html">Hi</title><link rel="self" href="https://b.example/self"/><link rel="alternate" href="https://b.example/3"/><updated>2026-12-29T10:00:00+01:00</updated><summary>Short</summary></entry></feed>"#;
        let l = read(atom, "B");
        assert_eq!((l.len(), l[0].link.as_str(), l[0].at > 0), (1, "https://b.example/3", true));
        assert!(read("<html>no feed", "x").is_empty() && read("<item><title>x", "x").is_empty());
    }
    #[test]
    fn mixes_fairly() {
        let s = |f: &str, n: i64| Story { title: format!("{f}{n}"), link: format!("https://{f}/{n}"), from: f.into(), at: 1_000_000 - n, ..Default::default() };
        let v = mix((0..6).map(|n| s("a", n)).chain((10..13).map(|n| s("b", n))).chain([s("a", 0)]).collect(), 1_000_100);
        assert_eq!(v.len(), 9);
        assert!(v[..6].windows(3).all(|w| !(w[0].from == w[1].from && w[1].from == w[2].from)));
    }
    #[test]
    fn every_country_has_sources() {
        for (l, v) in LANDS {
            assert!(v.len() >= 2, "{l}");
            assert!(v.iter().all(|s| web(s.1).is_some()), "{l}")
        }
        assert_eq!(LANDS.len(), 40)
    }
}
