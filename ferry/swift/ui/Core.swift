// SimpleOS's own SwiftUI, written from scratch from the public documentation, for Mac apps that run through the Mac layer.
// A tree of views is turned into items that know how large they want to be; the items put ordinary AppKit views in place.
import AppKit
import Combine

// MARK: - looking into a view's fields, to hand its state over

@_silgen_name("swift_reflectionMirror_recursiveCount") func fieldCount(_: Any.Type) -> Int
@_silgen_name("swift_reflectionMirror_recursiveChildOffset") func fieldOffset(_: Any.Type, index: Int) -> Int
struct FieldInfo { var name: UnsafePointer<CChar>? = nil; var free: (@convention(c) (UnsafePointer<CChar>?) -> Void)? = nil; var isStrong = false; var isVar = false }
@_silgen_name("swift_reflectionMirror_recursiveChildMetadata") func fieldType(_: Any.Type, index: Int, fieldMetadata: UnsafeMutablePointer<FieldInfo>) -> Any.Type

// MARK: - the tree that stays

/// What one place in the tree remembers between two looks: state, AppKit views, subscriptions, and the places below.
final class Slot {
    var kids: [AnyHashable: Slot] = [:]
    var type: ObjectIdentifier?
    var kept: [AnyHashable: Any] = [:]
    var seen = 0
    var gone: [() -> Void] = []
    func become(_ t: Any.Type) { let i = ObjectIdentifier(t); if type != i { if type != nil { leave() }; type = i } }
    func leave() { for k in kids.values { k.leave() }; kids = [:]; for g in gone { g() }; gone = []; kept = [:] }
    func keep<T>(_ k: AnyHashable, _ make: () -> T) -> T { if let v = kept[k] as? T { return v }; let v = make(); kept[k] = v; return v }
    func prune(_ now: Int) { for (k, s) in kids { if s.seen != now { s.leave(); kids[k] = nil } else { s.prune(now) } } }
}
/// Where a view is being built: its place, its surroundings, and who collects what it reports upwards.
struct Cx {
    var slot: Slot
    var env: EnvironmentValues
    var bag: Bag
    unowned var host: Host
    func down(_ k: AnyHashable) -> Cx { var c = self; if let s = slot.kids[k] { c.slot = s } else { c.slot = Slot(); slot.kids[k] = c.slot }; c.slot.seen = host.look; return c }
}
final class Bag { var all: [(ObjectIdentifier, Any)] = []; let up: Bag?; init(_ up: Bag?) { self.up = up }; func add(_ k: ObjectIdentifier, _ v: Any) { all.append((k, v)); up?.add(k, v) } }

public struct _GraphValue<Value> {
    let value: Value
    init(_ v: Value) { value = v }
    /// For the other libraries of ours.
    public init(_plain v: Value) { value = v }
    public var _plain: Value { value }
    public subscript<U>(keyPath: KeyPath<Value, U>) -> _GraphValue<U> { _GraphValue<U>(value[keyPath: keyPath]) }
}
public struct _Graph {}
public struct _GraphInputs { var cx: Cx }
public struct _ViewInputs { var cx: Cx }
public struct _ViewOutputs { var items: [Item] }
public struct _ViewListInputs { var cx: Cx }
public struct _ViewListOutputs { var items: [Item] }
public struct _ViewListCountInputs {}

// MARK: - View

