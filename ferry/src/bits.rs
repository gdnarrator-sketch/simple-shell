//! Reads the compact form that compilers keep programs in. Metal's shaders come as such files.
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)] pub enum Ty { Void, Half, Float, Int(u32), Ptr(usize, u32), Vec(usize, usize), Arr(usize, usize), Struct(Vec<usize>, bool), Func(usize, Vec<usize>), Other }
#[derive(Clone, Debug)] pub enum Kind { Var { init: usize, space: u32, el: usize }, Fun { proto: bool }, Null, Undef, Int(i64), Real(u64), Many(Vec<usize>), Raw(Vec<u64>), Gep(usize, Vec<usize>), Cast(usize), Arg(usize), Ins }
#[derive(Clone, Debug)] pub struct Value { pub ty: usize, pub kind: Kind, pub name: String }
#[derive(Clone, Debug, PartialEq)] pub enum Op { Bin(u64), Cast(u64), Gep(usize), Pick, Out, In, Mix, Cmp(u64), Ret, Br, Switch(Vec<(i64, usize)>), Dead, Phi(Vec<(usize, usize)>), Room(usize), Load, Store, FieldOut(Vec<usize>), FieldIn(Vec<usize>), Call(usize), Neg, Same, Atomic(u64) }
#[derive(Clone, Debug)] pub struct Ins { pub op: Op, pub ty: usize, pub args: Vec<usize>, pub to: Vec<usize>, pub id: usize }
#[derive(Clone, Debug)] pub enum Meta { Text(String), Value(usize), Node(Vec<Option<usize>>), None }
#[derive(Clone, Default, Debug)] pub struct Body { pub fun: usize, pub first: usize, pub blocks: Vec<Vec<Ins>>, pub more: Vec<Value> }
#[derive(Default, Debug)] pub struct Module { pub types: Vec<Ty>, pub values: Vec<Value>, pub metas: Vec<Meta>, pub named: HashMap<String, Vec<usize>>, pub bodies: Vec<Body> }

