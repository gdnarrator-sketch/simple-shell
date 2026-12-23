//! The locks: keys, signatures and encryption as Nostr defines them (BIP-340 and NIP-44 version 2), checked against
//! the official test values. Nothing here is made up by us except how a password or a backup code opens an account.
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use chacha20::cipher::{KeyIvInit, StreamCipher};
use hmac::{Hmac, Mac};
use k256::schnorr::{signature::hazmat::PrehashSigner, signature::hazmat::PrehashVerifier, Signature, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

type HmacSha = Hmac<Sha256>;
pub type Key = [u8; 32];

pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b).expect("the system has no randomness to give");
    b
}
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
pub fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 || !s.is_ascii() {
        return None;
    }
    let mut o = [0u8; N];
    for (i, b) in o.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?
    }
    Some(o)
}
pub fn sha(d: &[u8]) -> Key {
    Sha256::digest(d).into()
}
fn mac(key: &[u8], parts: &[&[u8]]) -> Key {
    let mut m = <HmacSha as Mac>::new_from_slice(key).unwrap();
    parts.iter().for_each(|p| m.update(p));
    m.finalize().into_bytes().into()
}
/// Compares without giving away how far it got.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |x, (a, b)| x | (a ^ b)) == 0
}

// ------------------------------------------------------------------ keys

/// A secret key that can sign. A random one is as good as always valid; the loop is for the rest.
pub fn new_key() -> Key {
    loop {
        let k = random::<32>();
        if SigningKey::from_bytes(&k).is_ok() {
            return k;
        }
    }
}
pub fn public(sec: &Key) -> Option<Key> {
    Some(SigningKey::from_bytes(sec).ok()?.verifying_key().to_bytes().into())
}
pub fn sign(sec: &Key, hash: &Key) -> Option<[u8; 64]> {
    let k = SigningKey::from_bytes(sec).ok()?;
    let s: Signature = k.sign_prehash_with_aux_rand(hash, &random::<32>()).ok().or_else(|| k.sign_prehash(hash).ok())?;
    Some(s.to_bytes())
}
pub fn verify(public: &Key, hash: &Key, sig: &[u8; 64]) -> bool {
    let (Ok(k), Ok(s)) = (VerifyingKey::from_bytes(public), Signature::try_from(&sig[..])) else { return false };
    k.verify_prehash(hash, &s).is_ok()
}
/// The secret two people share without ever having sent it.
pub fn shared(sec: &Key, public: &Key) -> Option<Key> {
    let s = k256::SecretKey::from_slice(sec).ok()?;
    let p = k256::PublicKey::from(VerifyingKey::from_bytes(public).ok()?);
    let x = k256::ecdh::diffie_hellman(s.to_nonzero_scalar(), p.as_affine());
    Some(mac(b"nip44-v2", &[x.raw_secret_bytes()]))
}

// ------------------------------------------------------------------ NIP-44, version 2

struct Once {
    chacha: Key,
    nonce: [u8; 12],
    mac: Key,
}
fn once(conv: &Key, nonce: &Key) -> Once {
    // HKDF-expand to 76 bytes
    let a = mac(conv, &[nonce, &[1]]);
    let b = mac(conv, &[&a, nonce, &[2]]);
    let c = mac(conv, &[&b, nonce, &[3]]);
    Once { chacha: a, nonce: b[..12].try_into().unwrap(), mac: [&b[12..], &c[..12]].concat().try_into().unwrap() }
}
/// Hides the exact length of short messages.
pub fn padded(n: usize) -> usize {
    if n <= 32 {
        return 32;
    }
    let next = 1usize << (usize::BITS - (n - 1).leading_zeros());
    let chunk = if next <= 256 { 32 } else { next / 8 };
    chunk * ((n - 1) / chunk + 1)
}
pub fn lock_with(conv: &Key, nonce: &Key, text: &str) -> Option<String> {
    let n = text.len();
    if n < 1 || n > 65535 {
        return None;
    }
    let k = once(conv, nonce);
    let mut b = Vec::with_capacity(2 + padded(n));
    b.extend((n as u16).to_be_bytes());
    b.extend(text.as_bytes());
    b.resize(2 + padded(n), 0);
    chacha20::ChaCha20::new(&k.chacha.into(), &k.nonce.into()).apply_keystream(&mut b);
    let m = mac(&k.mac, &[nonce, &b]);
    Some(B64.encode([&[2u8][..], nonce, &b, &m].concat()))
}
pub fn lock(conv: &Key, text: &str) -> Option<String> {
    lock_with(conv, &random(), text)
}
pub fn unlock(conv: &Key, s: &str) -> Option<String> {
    if s.len() < 132 || s.len() > 87472 || s.starts_with('#') {
        return None;
    }
    let d = B64.decode(s).ok()?;
    if d.len() < 99 || d.len() > 65603 || d[0] != 2 {
        return None;
    }
    let (nonce, body, m): (Key, _, _) = (d[1..33].try_into().unwrap(), &d[33..d.len() - 32], &d[d.len() - 32..]);
    let k = once(conv, &nonce);
    if !same(&mac(&k.mac, &[&nonce, body]), m) {
        return None;
    }
    let mut b = body.to_vec();
    chacha20::ChaCha20::new(&k.chacha.into(), &k.nonce.into()).apply_keystream(&mut b);
    let n = u16::from_be_bytes([b[0], b[1]]) as usize;
    if n == 0 || b.len() != 2 + padded(n) || b[2 + n..].iter().any(|x| *x != 0) {
        return None;
    }
    String::from_utf8(b[2..2 + n].to_vec()).ok()
}