public protocol View {
    static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs
    static func _makeViewList(view: _GraphValue<Self>, inputs: _ViewListInputs) -> _ViewListOutputs
    static func _viewListCount(inputs: _ViewListCountInputs) -> Int?
    associatedtype Body: View
    @ViewBuilder var body: Self.Body { get }
}
extension View {
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        if Body.self == Never.self { return _ViewOutputs(items: []) }
        var v = view.value; let cx = inputs.cx
        cx.slot.become(Self.self); attach(&v, cx)
        let b = watching(cx) { v.body }; return Body._makeView(view: _GraphValue(b), inputs: _ViewInputs(cx: cx.down("body")))
    }
    public static func _makeViewList(view: _GraphValue<Self>, inputs: _ViewListInputs) -> _ViewListOutputs { _ViewListOutputs(items: _makeView(view: view, inputs: _ViewInputs(cx: inputs.cx)).items) }
    public static func _viewListCount(inputs: _ViewListCountInputs) -> Int? { nil }
}
func build<V: View>(_ v: V, _ cx: Cx) -> [Item] { V._makeView(view: _GraphValue(v), inputs: _ViewInputs(cx: cx)).items }
func one<V: View>(_ v: V, _ cx: Cx) -> Item { single(build(v, cx)) }
func single(_ l: [Item]) -> Item { l.count == 1 ? l[0] : Stack(nil, .center, 0, l) }

/// A view that makes its own items. Everything that has no `body` is one of these.
protocol Plain: View where Body == Never { func make(_ cx: Cx) -> [Item] }
extension Never: View { public var body: Never { fatalError() } }

@resultBuilder public struct ViewBuilder {
    public static func buildBlock() -> EmptyView { EmptyView() }
    public static func buildBlock<Content>(_ content: Content) -> Content where Content: View { content }
    public static func buildExpression<Content>(_ content: Content) -> Content where Content: View { content }
    public static func buildIf<Content>(_ content: Content?) -> Content? where Content: View { content }
    public static func buildEither<A, B>(first: A) -> _ConditionalContent<A, B> where A: View, B: View { _ConditionalContent(storage: .trueContent(first)) }
    public static func buildEither<A, B>(second: B) -> _ConditionalContent<A, B> where A: View, B: View { _ConditionalContent(storage: .falseContent(second)) }
    public static func buildLimitedAvailability<Content>(_ content: Content) -> AnyView where Content: View { AnyView(content) }
    public static func buildBlock<C0, C1>(_ c0: C0, _ c1: C1) -> TupleView<(C0, C1)> where C0: View, C1: View { TupleView((c0, c1)) }
    public static func buildBlock<C0, C1, C2>(_ c0: C0, _ c1: C1, _ c2: C2) -> TupleView<(C0, C1, C2)> where C0: View, C1: View, C2: View { TupleView((c0, c1, c2)) }
    public static func buildBlock<C0, C1, C2, C3>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3) -> TupleView<(C0, C1, C2, C3)> where C0: View, C1: View, C2: View, C3: View { TupleView((c0, c1, c2, c3)) }
    public static func buildBlock<C0, C1, C2, C3, C4>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4) -> TupleView<(C0, C1, C2, C3, C4)> where C0: View, C1: View, C2: View, C3: View, C4: View { TupleView((c0, c1, c2, c3, c4)) }
    public static func buildBlock<C0, C1, C2, C3, C4, C5>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4, _ c5: C5) -> TupleView<(C0, C1, C2, C3, C4, C5)> where C0: View, C1: View, C2: View, C3: View, C4: View, C5: View { TupleView((c0, c1, c2, c3, c4, c5)) }
    public static func buildBlock<C0, C1, C2, C3, C4, C5, C6>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4, _ c5: C5, _ c6: C6) -> TupleView<(C0, C1, C2, C3, C4, C5, C6)> where C0: View, C1: View, C2: View, C3: View, C4: View, C5: View, C6: View { TupleView((c0, c1, c2, c3, c4, c5, c6)) }
    public static func buildBlock<C0, C1, C2, C3, C4, C5, C6, C7>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4, _ c5: C5, _ c6: C6, _ c7: C7) -> TupleView<(C0, C1, C2, C3, C4, C5, C6, C7)> where C0: View, C1: View, C2: View, C3: View, C4: View, C5: View, C6: View, C7: View { TupleView((c0, c1, c2, c3, c4, c5, c6, c7)) }
    public static func buildBlock<C0, C1, C2, C3, C4, C5, C6, C7, C8>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4, _ c5: C5, _ c6: C6, _ c7: C7, _ c8: C8) -> TupleView<(C0, C1, C2, C3, C4, C5, C6, C7, C8)> where C0: View, C1: View, C2: View, C3: View, C4: View, C5: View, C6: View, C7: View, C8: View { TupleView((c0, c1, c2, c3, c4, c5, c6, c7, c8)) }
    public static func buildBlock<C0, C1, C2, C3, C4, C5, C6, C7, C8, C9>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4, _ c5: C5, _ c6: C6, _ c7: C7, _ c8: C8, _ c9: C9) -> TupleView<(C0, C1, C2, C3, C4, C5, C6, C7, C8, C9)> where C0: View, C1: View, C2: View, C3: View, C4: View, C5: View, C6: View, C7: View, C8: View, C9: View { TupleView((c0, c1, c2, c3, c4, c5, c6, c7, c8, c9)) }
    @available(macOS 14, *) @_disfavoredOverload public static func buildBlock<each Content>(_ content: repeat each Content) -> TupleView<(repeat each Content)> where repeat each Content: View { TupleView((repeat each content)) }
}

