//! What Settings and Windows say to each other about wireless networks.

/// How a network is guarded, from the numbers Windows has for that.
pub fn kind(auth: i32, cipher: i32) -> &'static str {
    match auth {
        _ if matches!(cipher, 1 | 5 | 0x101) => "WEP",
        1 => "Open",
        3 => "WPA Enterprise",
        4 => "WPA Personal",
        6 => "WPA2 Enterprise",
        7 => "WPA2 Personal",
        8 | 11 => "WPA3 Enterprise",
        9 => "WPA3 Personal",
        10 => "Enhanced Open",
        _ => "Secured",
    }
}
/// The same, from the word in a saved profile.
pub fn said(auth: &str) -> &'static str {
    match auth {
        "open" => "Open",
        "WPA" => "WPA Enterprise",
        "WPAPSK" => "WPA Personal",
        "WPA2" => "WPA2 Enterprise",
        "WPA2PSK" => "WPA2 Personal",
        "WPA3" | "WPA3ENT" | "WPA3ENT192" => "WPA3 Enterprise",
        "WPA3SAE" => "WPA3 Personal",
        "OWE" => "Enhanced Open",
        _ => "Secured",
    }
}
/// The text between two tags, the first time they come up.
pub fn within<'a>(x: &'a str, tag: &str) -> Option<&'a str> {
    let a = x.find(&format!("<{tag}>"))? + tag.len() + 2;
    Some(x[a..a + x[a..].find("</")?].trim())
}
fn safe(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).map(|c| match c { '&' => "&amp;".into(), '<' => "&lt;".into(), '>' => "&gt;".into(), '"' => "&quot;".into(), '\'' => "&apos;".into(), c => c.to_string() }).collect()
}
/// Whether a password can be one for this kind of network.
pub fn good(kind: &str, word: &str) -> bool {
    let n = word.len();
    match kind {
        "Open" | "Enhanced Open" => true,
        "WPA3 Personal" => n > 0 && n < 128,
        _ => (8..=63).contains(&n) || n == 64 && word.bytes().all(|b| b.is_ascii_hexdigit()),
    }
}
/// The profile Windows wants for a network with one password for everybody, or with none.
pub fn profile(name: &str, kind: &str, word: &str, hidden: bool) -> Option<String> {
    if name.is_empty() || name.len() > 32 || !good(kind, word) { return None }
    let (auth, enc) = match kind { "Open" => ("open", "none"), "Enhanced Open" => ("OWE", "AES"), "WPA3 Personal" => ("WPA3SAE", "AES"), "WPA Personal" => ("WPAPSK", "TKIP"), "WPA2 Personal" => ("WPA2PSK", "AES"), _ => return None };
    let hex: String = name.bytes().map(|b| format!("{b:02X}")).collect();
    let key = if matches!(kind, "Open" | "Enhanced Open") { String::new() } else { format!("<sharedKey><keyType>{}</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>", if word.len() == 64 && kind != "WPA3 Personal" { "networkKey" } else { "passPhrase" }, safe(word)) };
    Some(format!("<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{n}</name><SSIDConfig><SSID><hex>{hex}</hex><name>{n}</name></SSID><nonBroadcast>{hidden}</nonBroadcast></SSIDConfig><connectionType>ESS</connectionType><connectionMode>auto</connectionMode><MSM><security><authEncryption><authentication>{auth}</authentication><encryption>{enc}</encryption><useOneX>false</useOneX></authEncryption>{key}</security></MSM></WLANProfile>", n = safe(name)))
}
/// A network somebody wants to join.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Join {
    pub name: String,
    pub kind: String,
    pub word: String,
    pub hidden: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profiles() {
        let p = profile("Tom & \"Jerry\"", "WPA2 Personal", "a<b>c&d12", false).unwrap();
        assert!(p.contains("<name>Tom &amp; &quot;Jerry&quot;</name>") && p.contains("<hex>546F6D20") && p.contains("<keyMaterial>a&lt;b&gt;c&amp;d12</keyMaterial>"), "{p}");
        assert_eq!(said(within(&p, "authentication").unwrap()), "WPA2 Personal");
        assert!(!profile("Cafe", "Open", "", true).unwrap().contains("sharedKey"));
        // too short, too long, or for a company's own sign-in
        assert!(profile("x", "WPA2 Personal", "short", false).is_none() && profile(&"x".repeat(33), "Open", "", false).is_none() && profile("x", "WPA2 Enterprise", "12345678", false).is_none());
        assert_eq!((kind(7, 4), kind(9, 4), kind(1, 0), kind(1, 1)), ("WPA2 Personal", "WPA3 Personal", "Open", "WEP"));
    }
}