// ------------------------------------------------------------------ for what stays on this computer, any length

pub fn seal(key: &Key, d: &[u8]) -> Vec<u8> {
    let nonce = random::<32>();
    let k = once(key, &nonce);
    let mut b = d.to_vec();
    chacha20::ChaCha20::new(&k.chacha.into(), &k.nonce.into()).apply_keystream(&mut b);
    let m = mac(&k.mac, &[b"file", &nonce, &b]);
    [&nonce[..], &b, &m].concat()
}
pub fn unseal(key: &Key, d: &[u8]) -> Option<Vec<u8>> {
    if d.len() < 64 {
        return None;
    }
    let (nonce, body, m): (Key, _, _) = (d[..32].try_into().unwrap(), &d[32..d.len() - 32], &d[d.len() - 32..]);
    let k = once(key, &nonce);
    if !same(&mac(&k.mac, &[b"file", &nonce, body]), m) {
        return None;
    }
    let mut b = body.to_vec();
    chacha20::ChaCha20::new(&k.chacha.into(), &k.nonce.into()).apply_keystream(&mut b);
    Some(b)
}

// ------------------------------------------------------------------ events

/// Everything on Nostr is one of these.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub id: String,
    pub pubkey: String,
    pub created_at: i64,
    pub kind: u32,
    pub tags: Vec<Vec<String>>,
    pub content: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sig: String,
}
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
impl Event {
    fn hash(&self) -> Key {
        sha(serde_json::to_string(&(0, &self.pubkey, self.created_at, self.kind, &self.tags, &self.content)).unwrap().as_bytes())
    }
    /// Without a signature, as messages inside their envelopes are.
    pub fn bare(from: &Key, kind: u32, at: i64, tags: Vec<Vec<String>>, content: String) -> Event {
        let mut e = Event { pubkey: hex(from), created_at: at, kind, tags, content, ..Default::default() };
        e.id = hex(&e.hash());
        e
    }
    pub fn signed(sec: &Key, kind: u32, at: i64, tags: Vec<Vec<String>>, content: String) -> Option<Event> {
        let mut e = Event::bare(&public(sec)?, kind, at, tags, content);
        e.sig = hex(&sign(sec, &e.hash())?);
        Some(e)
    }
    /// The number is right.
    pub fn whole(&self) -> bool {
        self.id == hex(&self.hash())
    }
    /// The number and the signature are right.
    pub fn true_(&self) -> bool {
        let h = self.hash();
        let (Some(p), Some(s)) = (unhex::<32>(&self.pubkey), unhex::<64>(&self.sig)) else { return false };
        self.id == hex(&h) && verify(&p, &h, &s)
    }
    pub fn tag(&self, k: &str) -> Option<&str> {
        self.tags.iter().find(|t| t.first().is_some_and(|x| x == k)).and_then(|t| t.get(1)).map(|s| s.as_str())
    }
}
/// Some moment of the last two days, so that the outside of an envelope doesn't say when it was sent.
fn blurred() -> i64 {
    now() - (u32::from_le_bytes(random::<4>()) % 172_800) as i64
}
/// Puts a message into two envelopes for one reader: the inner says who it is from, the outer only who it is for.
pub fn wrap(sec: &Key, to: &Key, rumor: &Event, until: Option<i64>) -> Option<Event> {
    let ex = || until.map(|t| vec!["expiration".to_string(), t.to_string()]);
    let seal = Event::signed(sec, 13, blurred(), ex().into_iter().collect(), lock(&shared(sec, to)?, &serde_json::to_string(rumor).ok()?)?)?;
    let one = new_key();
    let mut tags = vec![vec!["p".to_string(), hex(to)]];
    tags.extend(ex());
    Event::signed(&one, 1059, blurred(), tags, lock(&shared(&one, to)?, &serde_json::to_string(&seal).ok()?)?)
}
/// Opens both envelopes and checks that nobody pretends to be somebody else.
pub fn unwrap(sec: &Key, e: &Event) -> Option<Event> {
    if e.kind != 1059 || !e.true_() {
        return None;
    }
    let seal: Event = serde_json::from_str(&unlock(&shared(sec, &unhex(&e.pubkey)?)?, &e.content)?).ok()?;
    if seal.kind != 13 || !seal.true_() {
        return None;
    }
    let mut r: Event = serde_json::from_str(&unlock(&shared(sec, &unhex(&seal.pubkey)?)?, &seal.content)?).ok()?;
    if r.pubkey != seal.pubkey {
        return None;
    }
    if r.id.is_empty() {
        r.id = hex(&r.hash())
    }
    r.whole().then_some(r)
}