// MARK: - views that only hold others

@frozen public struct EmptyView: View { @inlinable public init() {}; public typealias Body = Never; public var body: Never { fatalError() } }
@frozen public struct TupleView<T>: View {
    public var value: T
    @inlinable public init(_ value: T) { self.value = value }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<TupleView<T>>, inputs: _ViewInputs) -> _ViewOutputs {
        inputs.cx.slot.become(Self.self); var l: [Item] = []
        for (i, c) in Mirror(reflecting: view.value.value).children.enumerated() { if let v = c.value as? any View { l += build(v, inputs.cx.down(i)) } }
        return _ViewOutputs(items: l)
    }
}
@frozen public struct _ConditionalContent<TrueContent, FalseContent> {
    @frozen public enum Storage { case trueContent(TrueContent); case falseContent(FalseContent) }
    public let storage: Storage
    init(_s: Storage) { storage = _s }
    @usableFromInline init(storage: Storage) { self.storage = storage }
}
extension _ConditionalContent where TrueContent: View, FalseContent: View { @usableFromInline init(storage: Storage) { self = storage._whole } }
extension _ConditionalContent.Storage { var _whole: _ConditionalContent { _ConditionalContent(_s: self) } }
extension _ConditionalContent: View where TrueContent: View, FalseContent: View {
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        switch view.value.storage { case .trueContent(let v): return _ViewOutputs(items: build(v, inputs.cx.down(true))); case .falseContent(let v): return _ViewOutputs(items: build(v, inputs.cx.down(false))) }
    }
}
extension Optional: View where Wrapped: View {
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { _ViewOutputs(items: view.value.map { build($0, inputs.cx.down("some")) } ?? []) }
}
@usableFromInline class AnyViewStorageBase { func make(_ cx: Cx) -> [Item] { [] } }
final class AnyViewStorage<V: View>: AnyViewStorageBase { let v: V; init(_ v: V) { self.v = v }; override func make(_ cx: Cx) -> [Item] { cx.slot.become(V.self); return build(v, cx.down("any")) } }
@frozen public struct AnyView: View {
    @usableFromInline var storage: AnyViewStorageBase
    public init<V>(_ view: V) where V: View { storage = (view as? AnyView)?.storage ?? AnyViewStorage(view) }
    public init<V>(erasing view: V) where V: View { self.init(view) }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<AnyView>, inputs: _ViewInputs) -> _ViewOutputs { _ViewOutputs(items: view.value.storage.make(inputs.cx)) }
}
@frozen public struct Group<Content> { public typealias Body = Never; @usableFromInline var content: Content; init(_c: Content) { content = _c } }
extension Group: View where Content: View {
    @inlinable public init(@ViewBuilder content: () -> Content) { self.content = content() }
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { _ViewOutputs(items: build(view.value.content, inputs.cx.down("group"))) }
}
public struct ForEach<Data, ID, Content> where Data: RandomAccessCollection, ID: Hashable {
    public var data: Data
    public var content: (Data.Element) -> Content
    var id: (Data.Element) -> ID
}
extension ForEach: View where Content: View {
    public typealias Body = Never
    public var body: Never { fatalError() }
    public init(_ data: Data, id: KeyPath<Data.Element, ID>, @ViewBuilder content: @escaping (Data.Element) -> Content) { self.data = data; self.content = content; self.id = { $0[keyPath: id] } }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        let f = view.value; var l: [Item] = []; (f.data as? Chaptered)?.read(inputs.cx)
        for e in f.data { let k = f.id(e); let made = build(f.content(e), inputs.cx.down(AnyHashable(k))); for m in made where m.tag == nil { m.tag = AnyHashable(k) }; l += made }
        return _ViewOutputs(items: l)
    }
}
extension ForEach where ID == Data.Element.ID, Content: View, Data.Element: Identifiable { public init(_ data: Data, @ViewBuilder content: @escaping (Data.Element) -> Content) { self.data = data; self.content = content; id = { $0.id } } }
extension ForEach where Data == Range<Int>, ID == Int, Content: View { public init(_ data: Range<Int>, @ViewBuilder content: @escaping (Int) -> Content) { self.data = data; self.content = content; id = { $0 } } }

