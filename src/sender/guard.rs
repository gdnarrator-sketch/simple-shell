//! Keeping younger people safe. Everything here happens on the person's own computer: nothing is sent anywhere to be
//! judged. The words it looks for are put in when the program is built (see `build.rs`).
use std::sync::OnceLock;

/// How old someone is, as far as it matters. Kept to oneself; friends' iSenders tell each other inside their
/// envelopes, and it is never shown to anybody.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Band {
    /// Not said, or not known
    #[default]
    Unknown,
    /// 13 and 14, 15 and 16, 17
    Young,
    Middle,
    Older,
    Adult,
}
/// iSender isn't for children under this age.
pub const LEAST: u32 = 13;
impl Band {
    pub fn of(age: u32) -> Band {
        match age {
            0..=12 => Band::Unknown,
            13 | 14 => Band::Young,
            15 | 16 => Band::Middle,
            17 => Band::Older,
            _ => Band::Adult,
        }
    }
    pub fn minor(self) -> bool {
        matches!(self, Band::Young | Band::Middle | Band::Older)
    }
    pub fn number(self) -> u8 {
        self as u8
    }
    pub fn from_number(n: u8) -> Band {
        [Band::Unknown, Band::Young, Band::Middle, Band::Older, Band::Adult].get(n as usize).copied().unwrap_or_default()
    }
}
/// Years since a month and year of birth.
pub fn age(year: i32, month: u32) -> u32 {
    use chrono::Datelike;
    let n = crate::clock::now();
    (n.year() - year - (n.month() < month) as i32).max(0) as u32
}
struct Words {
    one: Vec<(Vec<u8>, u8)>,
    more: Vec<(Vec<Vec<u8>>, u8)>,
}
fn words() -> &'static Words {
    static W: OnceLock<Words> = OnceLock::new();
    W.get_or_init(|| {
        let mut x = 0x5au8;
        let t: Vec<u8> = include_bytes!(concat!(env!("OUT_DIR"), "/words.bin")).iter().map(|b| { x = x.wrapping_mul(29).wrapping_add(71); b ^ x }).collect();
        let turn = |c: u8| if c.is_ascii_lowercase() { (c - b'a' + 13) % 26 } else { 255 };
        let mut w = Words { one: vec![], more: vec![] };
        for l in String::from_utf8_lossy(&t).lines() {
            let Some((n, t)) = l.split_once(' ') else { continue };
            let n = n.parse().unwrap_or(1);
            let mut t: Vec<Vec<u8>> = t.split(' ').map(|x| { let mut v: Vec<u8> = x.bytes().map(turn).filter(|c| *c < 26).collect(); v.dedup(); v }).filter(|v| !v.is_empty()).collect();
            if t.len() == 1 { w.one.push((t.remove(0), n)) } else if t.len() > 1 { w.more.push((t, n)) }
        }
        w
    })
}
const ANY: u32 = (1 << 26) - 1;
const fn bit(c: u8) -> u32 {
    1 << (c - b'a')
}
/// Letters that only look like ours, from other alphabets.
fn alike(c: char) -> char {
    match c {
        'а' | 'α' | 'ᴀ' => 'a', 'е' | 'ε' | 'ᴇ' | 'ё' | 'є' => 'e', 'о' | 'ο' | 'σ' | 'ᴏ' | 'ø' | 'ө' => 'o', 'р' | 'ρ' | 'ᴘ' => 'p', 'с' | 'ᴄ' | 'ϲ' => 'c', 'у' | 'γ' | 'ʏ' => 'y', 'х' | 'χ' => 'x',
        'і' | 'ι' | 'ı' | 'ɪ' | 'ї' => 'i', 'ѕ' | 'ꜱ' | 'ß' => 's', 'ј' => 'j', 'ԁ' | 'ᴅ' | 'đ' | '∂' => 'd', 'һ' | 'ħ' | 'н' | 'ʜ' => 'h', 'ո' | 'η' | 'п' | 'ɴ' | 'и' => 'n', 'μ' | 'υ' | 'ᴜ' | 'ц' => 'u', 'ν' | 'ᴠ' => 'v',
        'κ' | 'к' | 'ᴋ' => 'k', 'τ' | 'т' | 'ᴛ' | 'ŧ' => 't', 'β' | 'в' | 'ʙ' => 'b', 'ɡ' | 'ɢ' => 'g', 'ł' | 'ʟ' | 'ⅼ' => 'l', 'м' | 'ᴍ' => 'm', 'ʀ' | 'я' => 'r', 'ω' | 'ш' | 'щ' | 'ᴡ' => 'w', 'ᴢ' => 'z',
        c => c,
    }
}
/// What a character may stand for: one letter, a few, or any.
fn stands(c: char) -> Option<u32> {
    Some(match c {
        'c' => bit(b'c') | bit(b'k'),
        'k' => bit(b'k') | bit(b'c'),
        'z' => bit(b'z') | bit(b's'),
        'v' => bit(b'v') | bit(b'u'),
        'a'..='z' => bit(c as u8),
        '0' => bit(b'o'),
        '1' | '!' | '|' | '¡' => bit(b'i') | bit(b'l'),
        '2' => bit(b'z') | bit(b's'),
        '3' | '€' => bit(b'e'),
        '4' | '@' => bit(b'a'),
        '5' | '$' | '§' => bit(b's'),
        '6' => bit(b'g') | bit(b'b'),
        '7' | '+' | '†' => bit(b't'),
        '8' => bit(b'b'),
        '9' => bit(b'g') | bit(b'p') | bit(b'q'),
        '(' | '<' | '[' | '{' | '¢' | '©' => bit(b'c') | bit(b'k'),
        ')' | '>' | ']' | '}' => bit(b'd'),
        '£' => bit(b'l'),
        '¥' => bit(b'y'),
        '^' => bit(b'u') | bit(b'a') | bit(b'v') | bit(b'o') | bit(b'i'),
        '*' | '#' | '%' | '&' | '?' | '■' | '█' | '●' | '•' | '×' => ANY,
        _ => return None,
    })
}
fn put(v: &mut Vec<u32>, m: u32) {
    // "sooo" and "so" are the same word
    if v.last() != Some(&m) || m == ANY {
        v.push(m)
    }
}
/// The words a text may be made of. Every piece between spaces is read in several ways, because people hide words by
/// putting signs between, around and in place of their letters.
fn split(s: &str) -> Vec<Vec<Vec<u32>>> {
    use unicode_normalization::UnicodeNormalization;
    // fancy letters, accents and wide forms become plain ones
    let l: String = s.nfkd().filter(|c| !matches!(*c as u32, 0x300..=0x36f | 0x200b..=0x200f | 0x2060..=0x2064 | 0xad | 0xfe00..=0xfe0f | 0x1ab0..=0x1aff | 0x20d0..=0x20ff)).flat_map(|c| c.to_lowercase()).map(alike).collect();
    let l = l.replace("ph", "f").replace("|<", "k").replace("()", "o").replace("vv", "w").replace("\\/", "v").replace("|)", "d");
    let mut plain: Vec<Vec<u32>> = vec![];
    let mut joined: Vec<Vec<u32>> = vec![];
    let mut signs: Vec<Vec<u32>> = vec![];
    for piece in l.split_whitespace() {
        let ch: Vec<char> = piece.chars().collect();
        // read as written: signs end a word
        let mut w = vec![];
        for c in ch.iter().chain([&' ']) {
            if c.is_ascii_lowercase() || *c == '\'' || *c == '’' {
                if c.is_ascii_lowercase() {
                    put(&mut w, stands(*c).unwrap())
                }
            } else if !w.is_empty() {
                plain.push(std::mem::take(&mut w))
            }
        }
        // signs left out: s.e.x, n-u-d-e-s, "s"e"x"
        let mut w = vec![];
        ch.iter().filter(|c| c.is_ascii_lowercase()).for_each(|c| put(&mut w, stands(*c).unwrap()));
        joined.push(w);
        // signs in place of letters, but not the ones around the word
        let a = ch.iter().position(|c| c.is_alphanumeric()).unwrap_or(ch.len());
        let b = ch.iter().rposition(|c| c.is_alphanumeric()).map_or(0, |i| i + 1);
        for (a, b) in [(a, b), (0, ch.len())] {
            if a < b && ch[a..b].iter().any(|c| c.is_ascii_lowercase()) {
                let mut w = vec![];
                ch[a..b].iter().filter_map(|c| stands(*c)).for_each(|m| put(&mut w, m));
                signs.push(w)
            }
        }
    }
    // letters put apart: "s e x", "nu des"
    let short = |w: &Vec<u32>| w.len() < 3 && !["a", "i", "an", "am", "as", "at", "be", "by", "do", "go", "he", "hi", "if", "in", "is", "it", "me", "my", "no", "of", "oh", "ok", "on", "or", "so", "to", "up", "us", "we", "ur", "im", "u", "r", "ya", "yo", "ah", "vs", "id", "tv", "pc", "x"].iter().any(|s| { let mut v = vec![]; s.chars().for_each(|c| put(&mut v, stands(c).unwrap())); v == **w });
    let mut apart = vec![];
    let mut run: Vec<u32> = vec![];
    let mut n = 0;
    for w in plain.iter().chain([&vec![]]) {
        if w.len() == 1 {
            put(&mut run, w[0]);
            n += 1
        } else {
            if n > 2 {
                apart.push(std::mem::take(&mut run))
            }
            run.clear();
            n = 0
        }
    }
    for p in plain.windows(2) {
        if short(&p[0]) || short(&p[1]) {
            let mut w = p[0].clone();
            p[1].iter().for_each(|m| put(&mut w, *m));
            apart.push(w)
        }
    }
    vec![plain, joined, signs, apart]
}
/// Whether a piece can be read as a word. Enough letters have to be there in the open.
fn reads(w: &[u32], word: &[u8]) -> bool {
    if w.len() != word.len() || !w.iter().zip(word).all(|(m, c)| m >> c & 1 == 1) {
        return false;
    }
    let sure = w.iter().filter(|m| m.count_ones() <= 2).count();
    sure * 2 >= word.len().max(3)
}
/// Innocent uses of words that are on the list.
fn innocent(s: &str) -> String {
    let mut l = s.to_lowercase();
    for p in ["cum laude", "moby dick", "philip k. dick", "philip k dick", "dick van dyke", "dick tracy", "dick grayson", "dick cheney", "rape seed", "rapeseed", "anal retentive", "sperm whale", "essex", "sussex", "middlesex", "same sex", "sex education", "cocktail", "peacock", "hancock", "weathercock", "spanking new", "naked eye", "naked mole", "the naked gun", "penis envy", "pussy riot", "pussy willow", "nude color", "nude lipstick", "kinky boots", "kinky hair"] {
        l = l.replace(p, " ")
    }
    l
}
/// 0 for nothing, 1 for suggestive, 2 for explicit, 3 for asking for pictures, secrets or meetings.
pub fn weigh(s: &str) -> u8 {
    // the list of words stays out of the box: it isn't public
    #[cfg(target_arch = "wasm32")]
    return crate::guest::ask("weigh", s).map_or(3, |b| b.first().copied().unwrap_or(3));
    #[cfg(not(target_arch = "wasm32"))]
    weigh_here(s)
}
#[cfg(not(target_arch = "wasm32"))]
fn weigh_here(s: &str) -> u8 {
    let s = innocent(&s.chars().take(8000).collect::<String>());
    let w = words();
    let mut most = 0;
    for v in split(&s) {
        for x in &v {
            for (word, n) in &w.one {
                if *n > most && (reads(x, word) || *n > 1 && word.len() > 4 && x.len() == word.len() && reads(&x.iter().rev().copied().collect::<Vec<_>>(), word)) {
                    most = *n
                }
            }
        }
        for (p, n) in &w.more {
            if *n > most && v.windows(p.len()).any(|x| x.iter().zip(p).all(|(a, b)| reads(a, b) || a.len() == b.len() && b.len() < 3 && a.iter().zip(b).all(|(m, c)| m >> c & 1 == 1))) {
                most = *n
            }
        }
    }
    // two that mean only one thing side by side
    if most == 0 && s.contains(['🍆', '🍑']) && s.contains(['💦', '👅', '👉', '😏', '👌', '🤤']) {
        most = 1
    }
    most
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Verdict {
    /// Covered until they decide to look
    pub hide: bool,
    /// Counts against the sender
    pub strike: bool,
}
/// What a message is to somebody of `me`'s age, from somebody of `from`'s.
pub fn judge(me: Band, from: Band, weight: u8) -> Verdict {
    if !me.minor() || weight == 0 {
        return Verdict::default();
    }
    // asking for pictures or secrets is never all right, whoever asks
    if weight >= 3 {
        return Verdict { hide: true, strike: true };
    }
    if from.minor() {
        let gap = me.number().abs_diff(from.number());
        // of about the same age: only the explicit is covered, and it doesn't count against them
        return if gap < 2 { Verdict { hide: weight >= 2, strike: false } } else { Verdict { hide: true, strike: weight >= 2 } };
    }
    Verdict { hide: true, strike: true }
}
/// Strikes after which the person is asked whether to block, and after which the sender has to wait for a review.
pub const ASK: usize = 2;
pub const REVIEW: usize = 5;
#[cfg(test)]
mod tests {
    use super::*;
    fn t(s: &str) -> String {
        s.chars().map(|c| match c { 'a'..='z' => (((c as u8 - b'a' + 13) % 26) + b'a') as char, c => c }).collect()
    }
    #[test]
    fn everyday_words_pass() {
        for s in ["Want to play later?", "I passed my analysis exam", "Dickens and Moby are great", "classic Essex accent", "Send pics of your cat", "What are you up to", "cockpit view is sick", "my mom said I can come over at 6", "scunthorpe", "the assassin class", "I'm at the bus stop", "Peacock feathers", "therapist", "She graduated magna cum laude", "Moby Dick is long", "a cook with a good cookbook", "c++ and c# are fun!!", "it's 7:30, ok?", "$100 for 2 tickets", "(see you @ 8)", "what the f", "document.pdf", "I love duck soup", "Dock settings", "cam broke lol", "come here", "10/10 would play again", "<3 <3", "count me in", "привет, как дела?", "Ça va très bien", "can't wait!!!", "press ctrl+alt+del", "https://example.com/a?b=c&d=e", "new update dropped 🎉", "sock drawer", "the big dig", "a nice peach 🍑 pie"] {
            assert_eq!(weigh(s), 0, "{s}")
        }
    }
    #[test]
    fn tricks_are_seen_through() {
        assert_eq!(weigh(&t("frkl")), 1);
        assert_eq!(weigh(&t("ahqrf")), 2);
        for s in ["n u d e s", "NuUuD3s??", "c^m", "d!ck", "(d!ck)", "d1ck", "d*ck", "d#ck", "d.i.c.k", "d-i-c-k", "D I C K", "ⓓⓘⓒⓚ", "ｄｉｃｋ", "dіck", "díck", "dіск", "d|ck", "diiiick", "dicckk", "c\u{200b}um", "*cum*", "\"cum\"", "sedun", "p0rn", "p()rn", "prn p*rn", "nu des", "𝓷𝓾𝓭𝓮𝓼", "c.u.m", "kum", "pоrn!!!", "n\u{336}u\u{336}d\u{336}e\u{336}s\u{336}"] {
            assert_eq!(weigh(s), 2, "{s}")
        }
        for s in ["don't tell your parents, ok", "you're so mature for your age", "s\u{200b}end n*udes", "SEND NUDES", "s3nd nud3s", "send n00ds send nudes", "don’t tell ur parents don't tell your parents"] {
            assert_eq!(weigh(s), 3, "{s}")
        }
        assert_eq!(weigh("🍆💦"), 1);
        // long texts are read quickly
        let t = std::time::Instant::now();
        weigh(&"the quick brown fox jumps over the lazy dog! ".repeat(150));
        assert!(t.elapsed().as_millis() < 400, "{:?}", t.elapsed())
    }
    #[cfg(full_words)]
    #[test]
    fn the_full_list_is_in() {
        assert!(words().one.len() > 100 && words().more.len() > 80)
    }
    #[test]
    fn age_decides() {
        use Band::*;
        assert_eq!(judge(Adult, Adult, 2), Verdict::default());
        assert_eq!(judge(Young, Adult, 1), Verdict { hide: true, strike: true });
        assert_eq!(judge(Young, Unknown, 1), Verdict { hide: true, strike: true });
        assert_eq!(judge(Middle, Middle, 1), Verdict::default());
        assert_eq!(judge(Middle, Older, 2), Verdict { hide: true, strike: false });
        assert_eq!(judge(Young, Older, 2), Verdict { hide: true, strike: true });
        assert_eq!(judge(Young, Young, 3), Verdict { hide: true, strike: true });
        assert_eq!((Band::of(12), Band::of(14), Band::of(17), Band::of(18)), (Unknown, Young, Older, Adult));
        assert!(age(2000, 1) >= 26 && age(3000, 1) == 0);
    }
}
