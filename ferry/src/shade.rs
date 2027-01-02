//! Turns one of Metal's compiled shaders into GLSL, which the graphics driver of this PC takes. Nothing of the app is
//! changed: the shader is read, and the same sums are written down in another language.
//!
//! Memory is an array of words, and a pointer is a place in one: which array is known while translating, where in it
//! is a number. Blocks run in order, each one behind a question whether it is its turn, so any shape of code works.
use crate::bits::{Body, Ins, Kind, Meta, Module, Op, Ty, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Stage { Vertex, Fragment, Kernel }
/// Which way of looking at a texture goes with it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)] pub enum Look { None, Slot(u32), Fixed(u64) }
#[derive(Clone, Debug)] pub struct Tex { pub slot: u32, pub look: Look, pub name: String, /** written to, as an image */ pub image: bool, pub shadow: bool }
#[derive(Clone, Debug)] pub struct Buf { pub slot: u32, pub name: String, pub written: bool }
#[derive(Clone, Debug, Default)] pub struct Shader { pub text: String, pub bufs: Vec<Buf>, pub texs: Vec<Tex>, /** places of what comes in for each corner */ pub ins: Vec<u32>, pub outs: Vec<u32>, /** what the stage before has to give, with its kind */ pub takes: Vec<(String, String)>, pub gives: Vec<String>, pub size: [u32; 3] }
/// Where the size of a group goes, which only the app's call says.
pub const GROUP: &str = "GROUP_SIZE";

type R<T> = Result<T, String>;
#[derive(Clone, PartialEq, Debug)] enum Base { Buf(u32), Mem(usize), Con(usize), Tex(u32, usize), Look(Look), Shared(usize), None }
struct W<'a> { m: &'a Module, b: &'a Body, st: Stage, pre: char, args: Vec<(String, Base)>, bufs: BTreeMap<u32, bool>, texs: BTreeMap<(u32, Look, u8), (String, Tex)>, cons: BTreeSet<usize>, kinds: HashMap<usize, String>, out: String, outs: Vec<Vec<String>>, body_ins: HashMap<usize, &'a Ins> , fixed: HashMap<usize, u64>, known: HashMap<usize, String>, funs: BTreeSet<usize>, sub: bool, split: HashMap<usize, Vec<(usize, u64)>> }

fn clean(n: &str) -> String { let mut s = String::from("x"); for c in n.chars() { s.push(if c.is_ascii_alphanumeric() { c } else { 'z' }) } s }
fn num(s: &str) -> Option<u64> { s.strip_suffix('u')?.parse().ok() }
fn plus(a: &str, n: u64) -> String { match num(a) { Some(x) => format!("{}u", x + n), None if n == 0 => a.into(), None => format!("({a}+{n}u)") } }
fn real(x: f32) -> String { if x.is_finite() { let s = format!("{x:?}"); if x < 0. || x == 0. && x.is_sign_negative() { format!("({s})") } else { s } } else { format!("uintBitsToFloat({}u)", x.to_bits()) } }
pub fn half(h: u16) -> f32 { let (s, e, f) = ((h >> 15) as u32, (h >> 10 & 31) as i32, (h & 1023) as u32); let v = match e { 0 => f as f32 * 2f32.powi(-24), 31 => if f == 0 { f32::INFINITY } else { f32::NAN }, _ => (1. + f as f32 / 1024.) * 2f32.powi(e - 15) }; if s == 1 { -v } else { v } }

impl<'a> W<'a> {
    fn t(&self, t: usize) -> &'a Ty { self.m.types.get(t).unwrap_or(&Ty::Other) }
    fn v(&self, i: usize) -> R<&'a Value> { if i < self.b.first { self.m.values.get(i) } else { self.b.more.get(i - self.b.first) }.ok_or_else(|| "a value is missing".into()) }
    /// How many parts, and what each is. A matrix or a struct has none.
    fn shape(&self, t: usize) -> R<(usize, usize)> { Ok(match self.t(t) { Ty::Vec(n, e) => (*n, *e), Ty::Float | Ty::Half | Ty::Int(_) => (1, t), o => return Err(format!("a {o:?} isn't a number")) }) }
    fn gl(&self, t: usize) -> R<String> { let (n, e) = self.shape(t)?; let k = match self.t(e) { Ty::Float | Ty::Half => 0, Ty::Int(1) => 2, _ => 1 }; if n > 4 { return Err("more than four parts".into()) } Ok(if n == 1 { ["float", "uint", "bool"][k].into() } else { format!("{}{n}", ["vec", "uvec", "bvec"][k]) }) }
    fn flat(&self, t: usize) -> bool { matches!(self.t(t), Ty::Float | Ty::Half | Ty::Int(_) | Ty::Vec(..)) }
    fn bits(&self, e: usize) -> u32 { match self.t(e) { Ty::Half => 16, Ty::Float => 32, Ty::Int(n) => *n, _ => 64 } }
    fn size(&self, t: usize) -> u64 { match self.t(t) { Ty::Half => 2, Ty::Float => 4, Ty::Int(n) => (*n as u64).div_ceil(8).next_power_of_two(), Ty::Ptr(..) => 8, Ty::Vec(n, e) => if self.t(*e) == &Ty::Int(1) { 1 } else { (self.size(*e) * *n as u64).next_power_of_two() }, Ty::Arr(n, e) => *n as u64 * self.size(*e).next_multiple_of(self.align(*e)), Ty::Struct(..) => self.fields(t).1, _ => 0 } }
    fn align(&self, t: usize) -> u64 { match self.t(t) { Ty::Arr(_, e) => self.align(*e), Ty::Struct(f, packed) => if *packed { 1 } else { f.iter().map(|f| self.align(*f)).max().unwrap_or(1) }, _ => self.size(t).max(1) } }
    fn fields(&self, t: usize) -> (Vec<u64>, u64) { let Ty::Struct(f, packed) = self.t(t) else { return (vec![], 0) }; let (mut at, mut l) = (0u64, vec![]); for f in f { if !packed { at = at.next_multiple_of(self.align(*f)) } l.push(at); at += self.size(*f) } (l, at.next_multiple_of(self.align(t))) }
    /// The numbers a struct or a list is made of, one after the other.
    fn leaves(&self, t: usize, o: &mut Vec<usize>) { match self.t(t) { Ty::Struct(f, _) => f.iter().for_each(|f| self.leaves(*f, o)), Ty::Arr(n, e) => (0..*n).for_each(|_| self.leaves(*e, o)), _ => o.push(t) } }
    fn leaf_at(&self, mut t: usize, path: &[usize]) -> R<(usize, usize)> { let mut at = 0; let mut count = |t: usize| { let mut l = vec![]; self.leaves(t, &mut l); l.len() }; for p in path { match self.t(t) { Ty::Struct(f, _) => { at += f.iter().take(*p).map(|f| count(*f)).sum::<usize>(); t = *f.get(*p).ok_or("no such field")? } Ty::Arr(_, e) => { at += p * count(*e); t = *e } _ => return Err("no such field".into()) } } Ok((at, t)) }