// MARK: - modifiers

public protocol ViewModifier {
    static func _makeView(modifier: _GraphValue<Self>, inputs: _ViewInputs, body: @escaping (_Graph, _ViewInputs) -> _ViewOutputs) -> _ViewOutputs
    static func _makeViewList(modifier: _GraphValue<Self>, inputs: _ViewListInputs, body: @escaping (_Graph, _ViewListInputs) -> _ViewListOutputs) -> _ViewListOutputs
    static func _viewListCount(inputs: _ViewListCountInputs, body: (_ViewListCountInputs) -> Int?) -> Int?
    associatedtype Body: View
    @ViewBuilder func body(content: Self.Content) -> Self.Body
    typealias Content = _ViewModifier_Content<Self>
}
public struct _ViewModifier_Content<Modifier>: View where Modifier: ViewModifier {
    let make: (Cx) -> [Item]
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { _ViewOutputs(items: view.value.make(inputs.cx)) }
}
extension ViewModifier {
    public static func _makeView(modifier: _GraphValue<Self>, inputs: _ViewInputs, body: @escaping (_Graph, _ViewInputs) -> _ViewOutputs) -> _ViewOutputs {
        var m = modifier.value; let cx = inputs.cx
        cx.slot.become(Self.self); attach(&m, cx)
        if let p = m as? any PlainModifier { return _ViewOutputs(items: p.change(cx) { body(_Graph(), _ViewInputs(cx: $0)).items }) }
        let content = _ViewModifier_Content<Self> { body(_Graph(), _ViewInputs(cx: $0)).items }
        return _ViewOutputs(items: build(m.body(content: content), cx.down("body")))
    }
    public static func _makeViewList(modifier: _GraphValue<Self>, inputs: _ViewListInputs, body: @escaping (_Graph, _ViewListInputs) -> _ViewListOutputs) -> _ViewListOutputs {
        _ViewListOutputs(items: _makeView(modifier: modifier, inputs: _ViewInputs(cx: inputs.cx)) { g, i in _ViewOutputs(items: body(g, _ViewListInputs(cx: i.cx)).items) }.items)
    }
    public static func _viewListCount(inputs: _ViewListCountInputs, body: (_ViewListCountInputs) -> Int?) -> Int? { nil }
}
extension ViewModifier where Body == Never { public func body(content: Content) -> Never { fatalError() } }
/// A modifier that works on the items themselves.
protocol PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] }

