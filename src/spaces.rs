//! Several desktops, each with its own windows. The windows of the others are hidden, not closed, and which ones that
//! are is written down, so they come back whatever happens to us.
use crate::sys::Win;

pub const ALL: u8 = 255;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Space { pub name: String, pub wins: Vec<Win> }
#[derive(Clone, Debug, PartialEq)]
pub struct Spaces {
    pub list: Vec<Space>,
    pub at: usize,
    /// Windows that are hidden because of us
    pub away: Vec<isize>,
}
impl Default for Spaces { fn default() -> Spaces { Spaces { list: vec![Space::default()], at: 0, away: vec![] } } }
/// What has to be done to windows: these go, those come, and maybe this one gets the keyboard.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turn { pub hide: Vec<isize>, pub show: Vec<isize>, pub front: Option<isize> }

pub fn title(s: &Space, n: usize) -> String { if s.name.is_empty() { format!("Desktop {}", n + 1) } else { s.name.clone() } }
impl Spaces {
    pub fn with(names: &[String]) -> Spaces { Spaces { list: if names.is_empty() { vec![Space::default()] } else { names.iter().map(|n| Space { name: n.clone(), wins: vec![] }).collect() }, ..Default::default() } }
    pub fn many(&self) -> bool { self.list.len() > 1 }
    pub fn names(&self) -> Vec<String> { if self.many() { self.list.iter().map(|s| s.name.clone()).collect() } else { vec![] } }
    fn home(&self, id: isize) -> Option<usize> { self.list.iter().position(|s| s.wins.iter().any(|w| w.id == id)) }
    /// The windows that can be seen now. `rule` says where an app belongs. Gives the desktop to go to when a new
    /// window belongs on another one.
    pub fn saw(&mut self, now: &[Win], rule: impl Fn(&str) -> Option<u8>) -> Option<usize> {
        let mut to = None;
        for w in now {
            // one that shows itself again is wanted here
            let known = self.away.contains(&w.id) || self.list[self.at].wins.iter().any(|x| x.id == w.id);
            self.away.retain(|a| *a != w.id);
            for (i, s) in self.list.iter_mut().enumerate() { if i != self.at { s.wins.retain(|x| x.id != w.id) } }
            match self.list[self.at].wins.iter_mut().find(|x| x.id == w.id) { Some(x) => *x = w.clone(), None => self.list[self.at].wins.push(w.clone()) }
            if known { continue }
            if let Some(r) = rule(&w.key).filter(|r| *r != ALL).map(|r| r as usize).filter(|r| *r < self.list.len() && *r != self.at) {
                self.list[self.at].wins.retain(|x| x.id != w.id);
                self.list[r].wins.push(w.clone());
                to = Some(r)
            }
        }
        // what was closed
        let at = self.at;
        self.list[at].wins.retain(|w| now.iter().any(|n| n.id == w.id));
        to
    }
    /// Hidden ones whose app has ended.
    pub fn gone(&mut self, there: impl Fn(isize) -> bool) { self.away.retain(|a| there(*a)); let a = self.away.clone(); let at = self.at; for (i, s) in self.list.iter_mut().enumerate() { if i != at { s.wins.retain(|w| a.contains(&w.id)) } } }
    pub fn go(&mut self, n: usize, everywhere: impl Fn(&str) -> bool) -> Option<Turn> {
        if n >= self.list.len() || n == self.at { return None }
        let old = std::mem::replace(&mut self.at, n);
        // apps that are on every desktop come along
        let (along, stay): (Vec<Win>, Vec<Win>) = std::mem::take(&mut self.list[old].wins).into_iter().partition(|w| everywhere(&w.key));
        let hide: Vec<isize> = stay.iter().map(|w| w.id).collect();
        self.list[old].wins = stay;
        let show: Vec<isize> = self.list[n].wins.iter().map(|w| w.id).filter(|i| self.away.contains(i)).collect();
        let front = self.list[n].wins.iter().find(|w| !w.min).map(|w| w.id);
        self.list[n].wins.extend(along);
        self.away.retain(|a| !show.contains(a));
        self.away.extend(&hide);
        Some(Turn { hide, show, front })
    }
    /// The desktop beside this one.
    pub fn next(&self, by: i32) -> Option<usize> { let n = self.at as i32 + by; (n >= 0 && (n as usize) < self.list.len()).then_some(n as usize) }
    pub fn add(&mut self) -> usize { if self.list.len() < 16 { self.list.push(Space::default()) } self.list.len() - 1 }
    /// Sends a window to another desktop.
    pub fn send(&mut self, id: isize, n: usize) -> Turn {
        let Some(from) = self.home(id).filter(|f| *f != n && n < self.list.len()) else { return Turn::default() };
        let i = self.list[from].wins.iter().position(|w| w.id == id).unwrap();
        let w = self.list[from].wins.remove(i);
        self.list[n].wins.insert(0, w);
        if from == self.at { self.away.push(id); Turn { hide: vec![id], ..Default::default() } }
        else if n == self.at { self.away.retain(|a| *a != id); Turn { show: vec![id], front: Some(id), ..Default::default() } }
        else { Turn::default() }
    }
    /// Takes a desktop away. Its windows move to the one before it.
    pub fn drop(&mut self, n: usize) -> Turn {
        if !self.many() || n >= self.list.len() { return Turn::default() }
        let to = if n > 0 { n - 1 } else { 1 };
        let mut t = Turn::default();
        if n == self.at { if let Some(g) = self.go(to, |_| true) { t = g } } // everything comes along
        let left = self.list.remove(n).wins;
        let to = if to > n { to - 1 } else { to };
        if self.at > n { self.at -= 1 }
        for w in left {
            if to == self.at && self.away.contains(&w.id) { self.away.retain(|a| *a != w.id); t.show.push(w.id) }
            self.list[to].wins.push(w)
        }
        t
    }
    /// Windows on the other desktops, and on which.
    pub fn elsewhere(&self) -> Vec<(Win, usize)> { let mut v = vec![]; for (i, s) in self.list.iter().enumerate() { if i != self.at { v.extend(s.wins.iter().map(|w| (w.clone(), i))) } } v }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn w(id: isize, key: &str) -> Win { Win { id, key: key.into(), ..Default::default() } }
    #[test]
    fn windows_stay_with_their_desktop() {
        let mut s = Spaces::default();
        s.saw(&[w(1, "a"), w(2, "b")], |_| None);
        let n = s.add();
        let t = s.go(n, |k| k == "b").unwrap();
        assert_eq!((t.hide, t.show, s.at), (vec![1], vec![], 1));
        s.saw(&[w(2, "b"), w(3, "c")], |_| None);
        assert_eq!(s.elsewhere().iter().map(|x| (x.0.id, x.1)).collect::<Vec<_>>(), [(1, 0)]);
        let t = s.go(0, |k| k == "b").unwrap();
        assert_eq!((t.hide, t.show, t.front), (vec![3], vec![1], Some(1)));
        // b came along both times
        assert!(s.list[0].wins.iter().any(|w| w.id == 2) && !s.list[1].wins.iter().any(|w| w.id == 2));
        // one that shows itself is here from now on
        s.saw(&[w(1, "a"), w(2, "b"), w(3, "c")], |_| None);
        assert!(s.elsewhere().is_empty() && s.away.is_empty())
    }
    #[test]
    fn a_window_can_be_sent_and_a_desktop_taken_away() {
        let mut s = Spaces::default();
        s.saw(&[w(1, "a"), w(2, "b"), w(3, "c")], |_| None);
        s.add();
        s.add();
        assert_eq!(s.send(1, 1).hide, [1]);
        s.saw(&[w(2, "b"), w(3, "c")], |_| None);
        assert_eq!(s.send(2, 2).hide, [2]);
        s.saw(&[w(3, "c")], |_| None);
        // the middle one goes: its window comes to the first, which is in front
        assert_eq!(s.drop(1).show, [1]);
        assert_eq!((s.list.len(), s.at, s.away.clone()), (2, 0, vec![2]));
        // and the one in front goes: what it had moves along with us
        let t = s.drop(0);
        assert_eq!((t.show, t.hide.len(), s.list.len(), s.at), (vec![2], 0, 1, 0));
        let mut all: Vec<isize> = s.list[0].wins.iter().map(|w| w.id).collect();
        all.sort();
        assert_eq!((all, s.away.len()), (vec![1, 2, 3], 0))
    }
    #[test]
    fn an_app_can_have_its_desktop() {
        let mut s = Spaces::with(&["Work".into(), "".into()]);
        assert_eq!((title(&s.list[0], 0), title(&s.list[1], 1)), ("Work".into(), "Desktop 2".into()));
        assert_eq!(s.saw(&[w(5, "chat")], |k| (k == "chat").then_some(1)), Some(1));
        assert_eq!(s.elsewhere()[0].1, 1);
        // it isn't hidden yet; going there keeps it in sight
        let t = s.go(1, |_| false).unwrap();
        assert!(t.hide.is_empty() && s.at == 1);
        assert_eq!(s.saw(&[w(5, "chat")], |k| (k == "chat").then_some(1)), None);
        s.go(0, |_| false);
        s.gone(|_| false);
        assert!(s.elsewhere().is_empty() && s.away.is_empty())
    }
}
