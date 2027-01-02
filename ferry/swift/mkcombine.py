import re,sys
d=sys.argv[1]  # pk/ocb/OpenCombine
def cut(s,i):
    k=s.index('{',i); n=0
    for j in range(k,len(s)):
        if s[j]=='{': n+=1
        if s[j]=='}':
            n-=1
            if n==0: return j+1
for t,v in (('Result','result'),('Optional','optional')):
    p=f'{d}/Publishers/{t}.Publisher.swift'; s=open(p).read()
    i=s.index('public struct Publisher'); st=s[i:cut(s,i)]
    a=s.index(f'extension {t} {{'); b=cut(s,a)
    s=s[:a]+f'extension {t} {{\n    {st}\n    public var publisher: Publisher {{ return Publisher(self) }}\n}}\n'+s[b:].replace(f'extension {t}.OCombine','extension '+t)
    open(p,'w').write(s)
import glob
# this one takes what it is given for good, and its name says so
p=f'{d}/PassthroughSubject.swift'; s=open(p).read(); s=s.replace('(subscriber: Downstream)','(subscriber: __owned Downstream)'); assert '__owned Downstream' in s; open(p,'w').write(s)
for p in glob.glob(d+'/**/*.swift',recursive=True):
    s=open(p).read(); n=s.replace('.OCombine.Publisher','.Publisher').replace('.ocombine.','.').replace('.ocombine','.publisher')
    if n!=s: open(p,'w').write(n)
# ---- what OpenCombine doesn't have yet: several publishers at once (written for SimpleOS)
o='''// Merging and combining several publishers. Written for SimpleOS, from the public documentation.
final class _Port<Input, Failure: Error>: Subscriber {
    let on: (Subscription) -> Void, value: (Input) -> Void, done: (Subscribers.Completion<Failure>) -> Void
    init(_ on: @escaping (Subscription) -> Void, _ value: @escaping (Input) -> Void, _ done: @escaping (Subscribers.Completion<Failure>) -> Void) { self.on = on; self.value = value; self.done = done }
    func receive(subscription: Subscription) { on(subscription) }
    func receive(_ input: Input) -> Subscribers.Demand { value(input); return .none }
    func receive(completion: Subscribers.Completion<Failure>) { done(completion) }
}
/// Keeps what comes until it is asked for. `latest` keeps only the newest.
final class _Pool<Down: Subscriber>: Subscription {
    private let lock = UnfairRecursiveLock.allocate()
    private var down: Down?, asked = Subscribers.Demand.none, held: [Down.Input] = [], ins: [Subscription] = [], open: Int, end: Subscribers.Completion<Down.Failure>?, busy = false
    let latest: Bool
    init(_ d: Down, _ n: Int, _ l: Bool) { down = d; open = n; latest = l }
    deinit { lock.deallocate() }
    func came(_ s: Subscription) { lock.lock(); let gone = down == nil; if !gone { ins.append(s) }; lock.unlock(); if gone { s.cancel() } else { s.request(.unlimited) } }
    func give(_ v: Down.Input) { lock.lock(); if latest { held = [v] } else { held.append(v) }; lock.unlock(); flow() }
    func done(_ c: Subscribers.Completion<Down.Failure>) { lock.lock(); open -= 1; if case .failure = c { if end == nil { end = c } } else if open == 0 && end == nil { end = c }; lock.unlock(); flow() }
    private func flow() {
        lock.lock(); if busy { lock.unlock(); return }; busy = true
        while let d = down {
            if case .failure? = end { let e = end!; down = nil; let l = ins; ins = []; lock.unlock(); for s in l { s.cancel() }; d.receive(completion: e); lock.lock(); break }
            if let v = held.first, asked > 0 { held.removeFirst(); asked -= 1; lock.unlock(); let more = d.receive(v); lock.lock(); asked += more; continue }
            if held.isEmpty, let e = end { down = nil; ins = []; lock.unlock(); d.receive(completion: e); lock.lock() }
            break
        }
        busy = false; lock.unlock()
    }
    func request(_ demand: Subscribers.Demand) { lock.lock(); asked += demand; lock.unlock(); flow() }
    func cancel() { lock.lock(); down = nil; let l = ins; ins = []; held = []; lock.unlock(); for s in l { s.cancel() } }
}
'''
L='ABCDEFGH'
for n in range(2,9):
    g=L[:n]; nm='Merge' if n==2 else f'Merge{n}'
    w=', '.join(f'{x}: Publisher' for x in g)+''.join(f', {g[i]}.Failure == {g[i+1]}.Failure, {g[i]}.Output == {g[i+1]}.Output' for i in range(n-1))
    o+=f'''extension Publishers {{ public struct {nm}<{', '.join(g)}>: Publisher where {w} {{
    public typealias Output = A.Output
    public typealias Failure = A.Failure
'''+''.join(f'    public let {x.lower()}: {x}\n' for x in g)+f'''    public init({', '.join(f'_ {x.lower()}: {x}' for x in g)}) {{ {'; '.join(f'self.{x.lower()} = {x.lower()}' for x in g)} }}
    public func receive<Downstream: Subscriber>(subscriber: Downstream) where Downstream.Input == Output, Downstream.Failure == Failure {{
        let p = _Pool(subscriber, {n}, false); subscriber.receive(subscription: p)
'''+''.join(f'        {x.lower()}.subscribe(_Port<Output, Failure>(p.came, p.give, p.done))\n' for x in g)+'    }\n} }\n'
    eq=', '.join(f'{x}: Publisher' for x in g[1:])+''.join(f', {("Self." if i==0 else g[i]+".") }Failure == {g[i+1]}.Failure, {("Self." if i==0 else g[i]+".") }Output == {g[i+1]}.Output' for i in range(n-1))
    o+=f'''extension Publisher {{ public func merge<{', '.join(g[1:])}>(with {', '.join(f'{"" if i==0 else "_ "}{x.lower()}: {x}' for i,x in enumerate(g[1:]))}) -> Publishers.{nm}<Self, {', '.join(g[1:])}> where {eq} {{ return .init(self, {', '.join(x.lower() for x in g[1:])}) }} }}\n'''