// ------------------------------------------------------------------ getting back in

/// What a password or a backup code opens: a key pair nobody else can connect to the account, under which the locked
/// account key lies on the relays, and the key to that lock.
pub struct Door {
    pub sec: Key,
    pub key: Key,
}
/// Slow on purpose: 128 MB and about half a second for every guess.
pub fn door(secret: &str, who: &str, quick: bool) -> Option<Door> {
    let p = scrypt::Params::new(if quick { 4 } else { 17 }, 8, 1, 64).ok()?;
    let salt = sha(format!("isender door 1 {}", who.trim().to_lowercase()).as_bytes());
    for n in 0..4u8 {
        let mut o = [0u8; 64];
        scrypt::scrypt(secret.trim().as_bytes(), &[&salt[..], &[n]].concat(), &p, &mut o).ok()?;
        let d = Door { sec: o[..32].try_into().unwrap(), key: o[32..].try_into().unwrap() };
        if public(&d.sec).is_some() {
            return Some(d);
        }
    }
    None
}
const LETTERS: &[u8] = b"ABCDEFGHJKMNPQRSTVWXYZ23456789";
/// Twenty letters that can't be mistaken for each other: 98 bits, more than anyone can guess.
pub fn code() -> String {
    let mut s = String::new();
    while s.len() < 23 {
        if s.len() % 6 == 5 {
            s.push('-');
            continue;
        }
        let b = random::<1>()[0] as usize;
        // no letter comes more often than another
        if b < LETTERS.len() * (256 / LETTERS.len()) {
            s.push(LETTERS[b % LETTERS.len()] as char)
        }
    }
    s
}
/// As it was meant, however it was typed.
pub fn tidy_code(s: &str) -> Option<String> {
    let c: String = s.to_uppercase().chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| match c { 'O' | '0' => 'Q', 'I' | 'L' | '1' => 'J', 'U' => 'V', c => c }).collect();
    (c.len() == 20 && c.bytes().all(|b| LETTERS.contains(&b))).then(|| c.as_bytes().chunks(5).map(|c| std::str::from_utf8(c).unwrap()).collect::<Vec<_>>().join("-"))
}

// ------------------------------------------------------------------ keys as people see them (NIP-19)