    // ---- what a value is called
    fn constant(&self, t: usize, k: &Kind) -> R<String> {
        let (n, e) = self.shape(t)?; let g = self.gl(t)?;
        let one = |x: u64| match self.t(e) { Ty::Half => real(half(x as u16)), Ty::Float => real(f32::from_bits(x as u32)), Ty::Int(1) => (x & 1 != 0).to_string(), Ty::Int(b) => format!("{}u", if *b < 32 { x as u32 & ((1 << b) - 1) } else { x as u32 }), _ => "0u".into() };
        Ok(match k {
            Kind::Null | Kind::Undef => if n == 1 { one(0) } else { format!("{g}({})", one(0)) }
            Kind::Int(x) => one(*x as u64), Kind::Real(x) => one(*x),
            Kind::Raw(v) => if n == 1 { one(*v.first().unwrap_or(&0)) } else { format!("{g}({})", v.iter().map(|x| one(*x)).collect::<Vec<_>>().join(",")) }
            Kind::Many(l) => format!("{g}({})", l.iter().map(|i| self.e(*i)).collect::<R<Vec<_>>>()?.join(",")),
            o => return Err(format!("a constant like {o:?}")),
        })
    }
    fn e(&self, i: usize) -> R<String> {
        if let Some(x) = self.fixed.get(&i) { let v = self.v(i)?; return self.constant(v.ty, &Kind::Int(*x as i64)) }
        let v = self.v(i)?; match &v.kind { Kind::Arg(n) => match self.args.get(*n) { Some((a, _)) if a.starts_with('?') => Err(format!("what comes in as {}", &a[1..])), Some((a, _)) if !a.is_empty() => Ok(a.clone()), _ => Err("something that comes in isn't known".into()) }, Kind::Ins => Ok(format!("v{i}")), Kind::Cast(_) | Kind::Gep(..) if matches!(self.t(v.ty), Ty::Ptr(..)) => Ok(self.p(i)?.1), k => self.constant(v.ty, k) } }
    fn leaf(&self, i: usize, k: usize) -> R<String> {
        let v = self.v(i)?; if self.flat(v.ty) || matches!(self.t(v.ty), Ty::Ptr(..)) { return self.e(i) }
        match &v.kind { Kind::Ins => Ok(format!("v{i}_{k}")), kind => { let mut l = vec![]; self.leaves(v.ty, &mut l); let t = *l.get(k).ok_or("no such field")?; match kind { Kind::Many(p) => { let mut at = 0; for p in p { let mut l = vec![]; self.leaves(self.v(*p)?.ty, &mut l); if k < at + l.len() { return self.leaf(*p, k - at) } at += l.len() } Err("no such field".into()) } Kind::Null | Kind::Undef => self.constant(t, &Kind::Null), Kind::Raw(r) => self.constant(t, &Kind::Raw(vec![*r.get(k).unwrap_or(&0)])), _ => Err("an unknown struct".into()) } } }
    }
    fn int(&self, i: usize) -> Option<u64> { if let Some(x) = self.fixed.get(&i) { return Some(*x) } match self.v(i).ok()?.kind { Kind::Int(x) => Some(x as u64), Kind::Null | Kind::Undef => Some(0), _ => None } }
    fn base(&self, i: usize, seen: &mut HashSet<usize>) -> Base {
        if !seen.insert(i) { return Base::None } let Ok(v) = self.v(i) else { return Base::None };
        match &v.kind {
            Kind::Arg(n) => self.args.get(*n).map_or(Base::None, |a| a.1.clone()), Kind::Var { space, .. } => if let Some(k) = self.state(i) { Base::Look(Look::Fixed(k)) } else if *space == 3 { Base::Shared(i) } else { Base::Con(i) },
            Kind::Gep(_, l) => l.first().map_or(Base::None, |a| self.base(*a, seen)), // newer compilers write the way of looking as a bare number
            Kind::Cast(a) => if let Ok(Kind::Int(k)) = self.v(*a).map(|v| &v.kind) { Base::Look(Look::Fixed(*k as u64)) } else { self.base(*a, seen) },
            Kind::Ins => { let Some(x) = self.body_ins.get(&i) else { return Base::None }; match &x.op { Op::Room(_) => Base::Mem(i), Op::Gep(_) | Op::Cast(_) | Op::Same => self.base(x.args[0], seen), Op::Pick => match self.base(x.args[0], seen) { Base::None => self.base(x.args[1], seen), b => b }, Op::Phi(l) => l.iter().map(|p| self.base(p.0, seen)).find(|b| *b != Base::None).unwrap_or(Base::None), _ => Base::None } }
            _ => Base::None,
        }
    }
    /// A way of looking that is written in the shader itself.
    fn state(&self, i: usize) -> Option<u64> {
        for n in self.m.named.get("air.sampler_states")? { if let Some(Meta::Node(l)) = self.m.metas.get(*n) { let mut hit = false; let mut text = false; for x in l.iter().flatten() { match self.m.metas.get(*x) { Some(Meta::Value(v)) if *v == i => hit = true, Some(Meta::Text(t)) if t == "air.sampler_state" => text = true, _ => {} } } if hit && text { let Kind::Var { init, .. } = self.m.values.get(i)?.kind else { return None }; return match self.m.values.get(init.checked_sub(1)?)?.kind { Kind::Int(x) => Some(x as u64), _ => Some(0) } } } }
        None
    }
    fn p(&self, i: usize) -> R<(Base, String)> {
        let b = self.base(i, &mut HashSet::new()); if b == Base::None { return Err("a pointer that leads to an unknown place".into()) }
        let v = self.v(i)?; Ok((b, match &v.kind { Kind::Ins if self.known.contains_key(&i) => self.known[&i].clone(), Kind::Ins if !matches!(self.body_ins.get(&i).map(|x| &x.op), Some(Op::Room(_))) => format!("v{i}"), Kind::Gep(el, l) => self.step(*el, l)?, Kind::Cast(a) => self.p(*a)?.1, _ => "0u".into() }))
    }
    fn step(&self, el: usize, l: &[usize]) -> R<String> {
        let (_, mut off) = self.p(l[0])?; let mut t = el; let mut el = el;
        if el == usize::MAX { el = match self.v(l[0])?.kind { Kind::Var { el, .. } => el, _ => match self.t(self.v(l[0])?.ty) { Ty::Ptr(e, _) => *e, _ => return Err("a step of unknown size".into()) } }; t = el }
        for (k, a) in l.iter().enumerate().skip(1) {
            if k > 1 { if let Ty::Struct(f, _) = self.t(t) { let n = self.int(*a).ok_or("a field that isn't known")? as usize; off = plus(&off, *self.fields(t).0.get(n).ok_or("no such field")?); t = f[n]; continue } t = match self.t(t) { Ty::Arr(_, e) | Ty::Vec(_, e) => *e, _ => return Err("a step into a number".into()) } }
            let s = if k == 1 { self.size(el).next_multiple_of(self.align(el)) } else { self.size(t).next_multiple_of(self.align(t)) };
            off = match self.int(*a) { Some(n) if (n as i64) >= 0 => plus(&off, n.wrapping_mul(s) & 0xffff_ffff), Some(n) => format!("({off}+{}u)", (n.wrapping_mul(s)) as u32), None => { let e = self.e(*a)?; let e = if s == 1 { e } else { format!("{e}*{s}u") }; if num(&off) == Some(0) { format!("({e})") } else { format!("({off}+{e})") } } }
        }
        Ok(off)
    }
    fn word(&self, b: &Base, off: &str) -> R<String> {
        let i = match num(off) { Some(n) => format!("{}u", n / 4), None => format!("{off}>>2") };
        Ok(match b { Base::Buf(n) => format!("{0}b{n}.w[{0}a{n}+({i})]", self.pre), Base::Mem(k) => format!("m{k}[{i}]"), Base::Con(k) => format!("g{k}[{i}]"), Base::Shared(k) => format!("s{k}[{i}]"), _ => return Err("this place can't be read".into()) })
    }
    fn note(&mut self, b: &Base, write: bool) { match b { Base::Con(k) => { self.cons.insert(*k); } Base::Buf(n) => *self.bufs.entry(*n).or_default() |= write, _ => {} } }
    /// A variable that is only ever asked for in known places is a few plain ones; drivers keep those where it is fast.
    fn rooms(&mut self) {
        let b = self.b; let mut all: HashMap<usize, usize> = b.blocks.iter().flatten().filter_map(|x| if let Op::Room(el) = x.op { Some((x.id, el)) } else { None }).collect(); if all.is_empty() { return }
        let order = self.order(); for x in order.iter().flat_map(|k| &b.blocks[*k]) { if let Op::Gep(_) | Op::Cast(_) | Op::Same = x.op { if let (Base::Mem(_), true) = (self.base(x.args[0], &mut HashSet::new()), matches!(self.t(x.ty), Ty::Ptr(..))) { let s = if let Op::Gep(el) = x.op { self.step(el, &x.args) } else { self.p(x.args[0]).map(|p| p.1) }; if let Ok(s) = s { if num(&s).is_some() { self.known.insert(x.id, s); } } } } }
        for (k, el) in &all { let mut l = vec![]; self.spread(*el, 0, &mut l); if l.len() <= 64 && l.iter().all(|l| self.flat(l.0)) { self.split.insert(*k, l); } }
        for x in b.blocks.iter().flatten() {
            let mut no = |w: &Self, i: usize| if let Base::Mem(k) = w.base(i, &mut HashSet::new()) { all.insert(k, usize::MAX); };
            match &x.op {
                Op::Load | Op::Store => { let t = if x.op == Op::Load { x.ty } else { self.v(x.args[1]).map_or(0, |v| v.ty) }; if let Ok((Base::Mem(k), off)) = self.p(x.args[0]) { let mut l = vec![]; self.spread(t, 0, &mut l); let ok = num(&off).is_some_and(|o| l.iter().all(|(t, a)| self.slot(k, o + a, *t).is_some())); if !ok { no(self, x.args[0]) } } else { no(self, x.args[0]) } if x.op == Op::Store { no(self, x.args[1]) } }
                Op::Gep(_) | Op::Same | Op::Cast(_) => if !self.known.contains_key(&x.id) { no(self, x.args[0]) },
                Op::Phi(l) => l.iter().for_each(|p| no(self, p.0)), _ => x.args.iter().for_each(|a| no(self, *a)),
            }
        }
        self.split.retain(|k, _| all.get(k) != Some(&usize::MAX));
    }
    /// The plain variable that stands for this place, or a part of it.
    fn slot(&self, k: usize, off: u64, t: usize) -> Option<String> { let l = self.split.get(&k)?; let i = l.iter().rposition(|l| l.1 <= off)?; let (lt, at) = l[i]; if at == off && self.gl(lt).ok()? == self.gl(t).ok()? && self.bits(self.shape(lt).ok()?.1) == self.bits(self.shape(t).ok()?.1) { return Some(format!("m{k}_{i}")) } let ((n, e), (m, f)) = (self.shape(lt).ok()?, self.shape(t).ok()?); let s = self.size(e); let c = (off - at) / s; (n > 1 && m == 1 && self.t(e) == self.t(f) && (off - at) % s == 0 && c < n as u64).then(|| format!("m{k}_{i}.{}", ["x", "y", "z", "w"][c as usize])) }
    /// The blocks that can be reached, each after all that lead to it, loops aside.
    fn order(&self) -> Vec<usize> {
        let n = self.b.blocks.len(); let (mut order, mut seen, mut st) = (vec![], vec![false; n], vec![(0usize, 0usize)]); seen[0] = true;
        while let Some((b, i)) = st.last_mut() { let to = self.next(*b); if *i < to.len() { let t = to[to.len() - 1 - *i]; *i += 1; if t < n && !seen[t] { seen[t] = true; st.push((t, 0)) } } else { order.push(*b); st.pop(); } }
        order.reverse(); order
    }
    fn load(&self, t: usize, b: &Base, off: &str) -> R<String> {
        if let (Base::Mem(k), Some(o)) = (b, num(off)) { if let Some(s) = self.slot(*k, o, t) { return Ok(s) } }
        let (n, e) = self.shape(t)?; let s = self.size(e); let mut l = vec![];
        for k in 0..n as u64 { let o = plus(off, k * s); let w = self.word(b, &o)?; let sh = match num(&o) { Some(x) => format!("{}", (x & 3) * 8), None => format!("int(({o}&3u)<<3)") };
            l.push(match self.t(e) { Ty::Float => format!("uintBitsToFloat({w})"), Ty::Half => format!("unpackHalf2x16(bitfieldExtract({w},{sh},16)).x"), Ty::Int(1) => format!("(bitfieldExtract({w},{sh},1)!=0u)"), Ty::Int(8) => format!("bitfieldExtract({w},{sh},8)"), Ty::Int(16) => format!("bitfieldExtract({w},{sh},16)"), _ => w }) }
        Ok(if n == 1 { l.remove(0) } else { format!("{}({})", self.gl(t)?, l.join(",")) })
    }
    fn store(&self, t: usize, b: &Base, off: &str, x: &str) -> R<String> {
        if let (Base::Mem(k), Some(o)) = (b, num(off)) { if let Some(s) = self.slot(*k, o, t) { return Ok(format!("{s}={x};")) } }
        let (n, e) = self.shape(t)?; let s = self.size(e); let mut o = String::new();
        for k in 0..n as u64 { let at = plus(off, k * s); let w = self.word(b, &at)?; let sh = match num(&at) { Some(x) => format!("{}", (x & 3) * 8), None => format!("int(({at}&3u)<<3)") }; let x = if n == 1 { x.to_string() } else { format!("{x}[{k}]") };
            let _ = match self.t(e) { Ty::Float => write!(o, "{w}=floatBitsToUint({x});"), Ty::Half => write!(o, "{w}=bitfieldInsert({w},packHalf2x16(vec2({x},0.)),{sh},16);"), Ty::Int(1) => write!(o, "{w}=bitfieldInsert({w},uint({x}),{sh},8);"), Ty::Int(b @ (8 | 16)) => write!(o, "{w}=bitfieldInsert({w},{x},{sh},{b});"), Ty::Int(64) => write!(o, "{w}={x};{}=0u;", self.word(b, &plus(&at, 4))?), _ => write!(o, "{w}={x};") }; }
        Ok(o)
    }
    /// Signed, as wide as it is.
    fn signed(&self, t: usize, x: &str) -> R<String> { let (n, e) = self.shape(t)?; let b = self.bits(e); let g = if n == 1 { "int".to_string() } else { format!("ivec{n}") }; Ok(match b { 1 => format!("(-{g}({x}))"), 32.. => format!("{g}({x})"), _ => format!("bitfieldExtract({g}({x}),0,{b})") }) }
    /// Only the bits that are its own.
    fn own(&self, t: usize, x: String) -> R<String> { let (_, e) = self.shape(t)?; Ok(match self.t(e) { Ty::Int(b) if *b < 32 && *b > 1 => format!("(({x})&{}u)", (1u32 << b) - 1), _ => x }) }
    fn recast(&self, from: usize, to: usize, x: &str) -> R<String> {
        if let Ty::Ptr(..) = self.t(to) { return Ok(x.into()) }
        let ((n, e), (m, f)) = (self.shape(from)?, self.shape(to)?); let (a, b) = (self.bits(e), self.bits(f)); let (g, h) = (self.gl(from)?, self.gl(to)?);
        if g == h && a == b { return Ok(x.into()) } let fl = |t: usize| matches!(self.t(t), Ty::Float | Ty::Half);
        if a == 32 && b == 32 && n == m { return Ok(if fl(e) { format!("floatBitsToUint({x})") } else { format!("uintBitsToFloat({x})") }) }
        let part = |k: usize| if n == 1 { x.to_string() } else { format!("{x}[{k}]") };
        let raw: Vec<String> = (0..n).map(|k| match self.t(e) { Ty::Float => format!("floatBitsToUint({})", part(k)), Ty::Half => format!("packHalf2x16(vec2({},0.))", part(k)), Ty::Int(1) => format!("uint({})", part(k)), _ => part(k) }).collect();
        let mut l = vec![];
        for k in 0..m { let w = if b <= a { format!("bitfieldExtract({},{},{})", raw.get(k * b as usize / a as usize).ok_or("sizes differ")?, k as u32 * b % a, b.min(32)) } else { (0..(b.min(32) / a) as usize).map(|j| raw.get(k * (b / a) as usize + j).map(|r| format!("({r}<<{})", j as u32 * a))).collect::<Option<Vec<_>>>().ok_or("sizes differ")?.join("|") };
            l.push(match self.t(f) { Ty::Float => format!("uintBitsToFloat({w})"), Ty::Half => format!("unpackHalf2x16({w}).x"), Ty::Int(1) => format!("(({w})!=0u)"), _ => format!("({w})") }) }
        Ok(if m == 1 { l.remove(0) } else { format!("{h}({})", l.join(",")) })
    }