#[derive(Clone, Debug)] enum Ab { Lit(u64), Fixed(u32), Vbr(u32), Array, Char, Blob }
#[derive(Clone)] struct Rd<'a> { d: &'a [u8], at: usize }
type R<T> = Option<T>;
/// Older files name values in their lists directly; these get a place of their own in the end.
const VALUE: usize = 1 << 40;
impl Rd<'_> {
    fn fixed(&mut self, n: u32) -> R<u64> { let mut v = 0u64; for i in 0..n as usize { let p = self.at + i; v |= ((self.d.get(p / 8)? >> (p % 8) & 1) as u64) << i } self.at += n as usize; Some(v) }
    fn vbr(&mut self, n: u32) -> R<u64> { let (mut v, mut s) = (0u64, 0); loop { let x = self.fixed(n)?; let top = 1 << (n - 1); if s < 64 { v |= (x & (top - 1)) << s } s += n - 1; if x & top == 0 { return Some(v) } if s > 70 { return None } } }
    fn word(&mut self) { self.at = self.at.next_multiple_of(32) }
}
struct Rec { code: u64, v: Vec<u64>, blob: Vec<u8> }
enum Item { Block(u64, u32, usize), End, Rec(Rec) }
#[derive(Default)] struct Info(HashMap<u64, Vec<Vec<Ab>>>);
struct Cur<'a> { r: Rd<'a>, w: u32, abs: Vec<Vec<Ab>> }
impl Cur<'_> {
    fn define(&mut self) -> R<Vec<Ab>> { let n = self.r.vbr(5)?; let mut l = vec![]; let mut i = 0; while i < n { i += 1; if self.r.fixed(1)? == 1 { l.push(Ab::Lit(self.r.vbr(8)?)) } else { l.push(match self.r.fixed(3)? { 1 => Ab::Fixed(self.r.vbr(5)? as u32), 2 => Ab::Vbr(self.r.vbr(5)? as u32), 3 => Ab::Array, 4 => Ab::Char, 5 => Ab::Blob, _ => return None }) } } Some(l) }
    fn one(&mut self, a: &Ab) -> R<u64> { Some(match a { Ab::Lit(v) => *v, Ab::Fixed(0) | Ab::Vbr(0) => 0, Ab::Fixed(n) => self.r.fixed(*n)?, Ab::Vbr(n) => self.r.vbr(*n)?, Ab::Char => b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._"[self.r.fixed(6)? as usize] as u64, _ => return None }) }
    fn next(&mut self) -> R<Item> { loop {
        let id = self.r.fixed(self.w)?;
        return Some(match id {
            0 => { self.r.word(); Item::End }
            1 => { let b = self.r.vbr(8)?; let w = self.r.vbr(4)? as u32; self.r.word(); let n = self.r.fixed(32)? as usize; Item::Block(b, w, n) }
            2 => { let a = self.define()?; self.abs.push(a); continue }
            3 => { let code = self.r.vbr(6)?; let n = self.r.vbr(6)?; let mut v = Vec::with_capacity((n as usize).min(4096)); for _ in 0..n { v.push(self.r.vbr(6)?) } Item::Rec(Rec { code, v, blob: vec![] }) }
            n => { let a = self.abs.get(n as usize - 4)?.clone(); let mut v = vec![]; let mut blob = vec![]; let mut i = 0; while i < a.len() { match &a[i] { Ab::Array => { let n = self.r.vbr(6)?; let e = a.get(i + 1)?; for _ in 0..n { v.push(self.one(e)?) } i += 1 } Ab::Blob => { let n = self.r.vbr(6)? as usize; self.r.word(); blob = self.r.d.get(self.r.at / 8..self.r.at / 8 + n)?.to_vec(); self.r.at += n * 8; self.r.word() } e => v.push(self.one(e)?) } i += 1 } if v.is_empty() { return None } let code = v.remove(0); Item::Rec(Rec { code, v, blob }) }
        })
    } }
}
fn sign(v: u64) -> i64 { if v & 1 == 0 { (v >> 1) as i64 } else if v == 1 { i64::MIN } else { -((v >> 1) as i64) } }
struct Ld<'a> { d: &'a [u8], info: Info, m: Module, v2: bool, rel: bool, names: Vec<(usize, u64, u64)>, strtab: Vec<u8>, waiting: Vec<usize>, kinds: usize }
impl<'a> Ld<'a> {
    fn enter(&self, r: &Rd<'a>, b: u64, w: u32) -> Cur<'a> { Cur { r: r.clone(), w, abs: self.info.0.get(&b).cloned().unwrap_or_default() } }
    fn blockinfo(&mut self, mut c: Cur<'a>) -> R<()> { let mut cur = 0; loop { let id = c.r.fixed(c.w)?; match id { 0 => return Some(()), 2 => { let a = c.define()?; self.info.0.entry(cur).or_default().push(a) } 3 => { let code = c.r.vbr(6)?; let n = c.r.vbr(6)?; let v: Vec<u64> = (0..n).map(|_| c.r.vbr(6)).collect::<R<_>>()?; if code == 1 { cur = *v.first()? } } _ => return None } } }
    fn types(&mut self, mut c: Cur<'a>) -> R<()> { loop { match c.next()? { Item::End => return Some(()), Item::Block(_, _, n) => c.r.at += n * 32, Item::Rec(r) => { let u = |i: usize| r.v.get(i).copied().unwrap_or(0) as usize; let t = match r.code { 1 | 19 => continue, 2 => Ty::Void, 3 => Ty::Float, 10 => Ty::Half, 7 => Ty::Int(u(0) as u32), 8 => Ty::Ptr(u(0), u(1) as u32), 25 => Ty::Ptr(usize::MAX, u(0) as u32), 11 => Ty::Arr(u(0), u(1)), 12 => Ty::Vec(u(0), u(1)), 18 | 20 => Ty::Struct(r.v[1..].iter().map(|v| *v as usize).collect(), u(0) != 0), 21 => Ty::Func(u(1), r.v[2..].iter().map(|v| *v as usize).collect()), _ => Ty::Other }; self.m.types.push(t) } } } }
    fn constants(&mut self, mut c: Cur<'a>, out: &mut Vec<Value>, base: usize) -> R<()> {
        let mut ty = 0; loop { match c.next()? { Item::End => return Some(()), Item::Block(_, _, n) => c.r.at += n * 32, Item::Rec(r) => {
            let u = |i: usize| r.v.get(i).copied().unwrap_or(0) as usize; let _ = base;
            let (kind, t) = match r.code { 1 => { ty = u(0); continue } 2 => (Kind::Null, ty), 3 | 26 => (Kind::Undef, ty), 4 => (Kind::Int(sign(r.v[0])), ty), 5 => (Kind::Int(sign(r.v[0])), ty), 6 => (Kind::Real(r.v[0]), ty), 7 => (Kind::Many(r.v.iter().map(|v| *v as usize).collect()), ty), 8 => (Kind::Raw(r.v.clone()), ty), 9 => { let mut v = r.v.clone(); v.push(0); (Kind::Raw(v), ty) } 22 => (Kind::Raw(r.v.clone()), ty), 11 => (Kind::Cast(u(2)), ty),
                12 | 20 | 24 => { let v = &r.v; let mut i = 0; let mut el = usize::MAX; if r.code == 24 || v.len() % 2 == 1 { el = u(0); i = 1 } if r.code == 24 { i = 2 } (Kind::Gep(el, v[i..].chunks(2).filter(|c| c.len() == 2).map(|c| c[1] as usize).collect()), ty) } _ => (Kind::Undef, ty) };
            out.push(Value { ty: t, kind, name: String::new() })
        } } }
    }
    fn metadata(&mut self, mut c: Cur<'a>) -> R<()> { let mut name = String::new(); loop { match c.next()? { Item::End => return Some(()), Item::Block(_, _, n) => c.r.at += n * 32, Item::Rec(r) => match r.code {
        35 => { let (n, off) = (r.v[0], r.v[1] as usize); let chars = r.blob.get(off..)?; let mut l = Rd { d: &r.blob, at: 0 }; let mut at = 0; for _ in 0..n { let k = l.vbr(6)? as usize; self.m.metas.push(Meta::Text(String::from_utf8_lossy(chars.get(at..at + k)?).into_owned())); at += k } }
        1 => self.m.metas.push(Meta::Text(r.v.iter().map(|c| *c as u8 as char).collect())), 2 => self.m.metas.push(Meta::Value(r.v[1] as usize)), 3 | 5 => self.m.metas.push(Meta::Node(r.v.iter().map(|v| (*v as usize).checked_sub(1)).collect())),
        4 => name = r.v.iter().map(|c| *c as u8 as char).collect(), 10 => { self.m.named.insert(std::mem::take(&mut name), r.v.iter().map(|v| *v as usize).collect()); }
        6 | 36 | 38 | 39 => {} 8 | 9 => { let l = r.v.chunks(2).filter(|c| c.len() == 2).map(|c| match self.m.types.get(c[0] as usize) { Some(Ty::Void) => None, Some(Ty::Other) => Some(c[1] as usize), _ => Some(VALUE + c[1] as usize) }).collect(); self.m.metas.push(Meta::Node(l)) } _ => self.m.metas.push(Meta::None)
    } } } }
    fn symbols(&mut self, mut c: Cur<'a>) -> R<()> { loop { match c.next()? { Item::End => return Some(()), Item::Block(_, _, n) => c.r.at += n * 32, Item::Rec(r) => { let skip = match r.code { 1 => 1, 3 => 2, _ => continue }; if let Some(v) = self.m.values.get_mut(r.v[0] as usize) { let n: String = r.v.get(skip..)?.iter().map(|c| *c as u8 as char).collect(); if !n.is_empty() { v.name = n } } } } } }
    fn module(&mut self, mut c: Cur<'a>) -> R<()> {
        loop { match c.next()? {
            Item::End => return Some(()),
            Item::Block(b, w, n) => { let end = c.r.at + n * 32; let k = self.enter(&c.r, b, w); match b { 0 => self.blockinfo(k)?, 17 => self.types(k)?, 11 => { let mut v = vec![]; let base = self.m.values.len(); self.constants(k, &mut v, base)?; self.m.values.extend(v) } 15 => self.metadata(k)?, 14 => self.symbols(k)?, 12 => { let f = self.waiting.pop()?; self.body(k, f)? } _ => {} } c.r.at = end }
            Item::Rec(r) => { let mut v = r.v; match r.code {
                1 => { self.rel = v[0] >= 1; self.v2 = v[0] >= 2 }
                7 | 8 => { let id = self.m.values.len(); if self.v2 { self.names.push((id, v[0], v[1])); v.drain(..2); }
                    if r.code == 8 { let proto = v[2] != 0; if !proto { self.waiting.insert(0, id) } let ty = v[0] as usize; self.m.values.push(Value { ty, kind: Kind::Fun { proto }, name: String::new() }) }
                    else { let own = v[1] & 2 != 0; let space = if own { (v[1] >> 2) as u32 } else { match self.m.types.get(v[0] as usize) { Some(Ty::Ptr(_, s)) => *s, _ => 0 } }; let ty = if own { v[0] as usize } else { match self.m.types.get(v[0] as usize) { Some(Ty::Ptr(t, _)) => *t, _ => v[0] as usize } }; let el = ty; let ty = if own { self.m.types.iter().position(|t| *t == Ty::Ptr(el, space)).or_else(|| self.m.types.iter().position(|t| *t == Ty::Ptr(usize::MAX, space))).or_else(|| self.m.types.iter().position(|t| matches!(t, Ty::Ptr(..)))).unwrap_or(el) } else { v[0] as usize }; self.m.values.push(Value { ty, kind: Kind::Var { init: v[2] as usize, space, el }, name: String::new() }) } }
                _ => {} } }
        } }
    }
    fn body(&mut self, mut c: Cur<'a>, fun: usize) -> R<()> {
        let first = self.m.values.len(); let mut b = Body { fun, first, ..Default::default() }; let fty = self.m.values[fun].ty; let fty = match &self.m.types[fty] { Ty::Ptr(t, _) => *t, _ => fty };
        let Ty::Func(_, ps) = self.m.types[fty].clone() else { return None }; for (i, p) in ps.iter().enumerate() { b.more.push(Value { ty: *p, kind: Kind::Arg(i), name: String::new() }) }
        let mut cur: Vec<Ins> = vec![];
        loop { match c.next()? {
            Item::End => { self.m.bodies.push(b); return Some(()) }
            Item::Block(k, w, n) => { let end = c.r.at + n * 32; if k == 11 { let e = self.enter(&c.r, k, w); let base = first + b.more.len(); let mut v = vec![]; self.constants(e, &mut v, base)?; b.more.extend(v) } c.r.at = end }
            Item::Rec(r) => {
                let now = first + b.more.len(); let v = &r.v; let rel = self.rel;
                let abs = |x: u64| if rel { (now as u32).wrapping_sub(x as u32) as usize } else { x as usize };
                let ty_of = |i: usize| -> Option<usize> { if i < first { self.m.values.get(i).map(|v| v.ty) } else { b.more.get(i - first).map(|v| v.ty) } };
                // a value, and its type after it if it comes later
                let pair = |i: &mut usize| -> R<(usize, usize)> { let a = abs(*v.get(*i)?); *i += 1; if a >= now { let t = *v.get(*i)? as usize; *i += 1; Some((a, t)) } else { Some((a, ty_of(a)?)) } };
                let find = |t: Ty| self.m.types.iter().position(|x| *x == t); let void = find(Ty::Void).unwrap_or(0); let mut i = 0; let mut to = vec![];
                let (op, ty, args) = match r.code {
                    1 | 35 | 33 | 60 | 55 => continue,
                    2 => { let (a, t) = pair(&mut i)?; (Op::Bin(*v.get(i + 1)?), t, vec![a, abs(v[i])]) }
                    3 => { let (a, _) = pair(&mut i)?; (Op::Cast(*v.get(i + 1)?), v[i] as usize, vec![a]) }
                    56 => { let (a, t) = pair(&mut i)?; (Op::Neg, t, vec![a]) } 58 => { let (a, t) = pair(&mut i)?; (Op::Same, t, vec![a]) }
                    43 | 4 | 30 => { let mut el = usize::MAX; if r.code == 43 { i = 2; el = v[1] as usize } let mut l = vec![]; let mut t0 = 0; while i < v.len() { let (a, t) = pair(&mut i)?; if l.is_empty() { t0 = t } l.push(a) }
                        let mut rt = t0; if let Ty::Ptr(e, sp) = self.m.types[t0] && e != usize::MAX { if el == usize::MAX { el = e } let mut t = el; for a in l.iter().skip(2) { t = match &self.m.types[t] { Ty::Struct(f, _) => { let k = if *a < first { self.m.values.get(*a) } else { b.more.get(*a - first) }; let Some(Kind::Int(k)) = k.map(|k| &k.kind) else { let z = matches!(k.map(|k| &k.kind), Some(Kind::Null)); if !z { return None } t = f[0]; continue }; *f.get(*k as usize)? } Ty::Arr(_, e) | Ty::Vec(_, e) => *e, _ => return None } } rt = find(Ty::Ptr(t, sp)).unwrap_or(t0) }
                        (Op::Gep(el), rt, l) }
                    29 => { let (a, t) = pair(&mut i)?; let f = abs(v[i]); i += 1; let (k, _) = pair(&mut i)?; (Op::Pick, t, vec![a, f, k]) }
                    6 => { let (a, t) = pair(&mut i)?; let (k, _) = pair(&mut i)?; let Ty::Vec(_, e) = self.m.types[t] else { return None }; (Op::Out, e, vec![a, k]) }
                    7 => { let (a, t) = pair(&mut i)?; let e = abs(v[i]); i += 1; let (k, _) = pair(&mut i)?; (Op::In, t, vec![a, e, k]) }
                    8 => { let (a, t) = pair(&mut i)?; let e = abs(v[i]); i += 1; let (k, kt) = pair(&mut i)?; let (Ty::Vec(_, e0), Ty::Vec(n, _)) = (&self.m.types[t], &self.m.types[kt]) else { return None }; (Op::Mix, find(Ty::Vec(*n, *e0))?, vec![a, e, k]) }
                    9 | 28 => { let (a, t) = pair(&mut i)?; let one = find(Ty::Int(1))?; let rt = if let Ty::Vec(n, _) = self.m.types[t] { find(Ty::Vec(n, one))? } else { one }; (Op::Cmp(*v.get(i + 1)?), rt, vec![a, abs(v[i])]) }
                    10 => { let mut l = vec![]; if !v.is_empty() { l.push(pair(&mut i)?.0) } (Op::Ret, void, l) }
                    11 => { to.push(v[0] as usize); let mut l = vec![]; if v.len() > 2 { to.push(v[1] as usize); l.push(abs(v[2])) } (Op::Br, void, l) }
                    12 => { to.push(v[2] as usize); let mut l = vec![]; for p in v[3..].chunks(2) { let k = p[0] as usize; let x = if k < first { self.m.values.get(k) } else { b.more.get(k - first) }; let n = match x.map(|x| &x.kind) { Some(Kind::Int(n)) => *n, _ => 0 }; l.push((n, *p.get(1)? as usize)); to.push(p[1] as usize) } (Op::Switch(l), void, vec![abs(v[1])]) }
                    15 => (Op::Dead, void, vec![]),
                    16 => { let n = (v.len() - 1) / 2; (Op::Phi((0..n).map(|k| { let x = v[1 + k * 2]; (if rel { (now as i64 - sign(x)) as usize } else { x as usize }, v[2 + k * 2] as usize) }).collect()), v[0] as usize, vec![]) }
                    19 => { let t = v[0] as usize; let own = *v.get(3)? & 64 != 0; let (el, pt) = if own { (t, find(Ty::Ptr(t, 0)).or(find(Ty::Ptr(usize::MAX, 0))).unwrap_or(t)) } else { match self.m.types[t] { Ty::Ptr(e, _) => (e, t), _ => return None } }; (Op::Room(el), pt, vec![]) }
                    20 | 41 => { let (a, t) = pair(&mut i)?; let rt = if v.len() >= i + 3 { v[i] as usize } else { match self.m.types[t] { Ty::Ptr(e, _) => e, _ => return None } }; (Op::Load, rt, vec![a]) }
                    44 | 45 | 24 => { let (p, _) = pair(&mut i)?; let (a, _) = pair(&mut i)?; (Op::Store, void, vec![p, a]) }
                    26 => { let (a, t) = pair(&mut i)?; let l: Vec<usize> = v[i..].iter().map(|x| *x as usize).collect(); let mut t = t; for k in &l { t = match &self.m.types[t] { Ty::Struct(f, _) => *f.get(*k)?, Ty::Arr(_, e) => *e, _ => return None } } (Op::FieldOut(l), t, vec![a]) }
                    27 => { let (a, t) = pair(&mut i)?; let (x, _) = pair(&mut i)?; (Op::FieldIn(v[i..].iter().map(|x| *x as usize).collect()), t, vec![a, x]) }
                    59 | 38 => { let (p, _) = pair(&mut i)?; let (a, t) = pair(&mut i)?; (Op::Atomic(v[i]), t, vec![p, a]) }
                    34 => { let cc = v[1]; i = 2; if cc & 1 << 17 != 0 { i += 1 } let mut ft = None; if cc & 1 << 15 != 0 { ft = Some(v[i] as usize); i += 1 } let (f, t) = pair(&mut i)?; let ft = ft.unwrap_or(match self.m.types[t] { Ty::Ptr(e, _) => e, _ => t }); let Ty::Func(rt, ps) = &self.m.types[ft] else { return None }; let l: Vec<usize> = ps.iter().enumerate().map(|(k, _)| v.get(i + k).map(|x| abs(*x))).collect::<R<_>>()?; (Op::Call(f), *rt, l) }
                    _ => return None,
                };
                let value = self.m.types[ty] != Ty::Void; let end = matches!(op, Op::Ret | Op::Br | Op::Switch(_) | Op::Dead); cur.push(Ins { op, ty, args, to, id: if value { now } else { usize::MAX } });
                if value { b.more.push(Value { ty, kind: Kind::Ins, name: String::new() }) } if end { b.blocks.push(std::mem::take(&mut cur)) }
            }
        } }
    }
}
/// Reads a whole file.
pub fn read(d: &[u8]) -> Option<Module> {
    let d = if d.get(..4)? == [0xde, 0xc0, 0x17, 0x0b] { let w = |i: usize| u32::from_le_bytes(d[i..i + 4].try_into().unwrap()) as usize; if d.len() < 20 { return None } d.get(w(8)..w(8) + w(12))? } else { d };
    if d.get(..4)? != [0x42, 0x43, 0xc0, 0xde] { return None }
    let mut l = Ld { d, info: Info::default(), m: Module::default(), v2: false, rel: true, names: vec![], strtab: vec![], waiting: vec![], kinds: 0 }; let _ = l.kinds;
    let mut c = Cur { r: Rd { d: l.d, at: 32 }, w: 2, abs: vec![] };
    while c.r.at + 32 <= d.len() * 8 { let Some(Item::Block(b, w, n)) = c.next() else { break }; let end = c.r.at + n * 32; let k = l.enter(&c.r, b, w); match b { 8 => l.module(k)?, 23 => { let mut k = k; if let Some(Item::Rec(r)) = k.next() { l.strtab = r.blob } } _ => {} } c.r.at = end }
    // what stands in the module counts first, then what is in a function: each body has its own numbers after that
    for (id, a, n) in std::mem::take(&mut l.names) { if let Some(s) = l.strtab.get(a as usize..(a + n) as usize) { l.m.values[id].name = String::from_utf8_lossy(s).into_owned() } }
    let mut more = vec![]; let n = l.m.metas.len(); for x in &mut l.m.metas { if let Meta::Node(l) = x { for i in l.iter_mut().flatten() { if *i >= VALUE { more.push(Meta::Value(*i - VALUE)); *i = n + more.len() - 1 } } } } l.m.metas.extend(more);
    Some(l.m)
}
/// One function of a shader library.
#[derive(Clone, Debug)] pub struct Entry { pub name: String, pub kind: u8, pub code: Vec<u8> }
/// The functions of a library as Apple's compiler writes it.
pub fn library(d: &[u8]) -> Option<Vec<Entry>> {
    if d.get(..4)? != b"MTLB" { return None } let q = |i: usize| d.get(i..i + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()) as usize); let (list, code) = (q(24)?, q(72)?); let n = u32::from_le_bytes(d.get(list..list + 4)?.try_into().ok()?); let mut at = list + 4; let mut o = vec![];
    for _ in 0..n { let size = u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize; let mut p = at + 4; let (mut name, mut kind, mut off, mut len) = (String::new(), 0, 0, 0);
        while let Some(t) = d.get(p..p + 4) { if t == b"ENDT" { break } let k = u16::from_le_bytes(d.get(p + 4..p + 6)?.try_into().ok()?) as usize; let v = d.get(p + 6..p + 6 + k)?; match t { b"NAME" => name = String::from_utf8_lossy(v).trim_end_matches('\0').into(), b"TYPE" => kind = v[0], b"MDSZ" => len = u64::from_le_bytes(v.try_into().ok()?) as usize, b"OFFT" => off = u64::from_le_bytes(v.get(16..24)?.try_into().ok()?) as usize, _ => {} } p += 6 + k }
        // older libraries don't say how long the code is, but the code does
        if len == 0 { let c = d.get(code + off..)?; let w = |i: usize| c.get(i..i + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()) as usize); len = if w(0) == 0x0b17_c0de { w(8) + w(12) } else { c.len() } }
        o.push(Entry { name, kind, code: d.get(code + off..code + off + len)?.to_vec() }); at += size }
    Some(o)
}
/// Puts functions of a shader's own into the one that calls them, when what goes in or out isn't just numbers: textures, places in memory, or several things at once.
pub fn joined(m: &Module, b: &Body) -> Option<Body> {
    let plain = |t: usize| matches!(m.types.get(t), Some(Ty::Float | Ty::Half | Ty::Int(_) | Ty::Vec(..) | Ty::Void)); let mut b = b.clone(); let first = b.first; let ty = |b: &Body, i: usize| if i < first { m.values.get(i) } else { b.more.get(i - first) }.map_or(usize::MAX, |v| v.ty); let mut any = false;
    for _ in 0..400 {
        let Some((k, at, c)) = b.blocks.iter().enumerate().find_map(|(k, l)| l.iter().enumerate().find_map(|(at, x)| { let Op::Call(f) = x.op else { return None }; let c = m.bodies.iter().find(|c| c.fun == f)?; let n = &m.values.get(f)?.name; if n.starts_with("air.") || n.starts_with("llvm.") || plain(x.ty) && x.args.iter().all(|a| plain(ty(&b, *a))) { return None } Some((k, at, c)) })) else { return any.then_some(b) };
        any = true; if b.blocks.len() + c.blocks.len() > 4000 { return None }
        let call = b.blocks[k][at].clone(); let base = first + b.more.len(); let args: Vec<usize> = c.more.iter().enumerate().filter_map(|(i, v)| if let Kind::Arg(n) = v.kind { Some((n, i)) } else { None }).fold(vec![usize::MAX; c.more.len()], |mut l, (n, i)| { l[i] = call.args.get(n).copied().unwrap_or(usize::MAX); l });
        let go = |i: usize| if i < c.first || i == usize::MAX { i } else if args.get(i - c.first).is_some_and(|a| *a != usize::MAX) { args[i - c.first] } else { i - c.first + base };
        for v in &c.more { let mut v = v.clone(); v.kind = match v.kind { Kind::Many(l) => Kind::Many(l.into_iter().map(go).collect()), Kind::Gep(e, l) => Kind::Gep(e, l.into_iter().map(go).collect()), Kind::Cast(a) => Kind::Cast(go(a)), k => k }; b.more.push(v) }
        let far = b.blocks.len(); let (entry, rest) = (far, far + c.blocks.len()); let void = call.ty; let tail: Vec<Ins> = b.blocks[k].split_off(at + 1); b.blocks[k].pop(); b.blocks[k].push(Ins { op: Op::Br, ty: void, args: vec![], to: vec![entry], id: usize::MAX });
        let mut back = vec![]; for (n, l) in c.blocks.iter().enumerate() { b.blocks.push(l.iter().map(|x| { let mut x = x.clone(); if matches!(x.op, Op::Ret) { if let Some(a) = x.args.first() { back.push((go(*a), far + n)) } return Ins { op: Op::Br, ty: x.ty, args: vec![], to: vec![rest], id: usize::MAX } } x.args.iter_mut().for_each(|a| *a = go(*a)); x.to.iter_mut().for_each(|t| *t += far); if x.id != usize::MAX { x.id = go(x.id) } match &mut x.op { Op::Phi(l) => l.iter_mut().for_each(|p| *p = (go(p.0), p.1 + far)), Op::Switch(l) => l.iter_mut().for_each(|p| p.1 += far), _ => () } x }).collect()) }
        // whoever followed the block that was cut now follows its second half
        for l in b.blocks.iter_mut() { for x in l.iter_mut() { if let Op::Phi(p) = &mut x.op { for e in p { if e.1 == k { e.1 = rest } } } } }
        let mut tail = tail; if call.id != usize::MAX { if let [(v, _)] = back[..] { let put = |x: &mut Ins| { x.args.iter_mut().for_each(|a| if *a == call.id { *a = v }); if let Op::Phi(p) = &mut x.op { p.iter_mut().for_each(|e| if e.0 == call.id { e.0 = v }) } }; tail.iter_mut().for_each(put); b.blocks.iter_mut().flatten().for_each(put) } else { tail.insert(0, Ins { op: Op::Phi(back), ty: call.ty, args: vec![], to: vec![], id: call.id }) } }
        b.blocks.push(tail);
    }
    None
}
#[cfg(test)] mod tests { use super::*;
    /// SS_METALLIB names a library to look into.
    #[test] fn a_library() { let Ok(p) = std::env::var("SS_METALLIB") else { return }; for e in library(&std::fs::read(p).unwrap()).unwrap() { let m = read(&e.code).unwrap_or_else(|| panic!("{}", e.name)); println!("{} {} types {} values {} blocks {} named {:?}", e.name, e.kind, m.types.len(), m.values.len(), m.bodies[0].blocks.len(), m.named.keys()); assert!(m.bodies.len() >= 1); for i in &m.bodies[0].blocks[0][..3.min(m.bodies[0].blocks[0].len())] { println!("   {i:?}") } } }
}