o+='''extension Publishers { public struct MergeMany<Upstream>: Publisher where Upstream: Publisher {
    public typealias Output = Upstream.Output
    public typealias Failure = Upstream.Failure
    public let publishers: [Upstream]
    public init(_ upstream: Upstream...) { publishers = upstream }
    public init<S>(_ upstream: S) where Upstream == S.Element, S: Swift.Sequence { publishers = Array(upstream) }
    public func receive<Downstream: Subscriber>(subscriber: Downstream) where Downstream.Input == Output, Downstream.Failure == Failure {
        if publishers.isEmpty { subscriber.receive(subscription: Subscriptions.empty); subscriber.receive(completion: .finished); return }
        let p = _Pool(subscriber, publishers.count, false); subscriber.receive(subscription: p)
        for u in publishers { u.subscribe(_Port<Output, Failure>(p.came, p.give, p.done)) }
    }
    public func merge(with other: Upstream) -> Publishers.MergeMany<Upstream> { return .init(publishers + [other]) }
} }
extension Publisher { public func merge(with other: Self) -> Publishers.MergeMany<Self> { return .init([self, other]) } }
final class _Seats { let lock = UnfairLock.allocate(); var l: [Any?]; init(_ n: Int) { l = Array(repeating: nil, count: n) }; deinit { lock.deallocate() }
    func put(_ i: Int, _ v: Any) -> [Any]? { lock.lock(); defer { lock.unlock() }; l[i] = v; let f = l.compactMap { $0 }; return f.count == l.count ? f : nil } }
'''
for n in range(2,5):
    g=L[:n]; nm='CombineLatest' if n==2 else f'CombineLatest{n}'
    w=', '.join(f'{x}: Publisher' for x in g)+''.join(f', {g[i]}.Failure == {g[i+1]}.Failure' for i in range(n-1))
    tup='('+', '.join(f'f[{i}] as! {x}.Output' for i,x in enumerate(g))+')'
    o+=f'''extension Publishers {{ public struct {nm}<{', '.join(g)}>: Publisher where {w} {{
    public typealias Output = ({', '.join(x+'.Output' for x in g)})
    public typealias Failure = A.Failure
'''+''.join(f'    public let {x.lower()}: {x}\n' for x in g)+f'''    public init({', '.join(f'_ {x.lower()}: {x}' for x in g)}) {{ {'; '.join(f'self.{x.lower()} = {x.lower()}' for x in g)} }}
    public func receive<Downstream: Subscriber>(subscriber: Downstream) where Downstream.Input == Output, Downstream.Failure == Failure {{
        let p = _Pool(subscriber, {n}, true), s = _Seats({n}); subscriber.receive(subscription: p)
'''+''.join(f'        {x.lower()}.subscribe(_Port<{x}.Output, Failure>(p.came, {{ if let f = s.put({i}, $0) {{ p.give({tup}) }} }}, p.done))\n' for i,x in enumerate(g))+'    }\n} }\n'
    eq=', '.join(f'{x}: Publisher' for x in g[1:])+''.join(f', {("Self." if i==0 else g[i]+".") }Failure == {g[i+1]}.Failure' for i in range(n-1))
    a=', '.join(f'_ {x.lower()}: {x}' for x in g[1:])
    o+=f'''extension Publisher {{ public func combineLatest<{', '.join(g[1:])}>({a}) -> Publishers.{nm}<Self, {', '.join(g[1:])}> where {eq} {{ return .init(self, {', '.join(x.lower() for x in g[1:])}) }}
    public func combineLatest<{', '.join(g[1:])}, T>({a}, _ transform: @escaping (Output, {', '.join(x+'.Output' for x in g[1:])}) -> T) -> Publishers.Map<Publishers.{nm}<Self, {', '.join(g[1:])}>, T> where {eq} {{ return combineLatest({', '.join(x.lower() for x in g[1:])}).map {{ transform({', '.join(f'$0.{i}' for i in range(n))}) }} }} }}\n'''