    // ---- single steps
    fn bin(&self, op: u64, t: usize, a: &str, b: &str) -> R<String> {
        let (n, e) = self.shape(t)?; let fl = matches!(self.t(e), Ty::Float | Ty::Half);
        if fl { return Ok(match op { 0 => format!("({a}+{b})"), 1 => format!("({a}-{b})"), 2 => format!("({a}*{b})"), 4 | 3 => format!("({a}/{b})"), _ => format!("({a}-{b}*trunc({a}/{b}))") }) }
        if self.t(e) == &Ty::Int(1) { let (and, or) = (op == 10 || op == 2, op == 11); return Ok(if n == 1 { format!("({a}{}{b})", if and { "&&" } else if or { "||" } else { "!=" }) } else { let g = format!("uvec{n}"); format!("bvec{n}({g}({a}){}{g}({b}))", if and { "&" } else if or { "|" } else { "^" }) }) }
        let g = self.gl(t)?; let s = |x: &str| self.signed(t, x);
        self.own(t, match op { 0 => format!("({a}+{b})"), 1 => format!("({a}-{b})"), 2 => format!("({a}*{b})"), 3 => format!("({a}/{b})"), 4 => format!("{g}({}/{})", s(a)?, s(b)?), 5 => format!("({a}%{b})"), 6 => { let (a, b) = (s(a)?, s(b)?); format!("{g}({a}-({a}/{b})*{b})") } 7 => format!("({a}<<{b})"), 8 => format!("({a}>>{b})"), 9 => format!("{g}({}>>{b})", s(a)?), 10 => format!("({a}&{b})"), 11 => format!("({a}|{b})"), _ => format!("({a}^{b})") })
    }
    fn cmp(&self, p: u64, t: usize, a: &str, b: &str) -> R<String> {
        if let Ty::Ptr(..) = self.t(t) { return Ok(format!("({a}{}{b})", if p == 32 { "==" } else { "!=" })) }
        let (n, _) = self.shape(t)?; let (a, b) = if (38..42).contains(&p) { (self.signed(t, a)?, self.signed(t, b)?) } else { (a.to_string(), b.to_string()) };
        let (o, f) = match p { 0 => return Ok(if n == 1 { "false".into() } else { format!("bvec{n}(false)") }), 15 => return Ok(if n == 1 { "true".into() } else { format!("bvec{n}(true)") }),
            7 | 8 => { let x = format!("isnan({a}+{b})"); return Ok(if p == 8 { x } else if n == 1 { format!("(!{x})") } else { format!("not({x})") }) }
            1 | 9 | 32 => ("==", "equal"), 6 | 14 | 33 => ("!=", "notEqual"), 2 | 10 | 34 | 38 => (">", "greaterThan"), 3 | 11 | 35 | 39 => (">=", "greaterThanEqual"), 4 | 12 | 36 | 40 => ("<", "lessThan"), _ => ("<=", "lessThanEqual") };
        Ok(if n == 1 { format!("({a}{o}{b})") } else { format!("{f}({a},{b})") })
    }
    fn cast(&self, op: u64, from: usize, to: usize, x: &str) -> R<String> {
        if matches!(op, 11 | 12 | 9 | 10) { return if matches!(self.t(from), Ty::Ptr(..)) { Ok(x.into()) } else { self.recast(from, to, x) } }
        let g = self.gl(to)?; let (_, e) = self.shape(to)?;
        Ok(match op { 0 if self.t(e) == &Ty::Int(1) => { let (n, _) = self.shape(from)?; if n == 1 { format!("(({x}&1u)!=0u)") } else { format!("notEqual({x}&1u,uvec{n}(0u))") } } 0 => self.own(to, x.into())?, 1 => format!("{g}({x})"), 2 => self.own(to, format!("{g}({})", self.signed(from, x)?))?, 3 => self.own(to, format!("{g}({x})"))?, 4 => { let (n, _) = self.shape(to)?; let i = if n == 1 { "int".to_string() } else { format!("ivec{n}") }; self.own(to, format!("{g}({i}({x}))"))? } 5 => format!("{g}({x})"), 6 => format!("{g}({})", self.signed(from, x)?), _ => x.into() })
    }
    /// The name of a texture together with the way it is looked at.
    fn tex(&mut self, arg: usize, look: Look, dim: &str, shadow: bool, image: bool) -> R<String> {
        let Base::Tex(slot, n) = self.base(arg, &mut HashSet::new()) else { return Err("an unknown texture".into()) };
        let kind = self.kinds.get(&n).cloned().unwrap_or_default(); let k = if kind.contains("<uint") || kind.contains("<ushort") { "u" } else if kind.contains("<int") || kind.contains("<short") { "i" } else { "" };
        let d = match dim { "1d" => "1D", "1d_array" => "1DArray", "2d" => "2D", "2d_array" => "2DArray", "3d" => "3D", "cube" => "Cube", "cube_array" => "CubeArray", "2d_ms" => "2DMS", "2d_ms_array" => "2DMSArray", "buffer_1d" => "Buffer", d => return Err(format!("a texture of the kind {d}")) };
        let key = (slot, look, shadow as u8 | (image as u8) << 1); let name = format!("{}t{slot}{}{}{}", self.pre, match look { Look::None => "n".into(), Look::Slot(s) => format!("s{s}"), Look::Fixed(x) => format!("f{x:x}") }, if shadow { "c" } else { "" }, if image { "w" } else { "" });
        let ty = if image { format!("writeonly uniform {k}image{d}") } else { format!("uniform {k}sampler{d}{}", if shadow { "Shadow" } else { "" }) };
        self.texs.entry(key).or_insert((format!("{ty} {name};\n"), Tex { slot, look, name: name.clone(), image, shadow })); Ok(name)
    }
    fn vec_of(&self, parts: &[(String, usize)], int: bool) -> String { let n: usize = parts.iter().map(|p| p.1).sum(); let w = |x: &str, k: usize| if int { if k == 1 { format!("int({x})") } else { format!("ivec{k}({x})") } } else { x.to_string() }; if parts.len() == 1 { return w(&parts[0].0, n) } format!("{}vec{n}({})", if int { "i" } else { "" }, parts.iter().map(|p| w(&p.0, p.1)).collect::<Vec<_>>().join(",")) }
    fn texture(&mut self, name: &str, a: &[usize]) -> R<String> {
        let name = name.split('.').next().unwrap_or(""); let (verb, rest) = if let Some((v, r)) = name.split_once("_texture_") { (v, r) } else if let Some((v, r)) = name.split_once("_depth_") { (v, r) } else { return Err(format!("air.{name}")) };
        let depth = name.contains("_depth_"); let (dim, grad) = match rest.strip_suffix("_grad") { Some(d) => (d, true), None => (rest, false) }; let list = dim.ends_with("_array"); let compare = verb.contains("compare");
        let shape: Vec<(usize, u32, bool)> = a.iter().map(|x| self.v(*x).map(|v| match self.shape(v.ty) { Ok((n, e)) => (n, self.bits(e), matches!(self.t(e), Ty::Float | Ty::Half)), Err(_) => (0, 0, false) })).collect::<R<_>>()?;
        if verb.starts_with("get_") { let t = self.tex(a[0], Look::None, dim, false, false)?; let lod = a.get(1).map_or(Ok("0u".into()), |x| self.e(*x))?; let s = if dim.contains("_ms") || dim.starts_with("buffer") { format!("textureSize({t})") } else { format!("textureSize({t},int({lod}))") }; let w = if dim.starts_with("1d") && !list || dim.starts_with("buffer") { s.clone() } else { format!("{s}.x") };
            return Ok(format!("uint({})", match verb { "get_width" => w, "get_height" => format!("{s}.y"), "get_depth" => format!("{s}.z"), "get_array_size" => format!("{s}.{}", if dim.starts_with("1d") { "y" } else { "z" }), "get_num_mip_levels" => format!("textureQueryLevels({t})"), "get_num_samples" => format!("textureSamples({t})"), _ => return Err(format!("air.{name}")) })) }
        if verb == "read" || verb == "write" {
            let w = verb == "write"; let mut i = 1; while i < a.len() && depth && shape[i].0 == 1 && !dim.starts_with("1d") { i += 1 }
            let mut c = vec![(self.e(a[i])?, shape[i].0)]; i += 1; if list || dim.starts_with("cube") { c.push((self.e(a[i])?, 1)); i += 1 } let c = self.vec_of(&c, true);
            if w { let t = self.tex(a[0], Look::None, dim, false, true)?; let (x, n) = (self.e(a[i])?, shape[i]); let g = if n.2 { "vec4" } else { "uvec4" }; let kind = match self.base(a[0], &mut HashSet::new()) { Base::Tex(_, n) => self.kinds.get(&n).cloned().unwrap_or_default(), _ => String::new() }; let x = if n.0 == 4 { x } else { format!("{g}({x}{})", ",0".repeat(4 - n.0)) }; return Ok(format!("imageStore({t},{c},{})", if kind.contains("<int") || kind.contains("<short") { format!("ivec4({x})") } else { x })) }
            let t = self.tex(a[0], Look::None, dim, false, false)?; let l = if i < a.len() { self.e(a[i])? } else { "0u".into() }; let x = if dim.starts_with("buffer") { format!("texelFetch({t},{c})") } else { format!("texelFetch({t},{c},int({l}))") }; return Ok(if depth { format!("{x}.x") } else { x })
        }
        // looked at through a sampler
        let Base::Look(look) = self.base(a[1], &mut HashSet::new()) else { return Err("an unknown sampler".into()) };
        let t = self.tex(a[0], look, dim, compare, false)?; let mut i = 2; if depth && shape[i] == (1, 32, false) { i += 1 }
        let mut c = vec![(self.e(a[i])?, shape[i].0)]; i += 1; if list { c.push((format!("float({})", self.e(a[i])?), 1)); i += 1 }
        let mut r = None; if compare { r = Some(self.e(a[i])?); i += 1 }
        let d = if grad { let d = (self.e(a[i])?, self.e(a[i + 1])?); i += 2; Some(d) } else { None };
        let (mut off, mut level, mut fl) = (None, false, vec![]); let mut comp = 0; let mut flags = 0;
        while i < a.len() { let s = shape[i]; if s.1 == 1 { flags += 1; if flags == 2 { level = self.int(a[i]) == Some(1) } } else if s.2 { fl.push(a[i]) } else if s.0 > 1 || s.0 == 1 && dim.starts_with("1d") && flags == 1 && off.is_none() { off = Some(a[i]) } else if verb.starts_with("gather") && comp == 0 { comp = self.int(a[i]).unwrap_or(0) + 4 } i += 1 }
        // a constant that was only put together is still one
        let off = match off { Some(mut o) => { while let Some(x) = self.body_ins.get(&o) { if let Op::Same = x.op { o = x.args[0] } else { break } } let none = matches!(&self.v(o)?.kind, Kind::Many(l) if l.iter().all(|i| self.v(*i).is_ok_and(|v| matches!(v.kind, Kind::Int(0) | Kind::Null)))); if none { None } else { Some(o) } } None => None };
        let off = match off { Some(o) if !(matches!(self.v(o)?.kind, Kind::Null | Kind::Undef) || matches!(&self.v(o)?.kind, Kind::Raw(v) if v.iter().all(|x| *x == 0))) => Some(self.vec_of(&[(self.e(o)?, self.shape(self.v(o)?.ty)?.0)], true)), _ => None };
        let (o, oa) = (if off.is_some() { "Offset" } else { "" }, off.map_or(String::new(), |o| format!(",{o}")));
        let full: usize = c.iter().map(|c| c.1).sum(); let cubes = dim == "cube_array" && compare;
        if verb.starts_with("gather") { let c = self.vec_of(&c, false); return Ok(if let Some(r) = r { format!("textureGather{o}({t},{c},{r}{oa})") } else { format!("textureGather{o}({t},{c}{oa}{})", if depth { String::new() } else { format!(",{}", comp.max(4) - 4) }) }) }
        let bare = self.vec_of(&c, false); if let (Some(r), false) = (&r, cubes) { c.push((r.clone(), 1)) } let c = self.vec_of(&c, false); let _ = full;
        let lod = match fl.first() { Some(x) => { let zero = matches!(self.v(*x)?.kind, Kind::Null | Kind::Undef) || matches!(self.v(*x)?.kind, Kind::Real(0)); if zero && !level { None } else { Some(self.e(*x)?) } } None => None };
        let s = if let Some((x, y)) = d { format!("textureGrad{o}({t},{c},{x},{y}{oa})") }
            else if level || self.st != Stage::Fragment { let l = lod.filter(|_| level).unwrap_or("0.".into()); if cubes { format!("texture({t},{bare},{})", r.as_deref().unwrap_or("0.")) } else if compare && (list || dim == "cube") { let z = if dim == "cube" { "vec3(0.)" } else { "vec2(0.)" }; format!("textureGrad{o}({t},{c},{z},{z}{oa})") } else { format!("textureLod{o}({t},{c},{l}{oa})") } }
            else if cubes { format!("texture({t},{bare},{})", r.as_deref().unwrap_or("0.")) }
            else { format!("texture{o}({t},{c}{oa}{})", lod.filter(|_| !(compare && list)).map_or(String::new(), |l| format!(",{l}"))) };
        Ok(if depth && !compare { format!("{s}.x") } else { s })
    }
    /// A function that Metal has built in. What is given back is the sum for it; a line of its own when it gives nothing.
    fn call(&mut self, n: &str, a: &[usize], ret: usize) -> R<String> {
        let none = self.t(ret) == &Ty::Void; let x = |k: usize| a.get(k).map_or(Err("too few".to_string()), |i| self.e(*i)); let ty = |k: usize| a.get(k).and_then(|i| self.v(*i).ok()).map_or(0, |v| v.ty);
        let full = n; let n = if let Some(n) = n.strip_prefix("air.") { n } else if let Some(n) = n.strip_prefix("llvm.") { if n.starts_with("lifetime") || n.starts_with("dbg") || n.starts_with("assume") || n.starts_with("experimental") { return Ok(String::new()) } n } else { return Err(format!("its own function {n}")) };
        if n.contains("_texture_") || n.contains("_depth_") { let s = self.texture(n, a)?; let (k, e) = match self.t(ret) { Ty::Struct(f, _) => self.shape(f[0])?, Ty::Void => return Ok(s + ";"), _ => self.shape(ret)? }; return Ok(if matches!(self.t(e), Ty::Int(_)) && !s.starts_with("uint") { if k == 1 { format!("uint({s})") } else { format!("uvec{k}({s})") } } else { s }) }
        let n = n.strip_prefix("fast_").unwrap_or(n); let mut w = n.split('.'); let op = w.next().unwrap_or(""); let rest: Vec<&str> = w.collect(); let sg = rest.first() == Some(&"s");
        let g = if none || !self.flat(ret) { String::new() } else { self.gl(ret)? }; let many = |f: &str| -> R<String> { Ok(format!("{f}({})", a.iter().map(|i| self.e(*i)).collect::<R<Vec<_>>>()?.join(","))) };
        let isf = a.first().is_some_and(|_| self.shape(ty(0)).is_ok_and(|s| matches!(self.t(s.1), Ty::Float | Ty::Half)));
        let ints = |f: &str| -> R<String> { let l = (0..a.len()).map(|k| if sg { self.signed(ty(k), &x(k)?) } else { x(k) }).collect::<R<Vec<_>>>()?.join(","); self.own(ret, format!("{g}({f}({l}))")) };
        Ok(match op {
            "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" | "asinh" | "acosh" | "atanh" | "exp" | "exp2" | "log" | "log2" | "sqrt" | "floor" | "ceil" | "trunc" | "pow" | "fract" | "mix" | "smoothstep" | "step" | "fwidth" | "isnan" | "isinf" | "length" | "distance" | "normalize" | "cross" | "reflect" => many(op)?,
            "sign" => many("sign")?, "dot" => many("dot")?, "fabs" => many("abs")?, "rsqrt" => many("inversesqrt")?, "atan2" => many("atan")?, "powr" => many("pow")?, "fmin" | "minnum" | "fmin3" => many("min")?, "fmax" | "maxnum" => many("max")?, "rint" | "nearbyint" | "roundeven" => many("roundEven")?, "dfdx" => many("dFdx")?, "dfdy" => many("dFdy")?,
            "fma" | "fmuladd" => format!("({}*{}+{})", x(0)?, x(1)?, x(2)?), "round" => format!("(sign({0})*floor(abs({0})+.5))", x(0)?), "fmod" => format!("({0}-{1}*trunc({0}/{1}))", x(0)?, x(1)?), "saturate" => format!("clamp({},0.,1.)", x(0)?), "exp10" => format!("exp2({}*3.321928094887362)", x(0)?), "log10" => format!("(log2({})*.3010299956639812)", x(0)?), "ldexp" => format!("({}*exp2({}))", x(0)?, if a.len() > 1 { format!("{}({})", g, self.signed(ty(1), &x(1)?)?) } else { "0.".into() }), "copysign" => if g == "float" { format!("({1}<0.?-abs({0}):abs({0}))", x(0)?, x(1)?) } else { format!("(abs({0})*({2}(1.)-2.*{2}(lessThan({1},{2}(0.)))))", x(0)?, x(1)?, g) }, "fdim" => format!("max({}-{},0.)", x(0)?, x(1)?), "powi" => format!("pow({},float({}))", x(0)?, self.signed(ty(1), &x(1)?)?), "isfinite" => format!("(!isinf({0})&&!isnan({0}))", x(0)?), "signbit" => format!("({}<0.)", x(0)?), "fmedian3" => format!("max(min({0},{1}),min(max({0},{1}),{2}))", x(0)?, x(1)?, x(2)?), "fmax3" => format!("max(max({},{}),{})", x(0)?, x(1)?, x(2)?), "sinpi" => format!("sin({}*3.141592653589793)", x(0)?), "cospi" => format!("cos({}*3.141592653589793)", x(0)?),
            "clamp" if isf => many("clamp")?, "clamp" | "min" | "max" if !isf => ints(op)?, "min" | "max" => many(op)?, "abs" => format!("{g}(abs({}))", self.signed(ty(0), &x(0)?)?), "mad" => self.own(ret, format!("({}*{}+{})", x(0)?, x(1)?, x(2)?))?,
            "umin" => self.own(ret, format!("min({},{})", x(0)?, x(1)?))?, "umax" => self.own(ret, format!("max({},{})", x(0)?, x(1)?))?, "smin" | "smax" => self.own(ret, format!("{g}({}({},{}))", &op[1..], self.signed(ty(0), &x(0)?)?, self.signed(ty(1), &x(1)?)?))?,
            "popcount" | "ctpop" => format!("{g}(bitCount({}))", x(0)?), "clz" | "ctlz" => { let (_, e) = self.shape(ty(0))?; format!("{g}({}-1-findMSB({}))", self.bits(e).min(32), x(0)?) } "ctz" | "cttz" => format!("{g}({0}==0u?32:findLSB({0}))", x(0)?), "reverse_bits" | "bitreverse" => format!("bitfieldReverse({})", x(0)?), "rotate" => format!("(({0}<<({1}&31u))|({0}>>((32u-{1})&31u)))", x(0)?, x(1)?), "extract_bits" => if sg { format!("{g}(bitfieldExtract({},int({}),int({})))", self.signed(ty(0), &x(0)?)?, x(1)?, x(2)?) } else { format!("bitfieldExtract({},int({}),int({}))", x(0)?, x(1)?, x(2)?) }, "insert_bits" => format!("bitfieldInsert({},{},int({}),int({}))", x(0)?, x(1)?, x(2)?, x(3)?),
            "any" | "all" => many(op)?,
            "convert" => { let (dk, sk) = (rest.first().copied().unwrap_or("f"), rest.iter().skip(2).find(|k| matches!(**k, "f" | "u" | "s")).copied().unwrap_or("f")); let v = x(0)?; let c = match (dk, sk) { ("f", "f") => 7, ("f", "u") => 5, ("f", _) => 6, ("u", "f") => 3, (_, "f") => 4, (_, "s") => 2, _ => 1 }; let (a, b) = (self.bits(self.shape(ty(0))?.1), self.bits(self.shape(ret)?.1)); let c = if c < 3 && a >= b { if a == b { 7 } else { 0 } } else { c }; let v = if c == 3 { format!("max({v},0.)") } else { v }; self.cast(c, ty(0), ret, &v)? }
            "unpack" | "pack" => { let f = rest.first().copied().unwrap_or(""); let up = op == "unpack"; let v = x(0)?; match f { "unorm4x8" | "snorm4x8" | "unorm2x16" | "snorm2x16" | "half2x16" => { let mut c = f.to_string(); c[..1].make_ascii_uppercase(); let s = format!("{op}{c}({v})"); if up && rest.get(1) == Some(&"srgb") { format!("lin({s})") } else { s } } "unorm565" if up => format!("(vec3(({0}>>11)&31u,({0}>>5)&63u,{0}&31u)/vec3(31.,63.,31.))", v), "unorm10a2" if up => format!("(vec4({0}&1023u,({0}>>10)&1023u,({0}>>20)&1023u,{0}>>30)/vec4(1023.,1023.,1023.,3.))", v), _ => return Err(full.into()) } }
            "discard_fragment" => "discard;".into(), "wg" | "simd" | "atomic_fence" | "atomic" | "mem_flags" => {
                if op == "wg" || op == "atomic_fence" { return Ok(if op == "wg" { "memoryBarrier();barrier();" } else { "memoryBarrier();" }.into()) } if op != "atomic" { return Err(full.into()) }
                let (b, o) = self.p(a[0])?; self.note(&b, true); let at = self.word(&b, &o)?; let v = |k: usize| a.get(k).map_or(Err("too few".to_string()), |i| self.e(*i)); let verb = rest.get(1).copied().unwrap_or(""); let signed = rest.get(2) == Some(&"s");
                match verb { "add" => format!("atomicAdd({at},{})", v(1)?), "sub" => format!("atomicAdd({at},(~{}+1u))", v(1)?), "and" => format!("atomicAnd({at},{})", v(1)?), "or" => format!("atomicOr({at},{})", v(1)?), "xor" => format!("atomicXor({at},{})", v(1)?), "min" if !signed => format!("atomicMin({at},{})", v(1)?), "max" if !signed => format!("atomicMax({at},{})", v(1)?), "xchg" => format!("atomicExchange({at},{})", v(1)?), "load" => at, "store" => format!("{at}={};", v(1)?), _ => return Err(full.into()) }
            }
            _ => return Err(full.into()),
        })
    }
    fn step_out(&mut self, x: &Ins, o: &mut String) -> R<()> {
        let id = x.id; let set = |o: &mut String, s: String| { let _ = writeln!(o, "v{id}={s};"); };
        match &x.op {
            Op::Room(_) => {} Op::Same => if self.flat(x.ty) || matches!(self.t(x.ty), Ty::Ptr(..)) { let s = self.e(x.args[0])?; set(o, s) } else { let mut l = vec![]; self.leaves(x.ty, &mut l); for k in 0..l.len() { let _ = writeln!(o, "v{id}_{k}={};", self.leaf(x.args[0], k)?); } }
            Op::Bin(p) => { let s = self.bin(*p, x.ty, &self.e(x.args[0])?, &self.e(x.args[1])?)?; set(o, s) }
            Op::Neg => { let s = format!("(-{})", self.e(x.args[0])?); set(o, s) }
            Op::Cmp(p) => { let t = self.v(x.args[0])?.ty; let s = self.cmp(*p, t, &self.e(x.args[0])?, &self.e(x.args[1])?)?; set(o, s) }
            Op::Cast(p) => { let t = self.v(x.args[0])?.ty; if matches!(self.t(x.ty), Ty::Ptr(..)) { if let Ok((_, s)) = self.p(x.args[0]) { if num(&s).is_some() { self.known.insert(id, s); } else { set(o, s) } } } else if matches!(self.t(t), Ty::Ptr(..)) { let s = self.p(x.args[0])?.1; set(o, s) } else { let s = self.cast(*p, t, x.ty, &self.e(x.args[0])?)?; set(o, s) } }
            Op::Gep(el) => { let s = self.step(*el, &x.args)?; if num(&s).is_some() { self.known.insert(id, s); } else { set(o, s) } }
            Op::Pick => { let c = self.e(x.args[2])?; let wide = self.shape(self.v(x.args[2])?.ty)?.0 > 1; if matches!(self.t(x.ty), Ty::Ptr(..)) { let (a, b) = (self.p(x.args[0])?, self.p(x.args[1])?); if a.0 != b.0 { return Err("a choice between two places".into()) } set(o, format!("({c}?{}:{})", a.1, b.1)) } else if self.flat(x.ty) { let (a, b) = (self.e(x.args[0])?, self.e(x.args[1])?); set(o, if wide { format!("mix({b},{a},{c})") } else { format!("({c}?{a}:{b})") }) } else { let mut l = vec![]; self.leaves(x.ty, &mut l); for k in 0..l.len() { let _ = writeln!(o, "v{id}_{k}=({c}?{}:{});", self.leaf(x.args[0], k)?, self.leaf(x.args[1], k)?); } } }
            Op::Out => { let s = match self.int(x.args[1]) { Some(k) => format!("{}.{}", self.e(x.args[0])?, ["x", "y", "z", "w"][k as usize & 3]), None => format!("{}[{}]", self.e(x.args[0])?, self.e(x.args[1])?) }; set(o, s) }
            Op::In => { let s = self.e(x.args[0])?; set(o, s); let k = match self.int(x.args[2]) { Some(k) => k.to_string(), None => self.e(x.args[2])? }; let _ = writeln!(o, "v{id}[{k}]={};", self.e(x.args[1])?); }
            Op::Mix => { let (n, _) = self.shape(self.v(x.args[0])?.ty)?; let m = self.v(x.args[2])?; let (k, _) = self.shape(x.ty)?; let at = |j: usize| -> Option<u64> { match &m.kind { Kind::Raw(v) => v.get(j).copied(), Kind::Many(l) => match self.v(*l.get(j)?).ok()?.kind { Kind::Int(x) => Some(x as u64), Kind::Null => Some(0), _ => None }, Kind::Null => Some(0), _ => None } };
                let (a, b) = (self.e(x.args[0])?, self.e(x.args[1])?); let l: Vec<Option<u64>> = (0..k).map(at).collect(); let only = l.iter().flatten().all(|i| (*i as usize) < n); let c = |i: u64| ["x", "y", "z", "w"][i as usize & 3];
                let s = if only && n > 1 { format!("{a}.{}", l.iter().map(|i| c(i.unwrap_or(0))).collect::<String>()) } else { format!("{}({})", self.gl(x.ty)?, l.iter().map(|i| { let i = i.unwrap_or(0) as usize; let (s, i) = if i < n { (&a, i) } else { (&b, i - n) }; if n == 1 { s.clone() } else { format!("{s}.{}", c(i as u64)) } }).collect::<Vec<_>>().join(",")) }; set(o, s) }
            Op::Load => { let (b, off) = self.p(x.args[0])?; self.note(&b, false); if self.flat(x.ty) { let s = self.load(x.ty, &b, &off)?; set(o, s) } else if matches!(self.t(x.ty), Ty::Ptr(..)) { return Err("a pointer kept in memory".into()) } else { let mut l = vec![]; self.spread(x.ty, 0, &mut l); for (k, (t, at)) in l.into_iter().enumerate() { let _ = writeln!(o, "v{id}_{k}={};", self.load(t, &b, &plus(&off, at))?); } } }
            Op::Store => { let (b, off) = self.p(x.args[0])?; self.note(&b, true); let t = self.v(x.args[1])?.ty; if self.flat(t) { let mut s = self.e(x.args[1])?; if self.shape(t)?.0 > 1 && !s.starts_with('v') { s = format!("({s})") } let s = self.store(t, &b, &off, &s)?; let _ = writeln!(o, "{s}"); } else { let mut l = vec![]; self.spread(t, 0, &mut l); for (k, (t, at)) in l.into_iter().enumerate() { let s = self.store(t, &b, &plus(&off, at), &self.leaf(x.args[1], k)?)?; let _ = writeln!(o, "{s}"); } } }
            Op::FieldOut(p) => { let (at, t) = self.leaf_at(self.v(x.args[0])?.ty, p)?; if self.flat(t) { let s = self.leaf(x.args[0], at)?; set(o, s) } else { let mut l = vec![]; self.leaves(t, &mut l); for k in 0..l.len() { let _ = writeln!(o, "v{id}_{k}={};", self.leaf(x.args[0], at + k)?); } } }
            Op::FieldIn(p) => { let (at, t) = self.leaf_at(x.ty, p)?; let (mut l, mut n) = (vec![], vec![]); self.leaves(x.ty, &mut l); self.leaves(t, &mut n); for k in 0..l.len() { let inner = k >= at && k < at + n.len(); if !inner && matches!(self.v(x.args[0])?.kind, Kind::Undef) { continue } let _ = writeln!(o, "v{id}_{k}={};", if inner { self.leaf(x.args[1], k - at)? } else { self.leaf(x.args[0], k)? }); } }
            Op::Call(f) => { let n = self.v(*f)?.name.clone();
                if n.starts_with("llvm.memcpy") || n.starts_with("llvm.memmove") { let ((a, ao), (b, bo)) = (self.p(x.args[0])?, self.p(x.args[1])?); self.note(&a, true); self.note(&b, false); let k = self.int(x.args[2]).ok_or("a copy of unknown size")?; for i in 0..k.div_ceil(4) { let _ = writeln!(o, "{}={};", self.word(&a, &plus(&ao, i * 4))?, self.word(&b, &plus(&bo, i * 4))?); } return Ok(()) }
                if n.starts_with("llvm.memset") { let (a, ao) = self.p(x.args[0])?; self.note(&a, true); let (k, v) = (self.int(x.args[2]).ok_or("a fill of unknown size")?, self.int(x.args[1]).unwrap_or(0) as u32 & 255); for i in 0..k.div_ceil(4) { let _ = writeln!(o, "{}={}u;", self.word(&a, &plus(&ao, i * 4))?, v * 0x0101_0101); } return Ok(()) }
                if n.starts_with("air.sincos") || n.starts_with("air.fast_sincos") { let s = self.e(x.args[0])?; let (b, off) = self.p(x.args[1])?; set(o, format!("sin({s})")); let s = self.store(x.ty, &b, &off, &format!("cos({s})"))?; let _ = writeln!(o, "{s}"); return Ok(()) }
                if !n.starts_with("air.") && !n.starts_with("llvm.") && self.m.bodies.iter().any(|b| b.fun == *f) { if x.args.iter().any(|a| self.v(*a).is_ok_and(|v| !self.flat(v.ty))) || !(self.flat(x.ty) || self.t(x.ty) == &Ty::Void) { return Err(format!("its own function {n}")) } self.funs.insert(*f); let l = x.args.iter().map(|a| self.e(*a)).collect::<R<Vec<_>>>()?.join(","); if self.flat(x.ty) { set(o, format!("fn{f}({l})")) } else { let _ = writeln!(o, "fn{f}({l});"); } return Ok(()) }
                let s = self.call(&n, &x.args, x.ty)?; if self.t(x.ty) == &Ty::Void { let _ = writeln!(o, "{s}{}", if s.ends_with(';') || s.is_empty() { "" } else { ";" }); } else if self.flat(x.ty) { set(o, s) } else { let _ = writeln!(o, "v{id}_0={s};"); let mut l = vec![]; self.leaves(x.ty, &mut l); for k in 1..l.len() { let _ = writeln!(o, "v{id}_{k}=1u;"); } } }
            Op::Atomic(k) => { let (b, off) = self.p(x.args[0])?; self.note(&b, true); let (w, v) = (self.word(&b, &off)?, self.e(x.args[1])?); let s = match k { 0 => format!("atomicExchange({w},{v})"), 1 => format!("atomicAdd({w},{v})"), 2 => format!("atomicAdd({w},(~{v}+1u))"), 3 => format!("atomicAnd({w},{v})"), 5 => format!("atomicOr({w},{v})"), 6 => format!("atomicXor({w},{v})"), 9 => format!("atomicMax({w},{v})"), 10 => format!("atomicMin({w},{v})"), _ => return Err("an atomic step".into()) }; set(o, s) }
            Op::Ret => { if let Some(a) = x.args.first() { let t = self.v(*a)?.ty; let mut l = vec![]; self.leaves(t, &mut l); let to: Vec<String> = self.outs.iter().flatten().cloned().collect(); for (k, n) in to.iter().enumerate().take(l.len()) { if n.is_empty() { continue } let v = self.leaf(*a, k)?; let _ = writeln!(o, "{};", n.replace('$', &v)); } } if self.b.blocks.len() > 1 && !(self.sub && !x.args.is_empty()) { o.push_str("return;\n") } }
            Op::Dead => if !self.sub { o.push_str("return;\n") } Op::Phi(_) | Op::Br | Op::Switch(_) => {}
        }
        Ok(())
    }
    fn spread(&self, t: usize, at: u64, o: &mut Vec<(usize, u64)>) { match self.t(t) { Ty::Struct(f, _) => { let off = self.fields(t).0; f.iter().zip(off).for_each(|(f, a)| self.spread(*f, at + a, o)) } Ty::Arr(n, e) => { let s = self.size(*e).next_multiple_of(self.align(*e)); (0..*n as u64).for_each(|k| self.spread(*e, at + k * s, o)) } _ => o.push((t, at)) } }