@frozen public struct ModifiedContent<Content, Modifier> {
    public typealias Body = Never
    public var content: Content
    public var modifier: Modifier
    @inlinable public init(content: Content, modifier: Modifier) { self.content = content; self.modifier = modifier }
}
extension ModifiedContent: View where Content: View, Modifier: ViewModifier {
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        let v = view.value
        return Modifier._makeView(modifier: _GraphValue(v.modifier), inputs: inputs) { _, i in Content._makeView(view: _GraphValue(v.content), inputs: _ViewInputs(cx: i.cx.down("content"))) }
    }
}
extension ModifiedContent: ViewModifier where Content: ViewModifier, Modifier: ViewModifier {
    public static func _makeView(modifier: _GraphValue<Self>, inputs: _ViewInputs, body: @escaping (_Graph, _ViewInputs) -> _ViewOutputs) -> _ViewOutputs {
        let m = modifier.value
        return Modifier._makeView(modifier: _GraphValue(m.modifier), inputs: inputs) { _, i in Content._makeView(modifier: _GraphValue(m.content), inputs: _ViewInputs(cx: i.cx.down("first")), body: body) }
    }
}
@frozen public struct EmptyModifier: ViewModifier { public static let identity = EmptyModifier(); public typealias Body = Never; @inlinable public init() {} }
extension EmptyModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
extension View { public func modifier<T>(_ modifier: T) -> ModifiedContent<Self, T> { ModifiedContent(content: self, modifier: modifier) } }

// MARK: - what reports upwards

public protocol PreferenceKey {
    associatedtype Value
    static var defaultValue: Value { get }
    static func reduce(value: inout Value, nextValue: () -> Value)
    static var _includesRemovedValues: Bool { get }
    static var _isReadableByHost: Bool { get }
    static func _preferenceValuesEqual(_ lhs: Self.Value, _ rhs: Self.Value) -> Bool
}
extension PreferenceKey { public static var _includesRemovedValues: Bool { false }; public static var _isReadableByHost: Bool { false } }
extension PreferenceKey { public static func _preferenceValuesEqual(_ lhs: Value, _ rhs: Value) -> Bool { false } }
extension PreferenceKey where Value: Equatable { public static func _preferenceValuesEqual(_ lhs: Value, _ rhs: Value) -> Bool { lhs == rhs } }
extension PreferenceKey where Value: ExpressibleByNilLiteral { public static var defaultValue: Value { nil } }
func gather<K: PreferenceKey>(_ k: K.Type, _ b: Bag) -> K.Value {
    let id = ObjectIdentifier(k); var v: K.Value?
    for (i, x) in b.all where i == id { guard let x = x as? K.Value else { continue }; if v == nil { v = x } else { K.reduce(value: &v!, nextValue: { x }) } }
    return v ?? K.defaultValue
}
@frozen public struct _PreferenceWritingModifier<Key>: ViewModifier where Key: PreferenceKey { public var value: Key.Value; public typealias Body = Never; @inlinable public init(key: Key.Type = Key.self, value: Key.Value) { self.value = value } }
extension _PreferenceWritingModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let l = Key.self == PreferredColorSchemeKey.self ? Dressed(s: value as? ColorScheme).change(cx, inner) : inner(cx); cx.bag.add(ObjectIdentifier(Key.self), value); return l } }
@frozen public struct _PreferenceActionModifier<Key>: ViewModifier where Key: PreferenceKey, Key.Value: Equatable { public var action: (Key.Value) -> Void; public typealias Body = Never; @inlinable public init(action: @escaping (Key.Value) -> Void) { self.action = action } }
extension _PreferenceActionModifier: PlainModifier {
    func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] {
        var c = cx; c.bag = Bag(cx.bag); let bag = c.bag, slot = cx.slot, act = action
        cx.host.after.append { let v = gather(Key.self, bag), was = slot.kept["pref"] as? Key.Value ?? Key.defaultValue; if v != was { slot.kept["pref"] = v; act(v) } }
        return inner(c)
    }
}
extension View {
    public func preference<K>(key: K.Type = K.self, value: K.Value) -> some View where K: PreferenceKey { modifier(_PreferenceWritingModifier<K>(value: value)) }
    public func onPreferenceChange<K>(_ key: K.Type = K.self, perform action: @escaping (K.Value) -> Void) -> some View where K: PreferenceKey, K.Value: Equatable { modifier(_PreferenceActionModifier<K>(action: action)) }
}