const B32: &[u8] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
fn poly(v: impl Iterator<Item = u8>) -> u32 {
    let mut c = 1u32;
    for x in v {
        let b = c >> 25;
        c = (c & 0x1ff_ffff) << 5 ^ x as u32;
        for (i, g) in [0x3b6a57b2u32, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3].iter().enumerate() {
            if b >> i & 1 == 1 {
                c ^= g
            }
        }
    }
    c
}
fn spread(h: &str) -> Vec<u8> {
    h.bytes().map(|b| b >> 5).chain([0]).chain(h.bytes().map(|b| b & 31)).collect()
}
pub fn bech(h: &str, d: &Key) -> String {
    let mut v = vec![];
    let (mut a, mut n) = (0u32, 0);
    for b in d {
        a = a << 8 | *b as u32;
        n += 8;
        while n >= 5 {
            n -= 5;
            v.push((a >> n & 31) as u8)
        }
    }
    v.push((a << (5 - n) & 31) as u8);
    let p = poly(spread(h).into_iter().chain(v.iter().copied()).chain([0; 6])) ^ 1;
    v.extend((0..6).map(|i| (p >> (5 * (5 - i)) & 31) as u8));
    format!("{h}1{}", v.iter().map(|x| B32[*x as usize] as char).collect::<String>())
}
pub fn unbech(h: &str, s: &str) -> Option<Key> {
    let s = s.trim().to_lowercase();
    let v: Vec<u8> = s.strip_prefix(h)?.strip_prefix('1')?.bytes().map(|b| B32.iter().position(|x| *x == b).map(|p| p as u8)).collect::<Option<_>>()?;
    if v.len() != 58 || poly(spread(h).into_iter().chain(v.iter().copied())) != 1 {
        return None;
    }
    let (mut o, mut a, mut n) = (vec![], 0u32, 0);
    for x in &v[..52] {
        a = a << 5 | *x as u32;
        n += 5;
        if n >= 8 {
            n -= 8;
            o.push((a >> n) as u8)
        }
    }
    o.try_into().ok()
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    fn k(v: &Value) -> Key {
        unhex(v.as_str().unwrap()).unwrap()
    }
    #[test]
    fn agrees_with_the_official_nip44_values() {
        let v: Value = serde_json::from_str(include_str!("../../tests/nip44.vectors.json")).unwrap();
        let g = &v["v2"]["valid"];
        for x in g["get_conversation_key"].as_array().unwrap() {
            assert_eq!(shared(&k(&x["sec1"]), &k(&x["pub2"])), Some(k(&x["conversation_key"])))
        }
        for x in g["get_message_keys"]["keys"].as_array().unwrap() {
            let o = once(&k(&g["get_message_keys"]["conversation_key"]), &k(&x["nonce"]));
            assert_eq!((hex(&o.chacha), hex(&o.nonce), hex(&o.mac)), (x["chacha_key"].as_str().unwrap().into(), x["chacha_nonce"].as_str().unwrap().into(), x["hmac_key"].as_str().unwrap().into()))
        }
        for x in g["calc_padded_len"].as_array().unwrap() {
            assert_eq!(padded(x[0].as_u64().unwrap() as usize) as u64, x[1].as_u64().unwrap())
        }
        for x in g["encrypt_decrypt"].as_array().unwrap() {
            let c = k(&x["conversation_key"]);
            assert_eq!(shared(&k(&x["sec1"]), &public(&k(&x["sec2"])).unwrap()), Some(c));
            let p = x["payload"].as_str().unwrap();
            assert_eq!(lock_with(&c, &k(&x["nonce"]), x["plaintext"].as_str().unwrap()).as_deref(), Some(p));
            assert_eq!(unlock(&c, p).as_deref(), x["plaintext"].as_str())
        }
        for x in g["encrypt_decrypt_long_msg"].as_array().unwrap() {
            let t = x["pattern"].as_str().unwrap().repeat(x["repeat"].as_u64().unwrap() as usize);
            let p = lock_with(&k(&x["conversation_key"]), &k(&x["nonce"]), &t).unwrap();
            assert_eq!(hex(&sha(p.as_bytes())), x["payload_sha256"].as_str().unwrap());
            assert_eq!(unlock(&k(&x["conversation_key"]), &p), Some(t))
        }
        let b = &v["v2"]["invalid"];
        for x in b["get_conversation_key"].as_array().unwrap() {
            assert_eq!(shared(&k(&x["sec1"]), &k(&x["pub2"])), None, "{}", x["note"])
        }
        for x in b["decrypt"].as_array().unwrap() {
            assert_eq!(unlock(&k(&x["conversation_key"]), x["payload"].as_str().unwrap()), None, "{}", x["note"])
        }
        for x in b["encrypt_msg_lengths"].as_array().unwrap() {
            assert_eq!(lock(&[7; 32], &"a".repeat(x.as_u64().unwrap() as usize)), None)
        }
    }
    #[test]
    fn agrees_with_the_official_signature_values() {
        let mut n = 0;
        for l in include_str!("../../tests/bip340.csv").lines().skip(1) {
            let c: Vec<&str> = l.split(',').collect();
            // the later ones sign messages of other lengths, which Nostr never does
            let (Some(p), Some(m), Some(s)) = (unhex::<32>(&c[2].to_lowercase()), unhex::<32>(&c[4].to_lowercase()), unhex::<64>(&c[5].to_lowercase())) else { continue };
            n += 1;
            assert_eq!(verify(&p, &m, &s), c[6] == "TRUE", "{}", c[0]);
            if let Some(k) = unhex::<32>(&c[1].to_lowercase()) {
                assert_eq!(public(&k), Some(p));
                let a: Key = unhex(&c[3].to_lowercase()).unwrap();
                let got = SigningKey::from_bytes(&k).unwrap().sign_prehash_with_aux_rand(&m, &a).unwrap();
                assert_eq!(got.to_bytes(), s)
            }
        }
        assert!(n >= 15, "{n}")
    }
    #[test]
    fn opens_the_example_of_the_standard() {
        let me = unbech("nsec", "nsec12ywtkplvyq5t6twdqwwygavp5lm4fhuang89c943nf2z92eez43szvn4dt").unwrap();
        let from = unbech("nsec", "nsec1w8udu59ydjvedgs3yv5qccshcj8k05fh3l60k9x57asjrqdpa00qkmr89m").unwrap();
        let e: Event = serde_json::from_str(include_str!("../../tests/nip17.json")).unwrap();
        let r = unwrap(&me, &e).unwrap();
        assert_eq!((r.content.as_str(), r.kind, r.pubkey), ("Hola, que tal?", 14, hex(&public(&from).unwrap())));
        assert_eq!(bech("nsec", &me), "nsec12ywtkplvyq5t6twdqwwygavp5lm4fhuang89c943nf2z92eez43szvn4dt");
        assert!(unbech("nsec", "nsec12ywtkplvyq5t6twdqwwygavp5lm4fhuang89c943nf2z92eez43szvn4dq").is_none())
    }
    #[test]
    fn envelopes_keep_strangers_out() {
        let (a, b, c) = (new_key(), new_key(), new_key());
        let (pa, pb) = (public(&a).unwrap(), public(&b).unwrap());
        let m = Event::bare(&pa, 14, now(), vec![vec!["p".into(), hex(&pb)]], "Hello! 你好 👋".into());
        let e = wrap(&a, &pb, &m, None).unwrap();
        assert_eq!(unwrap(&b, &e), Some(m.clone()));
        assert!(unwrap(&c, &e).is_none() && unwrap(&a, &e).is_none());
        // neither the sender nor the words can be seen from outside
        let s = serde_json::to_string(&e).unwrap();
        assert!(!s.contains(&hex(&pa)) && !s.contains("Hello"));
        // somebody else's name on it is noticed
        let fake = Event::bare(&public(&c).unwrap(), 14, now(), vec![], "I am c".into());
        assert!(unwrap(&b, &wrap(&a, &pb, &fake, None).unwrap()).is_none());
        let mut bent = e.clone();
        bent.content.replace_range(40..41, if &bent.content[40..41] == "A" { "B" } else { "A" });
        assert!(unwrap(&b, &bent).is_none());
    }
    #[test]
    fn codes_and_doors() {
        let c = code();
        assert_eq!(tidy_code(&c.to_lowercase().replace('-', " ")).as_deref(), Some(c.as_str()));
        assert!(tidy_code("ABC").is_none() && c.len() == 23);
        let (a, b) = (door("correct horse", "xemp#4821", true).unwrap(), door("correct horse", " XEMP#4821", true).unwrap());
        assert_eq!((a.sec, a.key), (b.sec, b.key));
        assert_ne!(a.sec, door("correct horsf", "xemp#4821", true).unwrap().sec);
        let s = seal(&a.key, &[7; 200_000]);
        assert_eq!(unseal(&a.key, &s).unwrap().len(), 200_000);
        assert!(unseal(&a.sec, &s).is_none() && unseal(&a.key, &s[..90]).is_none());
        let t = std::time::Instant::now();
        door("x", "y", false).unwrap();
        println!("a door takes {:?}", t.elapsed());
    }
}