    // ---- the order of things
    /// What changes on the way from one block to the next.
    fn hop(&self, from: usize, to: usize) -> R<String> {
        let (mut a, mut b) = (String::new(), String::new()); let phis: Vec<&Ins> = self.b.blocks[to].iter().filter(|x| matches!(x.op, Op::Phi(_))).collect();
        for x in &phis { let Op::Phi(l) = &x.op else { continue }; let Some((v, _)) = l.iter().find(|p| p.1 == from) else { continue }; let many = phis.len() > 1;
            if matches!(self.v(*v)?.kind, Kind::Undef) { continue }
            let ptr = matches!(self.t(x.ty), Ty::Ptr(..)); if ptr && matches!(self.base(x.id, &mut HashSet::new()), Base::Tex(..) | Base::Look(_) | Base::None) { continue }
            let names: Vec<(String, String)> = if ptr { vec![(format!("v{}", x.id), self.p(*v)?.1)] } else if self.flat(x.ty) { vec![(format!("v{}", x.id), self.e(*v)?)] } else { let mut l = vec![]; self.leaves(x.ty, &mut l); (0..l.len()).map(|k| Ok((format!("v{}_{k}", x.id), self.leaf(*v, k)?))).collect::<R<_>>()? };
            for (n, e) in names { if many { let _ = write!(a, "q{n}={e};"); let _ = write!(b, "{n}=q{n};"); } else { let _ = write!(a, "{n}={e};"); } } }
        Ok(a + &b)
    }
    fn block(&mut self, k: usize, o: &mut String) -> R<()> {
        let b = self.b; for x in &b.blocks[k] { self.step_out(x, o)? }
        let Some(x) = b.blocks[k].last() else { return Ok(()) };
        match &x.op {
            Op::Br if x.args.is_empty() => { let _ = writeln!(o, "{}bb={};", self.hop(k, x.to[0])?, x.to[0]); }
            Op::Br => { let (c, a, b) = (self.e(x.args[0])?, self.hop(k, x.to[0])?, self.hop(k, x.to[1])?); let _ = if a.is_empty() && b.is_empty() { writeln!(o, "bb={c}?{}:{};", x.to[0], x.to[1]) } else { writeln!(o, "if({c}){{{a}bb={};}}else{{{b}bb={};}}", x.to[0], x.to[1]) }; }
            Op::Switch(l) => { let e = self.e(x.args[0])?; let t = self.v(x.args[0])?.ty; for (n, to) in l { let _ = write!(o, "if({e}=={}){{{}bb={to};}}else ", self.constant(t, &Kind::Int(*n))?, self.hop(k, *to)?); } let _ = writeln!(o, "{{{}bb={};}}", self.hop(k, x.to[0])?, x.to[0]); }
            _ => {}
        }
        Ok(())
    }
    fn next(&self, k: usize) -> &'a [usize] { self.b.blocks[k].last().map_or(&[], |x| &x.to) }
    fn whole(&mut self) -> R<String> {
        self.rooms(); let n = self.b.blocks.len(); let mut o = String::new();
        if n == 1 { self.block(0, &mut o)?; return Ok(o) }
        let order = self.order(); let mut at = vec![usize::MAX; n]; for (i, b) in order.iter().enumerate() { at[*b] = i }
        // a loop is what can come back to its first block
        let mut before = vec![vec![]; n]; for b in &order { for t in self.next(*b) { before[*t].push(*b) } }
        let mut loops: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for b in &order { for t in self.next(*b) { if at[*t] <= at[*b] { let l = loops.entry(*t).or_default(); l.insert(*t); let mut w = vec![*b]; while let Some(x) = w.pop() { if at[x] < at[*t] { return Err("a loop with two ways in".into()) } if l.insert(x) { w.extend(before[x].iter().copied()) } } } } }
        o.push_str("int bb=0;\n"); let all = order.clone(); self.part(&all, None, &loops, &mut o)?; Ok(o)
    }
    fn part(&mut self, l: &[usize], me: Option<usize>, loops: &BTreeMap<usize, BTreeSet<usize>>, o: &mut String) -> R<()> {
        // where things can stand now; with only one left there is nothing to ask
        let mut may: BTreeSet<usize> = [l[0]].into(); let mut i = 0;
        while i < l.len() {
            let b = l[i]; let sure = may.len() == 1 && may.contains(&b); may.remove(&b);
            if let (Some(s), true) = (loops.get(&b), me != Some(b)) {
                let inner: Vec<usize> = l[i..].iter().copied().filter(|x| s.contains(x)).collect(); for x in &inner { may.extend(self.next(*x).iter().copied().filter(|t| !s.contains(t))) }
                let _ = writeln!(o, "while(bb=={b}){{"); self.part(&inner, Some(b), loops, o)?; o.push_str("}\n");
                let rest: Vec<usize> = l[i..].iter().copied().filter(|x| !s.contains(x)).collect(); if rest.is_empty() { return Ok(()) }
                // what comes after the loop goes on with what is still possible
                return self.after(&rest, may, me, loops, o)
            }
            may.extend(self.next(b)); let mut t = String::new(); self.block(b, &mut t)?; if sure { o.push_str(&t) } else { let _ = write!(o, "if(bb=={b}){{\n{t}}}\n"); } i += 1;
        }
        Ok(())
    }
    fn after(&mut self, l: &[usize], mut may: BTreeSet<usize>, me: Option<usize>, loops: &BTreeMap<usize, BTreeSet<usize>>, o: &mut String) -> R<()> {
        let mut i = 0; while i < l.len() { let b = l[i]; let sure = may.len() == 1 && may.contains(&b); may.remove(&b);
            if let (Some(s), true) = (loops.get(&b), me != Some(b)) { let inner: Vec<usize> = l[i..].iter().copied().filter(|x| s.contains(x)).collect(); for x in &inner { may.extend(self.next(*x).iter().copied().filter(|t| !s.contains(t))) } let _ = writeln!(o, "while(bb=={b}){{"); self.part(&inner, Some(b), loops, o)?; o.push_str("}\n"); let rest: Vec<usize> = l[i..].iter().copied().filter(|x| !s.contains(x)).collect(); if rest.is_empty() { return Ok(()) } return self.after(&rest, may, me, loops, o) }
            may.extend(self.next(b)); let mut t = String::new(); self.block(b, &mut t)?; if sure { o.push_str(&t) } else { let _ = write!(o, "if(bb=={b}){{\n{t}}}\n"); } i += 1 }
        Ok(())
    }
    fn words(&self, t: usize, k: &Kind, at: u64, o: &mut Vec<u32>) {
        let mut put = |at: u64, n: u32, x: u64| { let i = at as usize / 4; if o.len() <= i + 1 { o.resize(i + 2, 0) } if n >= 32 { o[i] = x as u32; if n == 64 { o[i + 1] = (x >> 32) as u32 } } else { o[i] |= ((x & ((1 << n) - 1)) as u32) << (at % 4 * 8) } };
        match k { Kind::Int(x) => put(at, self.bits(t), *x as u64), Kind::Real(x) => put(at, self.bits(t), *x),
            Kind::Raw(v) => { let e = match self.t(t) { Ty::Arr(_, e) | Ty::Vec(_, e) => *e, _ => t }; let s = self.size(e); for (i, x) in v.iter().enumerate() { put(at + i as u64 * s, self.bits(e), *x) } }
            Kind::Many(l) => { let f = self.fields(t).0; let s = match self.t(t) { Ty::Arr(_, e) | Ty::Vec(_, e) => self.size(*e).next_multiple_of(self.align(*e)), _ => 0 }; for (i, v) in l.iter().enumerate() { if let Some(v) = self.m.values.get(*v) { self.words(v.ty, &v.kind, at + f.get(i).copied().unwrap_or(i as u64 * s), o) } } } _ => {} }
    }
    /// Every value gets a name before the sums begin.
    fn declare(&self, t: &mut String) -> R<()> {
    for x in self.b.blocks.iter().flatten().filter(|x| x.id != usize::MAX) { let id = x.id; let twice = matches!(x.op, Op::Phi(_));
        let mut say = |g: &str, n: String| { let _ = if twice { writeln!(t, "{g} {n},q{n};") } else { writeln!(t, "{g} {n};") }; };
        if let (Op::Room(_), Some(l)) = (&x.op, self.split.get(&id)) { for (k, l) in l.iter().enumerate() { let g = self.gl(l.0)?; let _ = writeln!(t, "{g} m{id}_{k};"); } } else if let Op::Room(el) = x.op { let _ = writeln!(t, "uint m{id}[{}];", (self.size(el) as usize).div_ceil(4).max(1)); } else if let Some(Ty::Ptr(..)) = self.m.types.get(x.ty) { say("uint", format!("v{id}")) } else if self.flat(x.ty) { say(&self.gl(x.ty)?, format!("v{id}")) } else { let mut l = vec![]; self.leaves(x.ty, &mut l); for (k, l) in l.into_iter().enumerate() { say(&self.gl(l)?, format!("v{id}_{k}")) } } }
        Ok(())
    }
    fn text(&self, i: Option<usize>) -> &'a str { text(self.m, i) }
    fn number(&self, i: Option<usize>) -> Option<u64> { number(self.m, i) }
    fn nodes(&self, i: Option<usize>) -> Vec<&'a [Option<usize>]> { match i.and_then(|i| self.m.metas.get(i)) { Some(Meta::Node(l)) => l.iter().map(|i| match i.and_then(|i| self.m.metas.get(i)) { Some(Meta::Node(l)) => &l[..], _ => &[] }).collect(), _ => vec![] } }
}
fn text(m: &Module, i: Option<usize>) -> &str { match i.and_then(|i| m.metas.get(i)) { Some(Meta::Text(t)) => t, _ => "" } }
fn number(m: &Module, i: Option<usize>) -> Option<u64> { match m.metas.get(i?)? { Meta::Value(v) => match m.values.get(*v)?.kind { Kind::Int(x) => Some(x as u64), Kind::Null => Some(0), _ => None }, _ => None } }
/// The numbers an app gives to a library before it is used, by name.
pub type Given = HashMap<String, u64>;
/// Translates the one function in a module.
pub fn shader(m: &Module, given: &Given) -> R<Shader> {
    let (st, node) = [("air.vertex", Stage::Vertex), ("air.fragment", Stage::Fragment), ("air.kernel", Stage::Kernel)].into_iter().find_map(|(n, s)| m.named.get(n).and_then(|l| l.first()).map(|l| (s, *l))).ok_or("no function to start with")?;
    let pre = match st { Stage::Vertex => 'v', Stage::Fragment => 'f', _ => 'k' };
    let Some(Meta::Node(top)) = m.metas.get(node) else { return Err("no list of what goes in and out".into()) };
    let Some(Meta::Value(f)) = top.first().copied().flatten().and_then(|i| m.metas.get(i)) else { return Err("no function".into()) };
    let b = m.bodies.iter().find(|b| b.fun == *f).ok_or("no body")?;
    let whole = crate::bits::joined(m, b); let b = whole.as_ref().unwrap_or(b);
    let mut w = W { m, b, st, pre, args: vec![], bufs: BTreeMap::new(), texs: BTreeMap::new(), cons: BTreeSet::new(), kinds: HashMap::new(), out: String::new(), outs: vec![], body_ins: b.blocks.iter().flatten().filter(|x| x.id != usize::MAX).map(|x| (x.id, x)).collect(), fixed: HashMap::new(), known: HashMap::new(), funs: BTreeSet::new(), sub: false, split: HashMap::new() };
    for (i, v) in m.values.iter().enumerate() { if let (Kind::Var { .. }, Some(x)) = (&v.kind, given.get(&v.name)) { w.fixed.insert(i, *x); } }
    for x in b.blocks.iter().flatten() { if let Op::Load = x.op { if let Some(k) = w.fixed.get(&x.args[0]).copied() { w.fixed.insert(x.id, k); } } }
    let mut s = Shader { size: [1; 3], ..Default::default() };
    // ---- what comes in
    let n_args = b.more.iter().filter(|v| matches!(v.kind, Kind::Arg(_))).count(); w.args = vec![(String::new(), Base::None); n_args];
    for l in w.nodes(top.get(2).copied().flatten()) {
        let Some(i) = number(m, l.first().copied().flatten()).map(|i| i as usize).filter(|i| *i < n_args) else { continue }; let role = text(m, l.get(1).copied().flatten()); let has = |t: &str| l.iter().position(|x| text(m, *x) == t); let after = |t: &str, k: usize| has(t).and_then(|p| l.get(p + k).copied().flatten());
        let ty = b.more[i].ty; let slot = after("air.location_index", 1).and_then(|x| number(m, Some(x))).unwrap_or(0) as u32; let kind = after("air.arg_type_name", 1).map_or("", |x| text(m, Some(x))).to_string();
        let fit = |w: &W, v: &str| -> R<String> { let (n, _) = w.shape(ty)?; Ok(if n == 3 { v.into() } else { format!("{}({v}{})", w.gl(ty)?, if n == 1 { ".x" } else { ".xy" }) }) };
        w.args[i] = match role {
            "air.vertex_input" => { let g = w.gl(ty)?; let _ = writeln!(w.out, "layout(location={slot}) in {g} vi{slot};"); s.ins.push(slot); (format!("vi{slot}"), Base::None) }
            "air.fragment_input" => { let n = l.iter().map(|x| text(m, *x)).find(|t| t.starts_with("generated(") || t.starts_with("user(")).unwrap_or(""); let g = w.gl(ty)?; let flat = has("air.flat").is_some() || !g.starts_with("vec") && g != "float"; let _ = writeln!(w.out, "{}in {} {};", if flat { "flat " } else if has("air.no_perspective").is_some() { "noperspective " } else if has("air.centroid").is_some() { "centroid " } else if has("air.sample").is_some() { "sample " } else { "" }, g.replace("bool", "uint"), clean(n)); s.takes.push((g.replace("bool", "uint"), clean(n))); (clean(n), Base::None) }
            "air.buffer" => (String::new(), if matches!(m.types.get(ty), Some(Ty::Ptr(..))) { let sh = m.types.get(ty).is_some_and(|t| matches!(t, Ty::Ptr(_, 3))); if sh { return Err("memory shared in a group, given by the app".into()) } w.bufs.entry(slot).or_default(); Base::Buf(slot) } else { Base::None }),
            "air.texture" => { w.kinds.insert(i, kind); if number(m, after("air.location_index", 2)).unwrap_or(1) > 1 { return Err("a list of textures".into()) } (String::new(), Base::Tex(slot, i)) }
            "air.sampler" => (String::new(), Base::Look(Look::Slot(slot))),
            "air.position" => ("gl_FragCoord".into(), Base::None), "air.front_facing" => ("gl_FrontFacing".into(), Base::None), "air.point_coord" => ("gl_PointCoord".into(), Base::None), "air.sample_id" => ("uint(gl_SampleID)".into(), Base::None), "air.primitive_id" => ("uint(gl_PrimitiveID)".into(), Base::None), "air.sample_mask_in" => ("uint(gl_SampleMaskIn[0])".into(), Base::None),
            "air.vertex_id" => ("uint(gl_VertexID)".into(), Base::None), "air.instance_id" => ("uint(gl_InstanceID+gl_BaseInstanceARB)".into(), Base::None), "air.base_vertex" => ("uint(gl_BaseVertexARB)".into(), Base::None), "air.base_instance" => ("uint(gl_BaseInstanceARB)".into(), Base::None),
            "air.thread_position_in_grid" => (fit(&w, "gl_GlobalInvocationID")?, Base::None), "air.thread_position_in_threadgroup" => (fit(&w, "gl_LocalInvocationID")?, Base::None), "air.threadgroup_position_in_grid" => (fit(&w, "gl_WorkGroupID")?, Base::None), "air.threads_per_threadgroup" | "air.dispatch_threads_per_threadgroup" => (fit(&w, "gl_WorkGroupSize")?, Base::None), "air.threadgroups_per_grid" => (fit(&w, "gl_NumWorkGroups")?, Base::None), "air.threads_per_grid" => (fit(&w, "(gl_NumWorkGroups*gl_WorkGroupSize)")?, Base::None), "air.thread_index_in_threadgroup" => ("gl_LocalInvocationIndex".into(), Base::None),
            r => (format!("?{r}"), Base::None), // told only if it is used
        };
    }
    // ---- what goes out
    let ret = match m.types.get(m.values[*f].ty) { Some(Ty::Ptr(t, _)) if *t != usize::MAX => *t, _ => m.values[*f].ty }; let ret = match m.types.get(ret) { Some(Ty::Func(r, _)) => *r, _ => 0 };
    let fields: Vec<usize> = match m.types.get(ret) { Some(Ty::Struct(f, _)) => f.clone(), Some(Ty::Void) => vec![], _ => vec![ret] };
    for (l, t) in w.nodes(top.get(1).copied().flatten()).into_iter().zip(fields) {
        let role = w.text(l.first().copied().flatten()); let mut parts = vec![]; w.leaves(t, &mut parts);
        let o = match role {
            "air.position" => vec!["gl_Position=$".to_string()], "air.point_size" => vec!["gl_PointSize=$".into()], "air.clip_distance" => (0..parts.len()).map(|k| format!("gl_ClipDistance[{k}]=$")).collect(), "air.render_target_array_index" => vec!["gl_Layer=int($)".into()], "air.viewport_array_index" => vec!["gl_ViewportIndex=int($)".into()],
            "air.vertex_output" => { let n = clean(w.text(l.get(1).copied().flatten())); let g = w.gl(t)?; let _ = writeln!(w.out, "{}out {} {n};", if g.contains("uint") || g.contains("uvec") || g == "bool" { "flat " } else { "" }, g.replace("bool", "uint")); s.gives.push(n.clone()); vec![format!("{n}=$")] }
            "air.render_target" => { let k = w.number(l.get(1).copied().flatten()).unwrap_or(0) as u32; let (n, e) = w.shape(t)?; let kind = l.iter().position(|x| w.text(*x) == "air.arg_type_name").map_or("", |p| w.text(l.get(p + 1).copied().flatten())); let signed = kind.starts_with("int") || kind.starts_with("short"); let g = if matches!(m.types.get(e), Some(Ty::Int(_))) { if signed { "ivec4" } else { "uvec4" } } else { "vec4" }; let _ = writeln!(w.out, "layout(location={k}) out {g} fo{k};"); s.outs.push(k); vec![if n == 4 { format!("fo{k}={g}($)") } else { format!("fo{k}={g}($,{})", ["0,0,1", "0,1", "1"][n - 1]) }] }
            "air.depth" => vec!["gl_FragDepth=$".into()], "air.sample_mask" => vec!["gl_SampleMask[0]=int($)".into()],
            _ => vec![String::new(); parts.len()],
        };
        w.outs.push(o)
    }
    let body = w.whole()?;
    // ---- the shader's own functions, each after the ones it needs
    let (mut done, mut todo, mut own) = (BTreeSet::new(), w.funs.iter().copied().collect::<Vec<_>>(), String::new());
    while let Some(f) = todo.pop() { if !done.insert(f) { continue } let Some(b) = m.bodies.iter().find(|b| b.fun == f) else { continue }; let whole = crate::bits::joined(m, b); let b = whole.as_ref().unwrap_or(b);
        let mut k = W { m, b, st, pre, args: vec![], bufs: BTreeMap::new(), texs: BTreeMap::new(), cons: BTreeSet::new(), kinds: HashMap::new(), out: String::new(), outs: vec![vec!["return $".into()]], body_ins: b.blocks.iter().flatten().filter(|x| x.id != usize::MAX).map(|x| (x.id, x)).collect(), fixed: HashMap::new(), known: HashMap::new(), funs: BTreeSet::new(), sub: true, split: HashMap::new() };
        let ps: Vec<usize> = b.more.iter().filter(|v| matches!(v.kind, Kind::Arg(_))).map(|v| v.ty).collect(); k.args = (0..ps.len()).map(|i| (format!("p{i}"), Base::None)).collect(); let text = k.whole()?;
        let ty = match m.types.get(m.values[f].ty) { Some(Ty::Ptr(t, _)) if *t != usize::MAX => *t, _ => m.values[f].ty }; let Some(Ty::Func(r, _)) = m.types.get(ty) else { continue }; let g = if m.types.get(*r) == Some(&Ty::Void) { "void".to_string() } else { k.gl(*r)? };
        let mut d = String::new(); k.declare(&mut d)?; let l = ps.iter().enumerate().map(|(i, t)| k.gl(*t).map(|g| format!("{g} p{i}"))).collect::<R<Vec<_>>>()?.join(",");
        own = format!("{g} fn{f}({l}){{\n{d}{text}{}}}\n{own}", if g == "void" { String::new() } else { format!("return {g}(0);\n") }); w.cons.extend(k.cons); todo.extend(k.funs) }
    // ---- put together
    let mut t = String::from("#version 450\n"); if st == Stage::Vertex { t += "#extension GL_ARB_shader_draw_parameters : enable\n" } if body.contains("gl_Layer") || body.contains("gl_ViewportIndex") { t += "#extension GL_ARB_shader_viewport_layer_array : enable\n#extension GL_AMD_vertex_shader_layer : enable\n" } if st == Stage::Kernel { let _ = writeln!(t, "layout({GROUP}) in;"); } t += &w.out;
    if body.contains("lin(") { t += "vec4 lin(vec4 c){return vec4(mix(c.rgb/12.92,pow((c.rgb+.055)/1.055,vec3(2.4)),greaterThan(c.rgb,vec3(.04045))),c.a);}\n" }
    for (n, wr) in &w.bufs { let _ = writeln!(t, "layout(std430) {}buffer {pre}B{n} {{ uint w[]; }} {pre}b{n};\nuniform uint {pre}a{n};", if *wr { "" } else { "readonly " }); s.bufs.push(Buf { slot: *n, name: format!("{pre}B{n}"), written: *wr }) }
    for (d, x) in w.texs.values() { t += d; s.texs.push(x.clone()) }
    for i in &w.cons { if w.fixed.contains_key(i) { continue } let v = &m.values[*i]; let Kind::Var { init, el, .. } = v.kind else { continue }; let mut l = vec![]; if let Some(x) = init.checked_sub(1).and_then(|i| m.values.get(i)) { w.words(x.ty, &x.kind, 0, &mut l) } else { return Err(format!("the app has to say what {} is", v.name)) } l.resize((w.size(el) as usize).div_ceil(4).max(1), 0); let _ = writeln!(t, "const uint g{i}[{0}]=uint[{0}]({1});", l.len(), l.iter().map(|x| format!("{x}u")).collect::<Vec<_>>().join(",")); }
    for (i, v) in m.values.iter().enumerate() { if let Kind::Var { space: 3, el, .. } = v.kind { let _ = writeln!(t, "shared uint s{i}[{}];", (w.size(el) as usize).div_ceil(4).max(1)); } }
    t += &own; t += "void main(){\n";
    w.declare(&mut t)?;
    t += &body; t += "}\n"; s.text = t; Ok(s)
}
#[cfg(test)] mod tests { use super::*;
    /// SS_METALLIB names a file with libraries in it to translate, SS_SHADES a folder for what comes out.
    #[test] fn a_library() {
        let Ok(p) = std::env::var("SS_METALLIB") else { return }; let d = std::fs::read(p).unwrap(); let quiet = std::env::var("SS_QUIET").is_ok(); let most = std::env::var("SS_MOST").ok().and_then(|n| n.parse().ok()).unwrap_or(usize::MAX); let (mut ok, mut why) = (0, std::collections::BTreeMap::<String, (usize, String)>::new()); let mut at = 0; let mut n = 0;
        while let Some(k) = d[at..].windows(4).position(|w| w == b"MTLB") { at += k; let size = d.get(at + 16..at + 24).map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap()) as usize); let Some(l) = d.get(at..at + size).filter(|_| size > 88) else { at += 4; continue };
            for e in crate::bits::library(l).unwrap_or_default() { n += 1; let r = std::panic::catch_unwind(|| crate::bits::read(&e.code).ok_or("can't be read".to_string()).and_then(|m| shader(&m, &Given::new()))).unwrap_or(Err("fell over".into())); match r { Ok(s) => { ok += 1; if !quiet { println!("{} ok, {} bytes, {:?} {:?}", e.name, s.text.len(), s.bufs.iter().map(|b| b.slot).collect::<Vec<_>>(), s.texs.iter().map(|b| (b.slot, b.look)).collect::<Vec<_>>()); } if let Ok(d) = std::env::var("SS_SHADES") { let _ = std::fs::write(format!("{d}/{n}.{}.{}", &e.name.chars().take(60).collect::<String>(), if e.kind == 0 { "vert" } else if e.kind == 1 { "frag" } else { "comp" }), s.text); } } Err(x) => { let w = why.entry(x.chars().take(90).collect()).or_default(); w.0 += 1; w.1 = format!("{n}.{}", e.name); } } }
            at += size; if n >= most { break } }
        println!("== {ok} of {n}"); let mut l: Vec<_> = why.into_iter().collect(); l.sort_by_key(|x| std::cmp::Reverse(x.1.0)); for (w, (k, e)) in l { println!("{k} BAD {w}  ({e})") }
    }
    #[test] fn halves() { assert_eq!([half(0x3c00), half(0xc000), half(0x3800), half(1)], [1., -2., 0.5, 2f32.powi(-24)]) }
    /// SS_BC names one shader.
    #[test] fn one() { let Ok(p) = std::env::var("SS_BC") else { return }; let m = crate::bits::read(&std::fs::read(p).unwrap()).expect("can't be read"); println!("{}", shader(&m, &Given::new()).map_or_else(|e| e, |s| s.text)) }
}