// MARK: - the host: builds, lays out, builds again when something changes

final class Host {
    weak var view: NSView?
    let root: () -> AnyView
    let slot = Slot()
    var look = 0
    var after: [() -> Void] = []
    var commands: [(Slot, ButtonRole?, () -> Void)] = []
    var env = EnvironmentValues()
    var tools: [OneTool] = [], toolHand: ToolHand?
    private var waiting = false, placed = false
    private(set) var item: Item = Item()
    lazy var canvas = Sheaf(view!)
    var changed: (() -> Void)?
    init(_ root: @escaping () -> AnyView) { self.root = root }
    func rebuild() {
        placed = false; look += 1; after = []; commands = []; tools = []; slot.seen = look
        item = one(root(), Cx(slot: slot, env: env, bag: Bag(nil), host: self))
    }
    func invalidate(_ why: @autoclosure () -> String = "asked to") { if asking { fputs("swiftui again: \(why().prefix(200))\n", stderr) }; if waiting { return }; waiting = true; DispatchQueue.main.async { [weak self] in guard let s = self else { return }; s.waiting = false; s.rebuild(); s.place(); s.changed?() } }
    func place() {
        guard let v = view else { return }
        let s = v.bounds.size; if s.width <= 0 || s.height <= 0 { return }
        // what is read at layout time adds to what was said while building, so each layout starts from a fresh building
        if look == 0 || placed { rebuild() }; placed = true
        canvas.begin(); let n = item.size(Ask(s.width, s.height))
        item.put(CGRect(x: (s.width - n.width) / 2, y: (s.height - n.height) / 2, width: n.width, height: n.height), canvas); canvas.end()
        slot.prune(look); let l = after; for f in l { f() }
    }
    func scroll(_ k: AnyHashable, _ a: UnitPoint?) { if let v = find(item, k), let r = v.superview as? Paper { let h = r.enclosingScrollView?.contentSize.height ?? 0; r.scroll(CGPoint(x: 0, y: max(0, v.frame.minY - (h - v.frame.height) * (a?.y ?? 0)))) } }
    private func find(_ i: Item, _ k: AnyHashable) -> NSView? { if i.mark == k || i.tag == k { return leaf(i) }; if let a = i as? Around { return find(a.inner, k) }; if let s = i as? Stack { for j in s.kids { if let v = find(j, k) { return v } } }; return nil }
    func fitting(_ a: Ask = Ask(nil, nil)) -> CGSize { if look == 0 { rebuild() }; return item.size(a) }
}
/// The AppKit views of one container, in the order they were put in place. Those not put in place again are taken out.
final class Sheaf {
    let view: NSView
    private var now: [NSView] = []
    init(_ v: NSView) { view = v }
    func begin() { now = [] }
    func add(_ v: NSView, _ r: CGRect) {
        let r = CGRect(x: r.minX.rounded(), y: r.minY.rounded(), width: (r.maxX.rounded(.up) - r.minX.rounded()), height: (r.maxY.rounded(.up) - r.minY.rounded()))
        if v.frame != r { v.frame = r }
        if v.superview !== view { v.removeFromSuperview(); view.addSubview(v) }
        now.append(v)
    }
    func end() {
        let set = Set(now.map { ObjectIdentifier($0) }); for v in view.subviews where !set.contains(ObjectIdentifier(v)) { v.removeFromSuperview() }
        if !zip(view.subviews, now).allSatisfy({ $0 === $1 }) { for v in now { v.removeFromSuperview(); view.addSubview(v) } }
    }
}
