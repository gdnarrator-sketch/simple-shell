//! Every switch that was changed, with the way back.
use crate::sys::Change;

const MOST: usize = 200;
fn file() -> std::path::PathBuf {
    crate::config::dir().join("changes.json")
}
pub fn load() -> Vec<Change> {
    std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
pub fn save(l: &[Change]) {
    if let Ok(s) = serde_json::to_string(l) {
        let t = file().with_extension("tmp");
        if std::fs::write(&t, s).is_ok() {
            let _ = std::fs::rename(t, file());
        }
    }
}
/// Writes down what is about to change. Switches that are already the way they should be don't count.
pub fn note(l: &mut Vec<Change>, now: &[(&'static str, bool)], want: &[(&'static str, bool)], at: i64) {
    // nothing in particular means everything back to how it once was
    if want.is_empty() {
        l.iter_mut().for_each(|c| c.back = true)
    }
    for (id, to) in want {
        let was = now.iter().find(|x| x.0 == *id).map_or(!to, |x| x.1);
        if was == *to {
            continue;
        }
        let n = l.first().map_or(1, |c| c.n + 1);
        l.insert(0, Change { n, id: id.to_string(), to: *to, at, back: false })
    }
    l.truncate(MOST)
}
/// Whether undoing this one still means something: nobody has changed the same switch since.
pub fn open(l: &[Change], c: &Change, now: &[(&'static str, bool)]) -> bool {
    !c.back && l.iter().find(|x| x.id == c.id).is_some_and(|x| x.n == c.n) && now.iter().any(|x| x.0 == c.id && x.1 == c.to)
}
/// Takes one back, or everything since then: what to set.
pub fn back(l: &mut [Change], n: u32, all: bool, now: &[(&'static str, bool)]) -> Vec<(&'static str, bool)> {
    let hit: Vec<u32> = l.iter().filter(|c| if all { c.n >= n } else { c.n == n }).filter(|c| all || open(l, c, now)).map(|c| c.n).collect();
    let mut v: Vec<(&'static str, bool)> = vec![];
    // the oldest of them knows how the switch was before
    for c in l.iter_mut().rev().filter(|c| hit.contains(&c.n) && !c.back) {
        c.back = true;
        let Some(t) = crate::perf::get(&c.id) else { continue };
        if !v.iter().any(|x| x.0 == t.id) {
            v.push((t.id, !c.to))
        }
    }
    v.retain(|(id, to)| now.iter().any(|x| x.0 == *id && x.1 != *to));
    v
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changes_can_be_taken_back() {
        let (a, b) = (crate::perf::ALL[0].id, crate::perf::ALL[1].id);
        let mut l = vec![];
        note(&mut l, &[(a, false), (b, true)], &[(a, true), (b, true)], 5);
        assert_eq!(l.len(), 1); // b was on already
        note(&mut l, &[(a, true), (b, true)], &[(b, false)], 6);
        note(&mut l, &[(a, true), (b, false)], &[(b, true)], 7);
        let now = [(a, true), (b, true)];
        assert!(open(&l, &l[0], &now) && !open(&l, &l[1], &now) && open(&l, &l[2], &now));
        // one of them
        let mut one = l.clone();
        assert_eq!(back(&mut one, 1, false, &now), vec![(a, false)]);
        assert!(one[2].back);
        assert_eq!(back(&mut one, 1, false, &now), vec![]);
        // everything since the first
        assert_eq!(back(&mut l, 1, true, &now), vec![(a, false)]); // b ends up as it began
        assert!(l.iter().all(|c| c.back));
    }
}
