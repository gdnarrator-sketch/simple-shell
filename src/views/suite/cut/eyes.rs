// What is found out about files on a thread of its own, so that the window never waits.
#[derive(Clone)]
enum Job { About(String), Thumb(Media, u32), Wave(Media), Pauses(u64, Media), Beats(Media), Scenes(u64, Media, f64, f64), Heal(u64, Media, f64), Level(u64, Media, f64, f64) }
enum News { Media(Media), Bad(String), Thumb(u64, u32, Option<Arc<Pixmap>>), Wave(u64, Arc<Vec<u8>>), Pauses(u64, Vec<(f64, f64)>), Beats(u64, Vec<f64>, f32), Scenes(u64, Vec<f64>), Heal(u64, Grade), Level(u64, f32) }
#[derive(Default)]
struct Desk { quick: Vec<Job>, slow: std::collections::VecDeque<Job>, news: Vec<News>, busy: usize, stop: bool }
struct Seen {
    desk: Arc<(Mutex<Desk>, Condvar)>,
    thumbs: HashMap<(u64, u32), Option<Arc<Pixmap>>>,
    waves: HashMap<u64, Arc<Vec<u8>>>,
    asked: HashSet<(u64, u32)>,
    on: bool,
}
impl Drop for Seen { fn drop(&mut self) { self.desk.0.lock().unwrap().stop = true; self.desk.1.notify_all() } }
const WAVE: u32 = u32::MAX;
impl Seen {
    fn new() -> Seen { Seen { desk: Default::default(), thumbs: HashMap::new(), waves: HashMap::new(), asked: HashSet::new(), on: false } }
    fn fresh(&self) -> bool { !self.desk.0.lock().unwrap().news.is_empty() }
    fn busy(&self) -> usize { let d = self.desk.0.lock().unwrap(); d.slow.len() + d.busy }
    fn ask(&mut self, j: Job) {
        if !std::mem::replace(&mut self.on, true) { for quick in [true, false] { let d = self.desk.clone(); std::thread::spawn(move || work(d, quick)); } }
        let mut d = self.desk.0.lock().unwrap();
        // what was asked for last is what is looked at now
        if matches!(j, Job::Thumb(..) | Job::About(_)) { if d.quick.len() > 160 { d.quick.drain(..40); } d.quick.push(j) } else { d.slow.push_back(j) }
        drop(d);
        self.desk.1.notify_all()
    }
    /// A small picture of a file near a moment, or the next best one until it is there.
    fn thumb(&mut self, m: &Media, t: f64) -> Option<Arc<Pixmap>> {
        if m.sort == Sort::Sound { return None }
        let k = if m.sort == Sort::Photo { 0 } else { (t.clamp(0., (m.secs - 0.1).max(0.)) * 2.) as u32 };
        if let Some(p) = self.thumbs.get(&(m.id, k)) { return p.clone() }
        if self.asked.insert((m.id, k)) { self.ask(Job::Thumb(m.clone(), k)) }
        (1..40).find_map(|d| self.thumbs.get(&(m.id, k.saturating_sub(d))).or_else(|| self.thumbs.get(&(m.id, k + d)))).cloned().flatten()
    }
    fn wave(&mut self, m: &Media) -> Option<Arc<Vec<u8>>> {
        if !m.sound { return None }
        if self.asked.insert((m.id, WAVE)) { self.ask(Job::Wave(m.clone())) }
        self.waves.get(&m.id).cloned()
    }
}
fn work(d: Arc<(Mutex<Desk>, Condvar)>, quick: bool) {
    use crate::cut::Source;
    let mut src = crate::cut::files::Files::new();
    let mut waves: HashMap<u64, Arc<Vec<u8>>> = HashMap::new();
    loop {
        let j = { let mut g = d.0.lock().unwrap(); loop { if g.stop { return } let j = if quick { g.quick.pop() } else { g.slow.pop_front() }; if let Some(j) = j { g.busy += !quick as usize; break j } g = d.1.wait(g).unwrap() } };
        let stop = || d.0.lock().unwrap().stop;
        let send = |n: News| { d.0.lock().unwrap().news.push(n); if let Some(w) = crate::views::terminal::WAKE.get() { w() } };
        let mut wave = |m: &Media, src: &mut crate::cut::files::Files| waves.entry(m.id).or_insert_with(|| Arc::new(eyes::peaks(m, src, &|v| { send(News::Wave(m.id, Arc::new(v.to_vec()))); !stop() }))).clone();
        match j {
            Job::About(p) => send(match src.about(&p) { Some(m) => News::Media(m), None => News::Bad(p) }),
            Job::Thumb(m, k) => { let p = src.picture(&m, k as f64 / 2., 108).map(|p| if p.height() > 160 { Arc::new(shrink((*p).clone(), 108 * p.width().max(p.height()) / p.height())) } else { p }); send(News::Thumb(m.id, k, p)) }
            Job::Wave(m) => { let w = wave(&m, &mut src); send(News::Wave(m.id, w)) }
            Job::Pauses(id, m) => { let w = wave(&m, &mut src); send(News::Pauses(id, eyes::quiet(&w, 0.45))) }
            Job::Beats(m) => { let (l, n) = eyes::beats(&m, &mut src); send(News::Beats(m.id, l, n)) }
            Job::Scenes(id, m, a, b) => { let l = eyes::scenes(&m, a, b, &mut src, &stop); send(News::Scenes(id, l)) }
            Job::Heal(id, m, t) => if let Some(p) = src.picture(&m, t, 180) { send(News::Heal(id, eyes::heal(&p))) },
            Job::Level(id, m, a, b) => { let w = wave(&m, &mut src); let k = eyes::PEAKS as f64; let mut v: Vec<u8> = w.get((a * k) as usize..((b * k) as usize).min(w.len())).unwrap_or(&[]).to_vec(); v.sort_unstable(); if let Some(l) = v.get(v.len() * 92 / 100).filter(|l| **l > 2) { send(News::Level(id, (20. * (0.42 * 255. / *l as f32).log10()).clamp(-18., 24.))) } }
        }
        if !quick { d.0.lock().unwrap().busy -= 1 }
    }
}
impl Cut {
    /// Takes in what was found out.
    fn hear(&mut self) {
        let l = std::mem::take(&mut self.seen.desk.0.lock().unwrap().news);
        for n in l {
            match n {
                News::Media(mut m) => { if self.p.media.iter().any(|x| x.path == m.path) { continue } m.id = self.p.id(); self.p.suit(&m); self.p.media.push(m); self.touch() }
                News::Bad(p) => { let n = Path::new(&p).file_name().unwrap_or_default().to_string_lossy().into_owned(); self.say(&format!("Windows can't read “{n}”")) }
                News::Thumb(m, k, p) => { if self.seen.thumbs.len() > 4000 { self.seen.thumbs.clear(); self.seen.asked.retain(|a| a.1 == WAVE) } self.seen.thumbs.insert((m, k), p); }
                News::Wave(m, w) => { self.seen.waves.insert(m, w); }
                News::Pauses(id, l) => self.cut_pauses(id, &l),
                News::Beats(m, l, n) => self.on_the_beat(m, &l, n),
                News::Scenes(id, l) => {
                    let Some(c) = self.p.clip(id).cloned() else { continue };
                    if l.is_empty() { self.tell("I looked through it and found only one scene."); continue }
                    self.mark();
                    let mut now = id;
                    for t in &l { let at = c.at + (t - c.from) / c.speed as f64; if let Some(n) = self.p.split(now, at) { now = n } }
                    self.tell(&format!("I found {} scenes and cut between them.", l.len() + 1))
                }
                News::Heal(id, g) => { if let Some(c) = self.p.clip_mut(id) { c.color = Grade { look: c.color.look, much: c.color.much, ..g } } self.touch() }
                News::Level(id, v) => { if let Some(c) = self.p.clip_mut(id) { c.vol = (v * 2.).round() / 2. } self.touch() }
            }
        }
    }
}