open(d+'/SeveralAtOnce.swift','w').write(o)
# a class's fields are looked at by their kinds only: one that isn't @Published may hold something that can't be read
import os,re
p=os.path.join(sys.argv[1],'ObservableObject.swift'); s=open(p).read()
a=s.index("extension ObservableObject where ObjectWillChangePublisher == ObservableObjectPublisher {"); e=s.index("#endif",a)
s=s[:a]+'''@_silgen_name("swift_reflectionMirror_recursiveCount") private func fieldCount(_: Any.Type) -> Int
@_silgen_name("swift_reflectionMirror_recursiveChildOffset") private func fieldOffset(_: Any.Type, index: Int) -> Int
private struct FieldInfo { var name: UnsafePointer<CChar>? = nil; var free: (@convention(c) (UnsafePointer<CChar>?) -> Void)? = nil; var isStrong = false; var isVar = false }
@_silgen_name("swift_reflectionMirror_recursiveChildMetadata") private func fieldType(_: Any.Type, index: Int, fieldMetadata: UnsafeMutablePointer<FieldInfo>) -> Any.Type
private func installed<P: _ObservableObjectProperty>(_ t: P.Type, _ p: UnsafeMutableRawPointer, _ made: inout ObservableObjectPublisher?) -> Bool {
    let f = p.assumingMemoryBound(to: P.self); if let o = f.pointee.objectWillChange { made = o; return true }
    let o = made ?? ObservableObjectPublisher(); made = o; f.pointee.objectWillChange = o; return false
}
extension ObservableObject where ObjectWillChangePublisher == ObservableObjectPublisher {

    /// A publisher that emits before the object has changed.
    public var objectWillChange: ObservableObjectPublisher {
        let t: Any.Type = type(of: self), at = Unmanaged.passUnretained(self).toOpaque(); var made: ObservableObjectPublisher?
        for i in 0..<fieldCount(t) {
            var f = FieldInfo(); let k = fieldType(t, index: i, fieldMetadata: &f); f.free?(f.name)
            if let k = k as? _ObservableObjectProperty.Type { if installed(k, at + fieldOffset(t, index: i), &made) { break } }
        }
        return made ?? ObservableObjectPublisher()
    }
}

'''+s[e:]
open(p,'w').write(s)

# encode(encoder:) belongs to publishers of things that can be written down
p=f'{d}/Publishers/GENERATED-Publishers.Encode.swift'; s=open(p).read(); i=s.index('    public func encode<Coder'); j=cut(s,i); s=s[:i]+s[i:j].replace('public func','func plainEncode_',1).replace('func plainEncode_ encode','func plainEncode')+s[j:]
s+='extension Publisher where Output: Encodable { public func encode<Coder: TopLevelEncoder>(encoder: Coder) -> Publishers.Encode<Self, Coder> { .init(upstream: self, encoder: encoder) } }\n'; open(p,'w').write(s)
