import AppKit

// MARK: - alignment

public protocol AlignmentID {
    static func defaultValue(in context: ViewDimensions) -> CGFloat
    static func _combineExplicit(childValue: CGFloat, _ n: Int, into parentValue: inout CGFloat?)
}
extension AlignmentID { public static func _combineExplicit(childValue: CGFloat, _ n: Int, into parentValue: inout CGFloat?) { parentValue = ((parentValue ?? 0) * CGFloat(n) + childValue) / CGFloat(n + 1) } }
private var known: [AlignmentID.Type] = []
/// Which alignment, and along which way: the last bit is set for those that go down.
@frozen public struct AlignmentKey: Hashable, Comparable {
    private let bits: UInt
    init(_ id: AlignmentID.Type, _ down: Bool) { let i: Int; if let k = known.firstIndex(where: { $0 == id }) { i = k } else { i = known.count; known.append(id) }; bits = UInt(i) << 1 | (down ? 1 : 0) }
    var id: AlignmentID.Type { known[Int(bits >> 1)] }
    var down: Bool { bits & 1 != 0 }
    public static func < (a: AlignmentKey, b: AlignmentKey) -> Bool { a.bits < b.bits }
}
enum Near: AlignmentID { static func defaultValue(in d: ViewDimensions) -> CGFloat { 0 } }
enum MidX: AlignmentID { static func defaultValue(in d: ViewDimensions) -> CGFloat { d.width / 2 } }
enum FarX: AlignmentID { static func defaultValue(in d: ViewDimensions) -> CGFloat { d.width } }
enum MidY: AlignmentID { static func defaultValue(in d: ViewDimensions) -> CGFloat { d.height / 2 } }
enum FarY: AlignmentID { static func defaultValue(in d: ViewDimensions) -> CGFloat { d.height } }
enum FirstLine: AlignmentID { static func defaultValue(in d: ViewDimensions) -> CGFloat { d.height } }
enum LastLine: AlignmentID { static func defaultValue(in d: ViewDimensions) -> CGFloat { d.height } }
@frozen public struct HorizontalAlignment: Equatable {
    let key: AlignmentKey
    public init(_ id: AlignmentID.Type) { key = AlignmentKey(id, false) }
    public static var leading: HorizontalAlignment { .init(Near.self) }
    public static var center: HorizontalAlignment { .init(MidX.self) }
    public static var trailing: HorizontalAlignment { .init(FarX.self) }
}
@frozen public struct VerticalAlignment: Equatable {
    let key: AlignmentKey
    public init(_ id: AlignmentID.Type) { key = AlignmentKey(id, true) }
    public static var top: VerticalAlignment { .init(Near.self) }
    public static var center: VerticalAlignment { .init(MidY.self) }
    public static var bottom: VerticalAlignment { .init(FarY.self) }
    public static var firstTextBaseline: VerticalAlignment { .init(FirstLine.self) }
    public static var lastTextBaseline: VerticalAlignment { .init(LastLine.self) }
}
@frozen public struct Alignment: Equatable {
    public var horizontal: HorizontalAlignment
    public var vertical: VerticalAlignment
    @inlinable public init(horizontal: HorizontalAlignment, vertical: VerticalAlignment) { self.horizontal = horizontal; self.vertical = vertical }
    init(_ h: HorizontalAlignment, _ v: VerticalAlignment) { horizontal = h; vertical = v }
    public static var center: Alignment { .init(.center, .center) }
    public static var leading: Alignment { .init(.leading, .center) }
    public static var trailing: Alignment { .init(.trailing, .center) }
    public static var top: Alignment { .init(.center, .top) }
    public static var bottom: Alignment { .init(.center, .bottom) }
    public static var topLeading: Alignment { .init(.leading, .top) }
    public static var topTrailing: Alignment { .init(.trailing, .top) }
    public static var bottomLeading: Alignment { .init(.leading, .bottom) }
    public static var bottomTrailing: Alignment { .init(.trailing, .bottom) }
}
public struct ViewDimensions: Equatable {
    let item: Item?, size: CGSize
    public var width: CGFloat { size.width }
    public var height: CGFloat { size.height }
    public subscript(guide: HorizontalAlignment) -> CGFloat { self[key: guide.key] }
    public subscript(guide: VerticalAlignment) -> CGFloat { self[key: guide.key] }
    public subscript(explicit guide: HorizontalAlignment) -> CGFloat? { item?.line(guide.key, size) }
    public subscript(explicit guide: VerticalAlignment) -> CGFloat? { item?.line(guide.key, size) }
    subscript(key k: AlignmentKey) -> CGFloat { item?.line(k, size) ?? k.id.defaultValue(in: self) }
    public static func == (a: ViewDimensions, b: ViewDimensions) -> Bool { a.size == b.size && a.item === b.item }
}

// MARK: - items

/// What a parent offers. Nothing means: as you like it best.
struct Ask: Hashable { var w: CGFloat?, h: CGFloat?; init(_ w: CGFloat?, _ h: CGFloat?) { self.w = w.map { $0.isNaN ? 0 : $0 }; self.h = h.map { $0.isNaN ? 0 : $0 } }; init(_ s: CGSize) { self.init(s.width, s.height) } }
struct Line_: Hashable { let k: AlignmentKey, w: CGFloat, h: CGFloat }
public class Item {
    var tag: AnyHashable?
    var weight: Double = 0
    /// Plain words, for controls that can write them themselves, and a picture, for the same reason.
    var words: NSAttributedString?, picture: NSImage?
    var press: (() -> Void)?, role: ButtonRole?, shape: CGSize?
    var mark: AnyHashable?, rowInsets: EdgeInsets?, sub: [Item]?, short: (String, NSEvent.ModifierFlags)?, on = false, isLine = false
    var traits: [ObjectIdentifier: Any] = [:], tabName: Item?
    private var known: [Ask: CGSize] = [:]
    final func size(_ a: Ask) -> CGSize { if let s = known[a] { return s }; let s = measure(a); known[a] = s; return s }
    private var lines: [Line_: CGFloat?] = [:]
    final func line(_ k: AlignmentKey, _ s: CGSize) -> CGFloat? { let q = Line_(k: k, w: s.width, h: s.height); if let v = lines[q] { return v }; let v = guide(k, s); lines[q] = .some(v); return v }
    func measure(_ a: Ask) -> CGSize { .zero }
    func put(_ r: CGRect, _ c: Sheaf) {}
    func guide(_ k: AlignmentKey, _ s: CGSize) -> CGFloat? { nil }
    var isSpace: Bool { false }
    var flat: [Item] { [self] }
    /// Everything that is words or a picture, however deep it lies.
    var deep: [Item] { [self] }
    func ends(_ top: Bool) -> Set<End> { isSpace ? [.space] : [.box] }
}
/// What lies at the upper or lower end of an item. How far two stand apart in a column depends on it; the distances are measured on a Mac.
enum End: Hashable { case text(CGFloat), box, check, space
    static func gap(_ a: End, _ b: End) -> CGFloat { switch (a, b) { case (.space, _), (_, .space): return 0; case (.text, .text(let n)): return n == 13 ? 0 : 2; case (.text, .check): return 8; case (.text, .box): return 9; case (.check, .check), (_, .text): return 5; default: return 8 } }
    static func gap(_ a: Item, _ b: Item) -> CGFloat { var m: CGFloat = 0; for x in a.ends(false) { for y in b.ends(true) { m = max(m, gap(x, y)) } }; return m } }
func at(_ i: Item, _ k: AlignmentKey, _ s: CGSize) -> CGFloat { ViewDimensions(item: i, size: s)[key: k] }
/// An item around another: passes everything on unless told otherwise.
class Around: Item {
    let inner: Item
    init(_ i: Item) { inner = i; super.init(); tag = i.tag; weight = i.weight; words = i.words; picture = i.picture; press = i.press; role = i.role; shape = i.shape; mark = i.mark; rowInsets = i.rowInsets; sub = i.sub; short = i.short; on = i.on; isLine = i.isLine; traits = i.traits }
    override func measure(_ a: Ask) -> CGSize { inner.size(a) }
    override func put(_ r: CGRect, _ c: Sheaf) { inner.put(r, c) }
    override func guide(_ k: AlignmentKey, _ s: CGSize) -> CGFloat? { inner.line(k, s) }
    override var isSpace: Bool { inner.isSpace }
    override var deep: [Item] { words != nil || picture != nil ? [self] : inner.deep }
    override func ends(_ top: Bool) -> Set<End> { inner.ends(top) }
}
final class Stack: Item {
    let down: Bool?, al: Alignment, gap: CGFloat?, kids: [Item]
    private var last: [Ask: [CGRect]] = [:]
    /// `down` is nil for things on top of each other.
    init(_ down: Bool?, _ al: Alignment, _ gap: CGFloat?, _ kids: [Item]) { self.down = down; self.al = al; self.gap = gap; self.kids = kids }
    override var flat: [Item] { kids.flatMap { $0.flat } }
    override var deep: [Item] { kids.flatMap { $0.deep } }
    override func ends(_ top: Bool) -> Set<End> { if kids.isEmpty { return [.space] }; return down == true ? (top ? kids.first! : kids.last!).ends(top) : kids.reduce(into: []) { $0.formUnion($1.ends(top)) } }
    private func lay(_ a: Ask) -> [CGRect] {
        if let l = last[a] { return l }
        var l: [CGRect]
        if let down = down {
            let gaps: [CGFloat] = kids.indices.map { i in i == 0 ? 0 : gap ?? (kids[i].isSpace || kids[i - 1].isSpace ? 0 : down ? End.gap(kids[i - 1], kids[i]) : 8) }
            let whole = down ? a.h : a.w, side = down ? a.w : a.h
            func ask(_ m: CGFloat?) -> Ask { down ? Ask(side, m) : Ask(m, side) }
            func long(_ s: CGSize) -> CGFloat { down ? s.height : s.width }
            // a spacer takes room only along the stack
            func size(_ i: Int, _ m: CGFloat?) -> CGSize { let s = kids[i].size(ask(m)); return !kids[i].isSpace ? s : down ? CGSize(width: 0, height: s.height) : CGSize(width: s.width, height: 0) }
            var sizes = [CGSize](repeating: .zero, count: kids.count)
            if let whole = whole {
                var left = whole - gaps.reduce(0, +)
                let least = kids.map { long($0.size(ask(0))) }, give = kids.indices.map { long(kids[$0].size(ask(.infinity))) - least[$0] }
                for w in Set(kids.map { $0.weight }).sorted(by: >) {
                    let now = kids.indices.filter { kids[$0].weight == w }.sorted { give[$0] < give[$1] }, later = kids.indices.filter { kids[$0].weight < w }.reduce(0) { $0 + least[$1] }
                    var room = left - later
                    for (n, i) in now.enumerated() { let s = size(i, max(0, room / CGFloat(now.count - n))); sizes[i] = s; room -= long(s); left -= long(s) }
                }
            } else { for i in kids.indices { sizes[i] = size(i, nil) } }
            let k = down ? al.horizontal.key : al.vertical.key, g = kids.indices.map { at(kids[$0], k, sizes[$0]) }, line = g.max() ?? 0
            var p: CGFloat = 0; l = []
            for i in kids.indices { p += gaps[i]; let o = line - g[i]; l.append(CGRect(origin: down ? CGPoint(x: o, y: p) : CGPoint(x: p, y: o), size: sizes[i])); p += long(sizes[i]) }
        } else {
            let s = kids.map { $0.size(a) }, h = kids.indices.map { at(kids[$0], al.horizontal.key, s[$0]) }, v = kids.indices.map { at(kids[$0], al.vertical.key, s[$0]) }, x = h.max() ?? 0, y = v.max() ?? 0
            l = kids.indices.map { CGRect(x: x - h[$0], y: y - v[$0], width: s[$0].width, height: s[$0].height) }
        }
        last[a] = l; return l
    }
    override func measure(_ a: Ask) -> CGSize { let l = lay(a); return CGSize(width: l.map { $0.maxX }.max() ?? 0, height: l.map { $0.maxY }.max() ?? 0) }
    func spots(_ s: CGSize) -> [CGRect] { for_(s) }
    private func for_(_ s: CGSize) -> [CGRect] { for (a, l) in last where size(a) == s { return l }; return lay(Ask(s)) }
    override func put(_ r: CGRect, _ c: Sheaf) { for (k, q) in zip(kids, for_(r.size)) { k.put(q.offsetBy(dx: r.minX, dy: r.minY), c) } }
    override func guide(_ k: AlignmentKey, _ s: CGSize) -> CGFloat? {
        var v: CGFloat?, n = 0
        for (i, r) in zip(kids, for_(s)) { if let g = i.line(k, r.size) { k.id._combineExplicit(childValue: g + (k.down ? r.minY : r.minX), n, into: &v); n += 1 } }
        return v
    }
}
/// A base with something before or behind it that has no say in the size.
final class Beside: Around {
    let other: Item, al: Alignment, front: Bool
    init(_ i: Item, _ o: Item, _ a: Alignment, front: Bool) { other = o; al = a; self.front = front; super.init(i) }
    override func put(_ r: CGRect, _ c: Sheaf) {
        let s = other.size(Ask(r.size)), x = at(inner, al.horizontal.key, r.size) - at(other, al.horizontal.key, s), y = at(inner, al.vertical.key, r.size) - at(other, al.vertical.key, s)
        let q = CGRect(x: r.minX + x, y: r.minY + y, width: s.width, height: s.height)
        if front { inner.put(r, c); other.put(q, c) } else { other.put(q, c); inner.put(r, c) }
    }
}
/// A box of another size around one item.
final class Boxed: Around {
    let al: Alignment, want: (Ask, Item) -> (CGSize, Ask)
    init(_ i: Item, _ a: Alignment, _ w: @escaping (Ask, Item) -> (CGSize, Ask)) { al = a; want = w; super.init(i) }
    override var isSpace: Bool { false }
    override func ends(_ top: Bool) -> Set<End> { [.box] }
    private var asked: [(CGSize, Ask)] = []
    override func measure(_ a: Ask) -> CGSize { let (s, k) = want(a, inner); asked.append((s, k)); return s }
    private func spot(_ s: CGSize) -> CGRect { let k = asked.last { $0.0 == s }?.1 ?? want(Ask(s), inner).1; let n = inner.size(k), me = ViewDimensions(item: nil, size: s); return CGRect(x: me[key: al.horizontal.key] - at(inner, al.horizontal.key, n), y: me[key: al.vertical.key] - at(inner, al.vertical.key, n), width: n.width, height: n.height) }
    override func put(_ r: CGRect, _ c: Sheaf) { inner.put(spot(r.size).offsetBy(dx: r.minX, dy: r.minY), c) }
    override func guide(_ k: AlignmentKey, _ s: CGSize) -> CGFloat? { let r = spot(s); return inner.line(k, r.size).map { $0 + (k.down ? r.minY : r.minX) } }
}
final class Padded: Around {
    let e: EdgeInsets
    init(_ i: Item, _ e: EdgeInsets) { self.e = e; super.init(i) }
    override var isSpace: Bool { false }
    override func ends(_ top: Bool) -> Set<End> { [.box] }
    override func measure(_ a: Ask) -> CGSize { let s = inner.size(Ask(a.w.map { max(0, $0 - e.leading - e.trailing) }, a.h.map { max(0, $0 - e.top - e.bottom) })); return CGSize(width: max(0, s.width + e.leading + e.trailing), height: max(0, s.height + e.top + e.bottom)) }
    private func spot(_ s: CGSize) -> CGRect { CGRect(x: e.leading, y: e.top, width: max(0, s.width - e.leading - e.trailing), height: max(0, s.height - e.top - e.bottom)) }
    override func put(_ r: CGRect, _ c: Sheaf) { inner.put(spot(r.size).offsetBy(dx: r.minX, dy: r.minY), c) }
    override func guide(_ k: AlignmentKey, _ s: CGSize) -> CGFloat? { inner.line(k, spot(s).size).map { $0 + (k.down ? e.top : e.leading) } }
}
final class Guided: Around {
    let key: AlignmentKey, f: (ViewDimensions) -> CGFloat
    init(_ i: Item, _ k: AlignmentKey, _ f: @escaping (ViewDimensions) -> CGFloat) { key = k; self.f = f; super.init(i) }
    override func guide(_ k: AlignmentKey, _ s: CGSize) -> CGFloat? { k == key ? f(ViewDimensions(item: inner, size: s)) : inner.line(k, s) }
}
/// One AppKit view.
final class Leaf: Item {
    var end = End.box
    override func ends(_ top: Bool) -> Set<End> { [end] }
    let v: NSView, f: (Ask) -> CGSize, base: ((CGSize, Bool) -> CGFloat)?
    init(_ v: NSView, base: ((CGSize, Bool) -> CGFloat)? = nil, _ f: @escaping (Ask) -> CGSize) { self.v = v; self.f = f; self.base = base }
    override func measure(_ a: Ask) -> CGSize { f(a) }
    override func put(_ r: CGRect, _ c: Sheaf) { c.add(v, r) }
    override func guide(_ k: AlignmentKey, _ s: CGSize) -> CGFloat? { guard let b = base, k.down else { return nil }; return k.id == FirstLine.self ? b(s, true) : k.id == LastLine.self ? b(s, false) : nil }
}
/// A view of its own around items, so that they can be clipped, faded, scaled or pressed together.
/// A place for other views. Where nothing of its own is there, a click goes to what lies below.
class Box: NSView { override var isFlipped: Bool { true }; lazy var canvas = Sheaf(self); var solid: Bool { false }; override func hitTest(_ p: NSPoint) -> NSView? { let h = super.hitTest(p); return h === self && !solid ? nil : h } }
final class Inside: Around {
    let box: Box, set: (Box, CGRect) -> Void, reach: CGFloat
    init(_ i: Item, _ b: Box, reach: CGFloat = 0, _ s: @escaping (Box, CGRect) -> Void) { box = b; set = s; self.reach = reach; super.init(i) }
    override func put(_ r: CGRect, _ c: Sheaf) { c.add(box, r); box.canvas.begin(); inner.put(CGRect(origin: .zero, size: r.size), box.canvas); box.canvas.end(); set(box, r) }
}

// MARK: - stacks and space

public protocol _VariadicView_Root { static var _viewListOptions: Int { get } }
extension _VariadicView_Root { public static var _viewListOptions: Int { 0 } }
extension _VStackLayout: _VariadicView_Root {}
extension _HStackLayout: _VariadicView_Root {}
extension _ZStackLayout: _VariadicView_Root {}
public enum _VariadicView { @frozen public struct Tree<Root, Content> where Root: _VariadicView_Root { public var root: Root; public var content: Content; @inlinable init(root: Root, content: Content) { self.root = root; self.content = content }; @inlinable public init(_ root: Root, @ViewBuilder content: () -> Content) { self.root = root; self.content = content() } } }
@frozen public struct _VStackLayout { public var alignment: HorizontalAlignment; public var spacing: CGFloat?; public init(alignment: HorizontalAlignment = .center, spacing: CGFloat? = nil) { self.alignment = alignment; self.spacing = spacing } }
@frozen public struct _HStackLayout { public var alignment: VerticalAlignment; public var spacing: CGFloat?; public init(alignment: VerticalAlignment = .center, spacing: CGFloat? = nil) { self.alignment = alignment; self.spacing = spacing } }
@frozen public struct _ZStackLayout { public var alignment: Alignment; public init(alignment: Alignment = .center) { self.alignment = alignment } }
@frozen public struct VStack<Content>: View where Content: View {
    @usableFromInline var _tree: _VariadicView.Tree<_VStackLayout, Content>
    public init(alignment: HorizontalAlignment = .center, spacing: CGFloat? = nil, @ViewBuilder content: () -> Content) { _tree = .init(root: _VStackLayout(alignment: alignment, spacing: spacing), content: content()) }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let t = view.value._tree; return _ViewOutputs(items: [Stack(true, .init(t.root.alignment, .center), t.root.spacing, build(t.content, inputs.cx.down("v")))]) }
}
@frozen public struct HStack<Content>: View where Content: View {
    @usableFromInline var _tree: _VariadicView.Tree<_HStackLayout, Content>
    public init(alignment: VerticalAlignment = .center, spacing: CGFloat? = nil, @ViewBuilder content: () -> Content) { _tree = .init(root: _HStackLayout(alignment: alignment, spacing: spacing), content: content()) }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let t = view.value._tree; return _ViewOutputs(items: [Stack(false, .init(.center, t.root.alignment), t.root.spacing, build(t.content, inputs.cx.down("h")))]) }
}
@frozen public struct ZStack<Content>: View where Content: View {
    @usableFromInline var _tree: _VariadicView.Tree<_ZStackLayout, Content>
    public init(alignment: Alignment = .center, @ViewBuilder content: () -> Content) { _tree = .init(root: _ZStackLayout(alignment: alignment), content: content()) }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let t = view.value._tree; return _ViewOutputs(items: [Stack(nil, t.root.alignment, 0, build(t.content, inputs.cx.down("z")))]) }
}
public struct LazyVStack<Content>: View where Content: View { let s: VStack<Content>; public init(alignment: HorizontalAlignment = .center, spacing: CGFloat? = nil, pinnedViews: PinnedScrollableViews = .init(), @ViewBuilder content: () -> Content) { s = VStack(alignment: alignment, spacing: spacing, content: content) }; public var body: some View { s } }
public struct PinnedScrollableViews: OptionSet { public let rawValue: UInt32; public init(rawValue: UInt32) { self.rawValue = rawValue }; public static let sectionHeaders = PinnedScrollableViews(rawValue: 1); public static let sectionFooters = PinnedScrollableViews(rawValue: 2) }
final class Space: Item { let least: CGFloat; init(_ l: CGFloat) { least = l; super.init(); weight = -1e300 }; override var isSpace: Bool { true }; override func measure(_ a: Ask) -> CGSize { CGSize(width: max(least, a.w.map { $0 == .infinity ? 1e7 : $0 } ?? least), height: max(least, a.h.map { $0 == .infinity ? 1e7 : $0 } ?? least)) } }
/// A spacer takes room only along the stack it stands in.
@frozen public struct Spacer: View {
    public var minLength: CGFloat?
    @inlinable public init(minLength: CGFloat? = nil) { self.minLength = minLength }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Spacer>, inputs: _ViewInputs) -> _ViewOutputs { _ViewOutputs(items: [Space(view.value.minLength ?? 8)]) }
}
public struct Divider: Plain {
    public init() {}
    public typealias Body = Never
    public var body: Never { fatalError() }
    func make(_ cx: Cx) -> [Item] { let b = cx.slot.keep("line") { Fill() }; b.paint = { c, r in c.setFillColor(NSColor.separatorColor.cgColor); c.fill(r) }; let l = Leaf(b) { a in CGSize(width: max(a.w.map { $0 == .infinity ? 1e7 : $0 } ?? 10, 1), height: 1) }; l.isLine = true; return [l] }
    public static func _makeView(view: _GraphValue<Divider>, inputs: _ViewInputs) -> _ViewOutputs { _ViewOutputs(items: view.value.make(inputs.cx)) }
}

// MARK: - frames, padding, places

@frozen public struct EdgeInsets: Equatable {
    public var top: CGFloat, leading: CGFloat, bottom: CGFloat, trailing: CGFloat
    @inlinable public init(top: CGFloat, leading: CGFloat, bottom: CGFloat, trailing: CGFloat) { self.top = top; self.leading = leading; self.bottom = bottom; self.trailing = trailing }
    @inlinable public init() { self.init(top: 0, leading: 0, bottom: 0, trailing: 0) }
    @usableFromInline init(_all: CGFloat) { self.init(top: _all, leading: _all, bottom: _all, trailing: _all) }
}
@frozen public enum Axis: Int8, CaseIterable { case horizontal, vertical
    @frozen public struct Set: OptionSet { public typealias Element = Axis.Set; public let rawValue: Int8; public init(rawValue: Int8) { self.rawValue = rawValue }; public static let horizontal = Axis.Set(rawValue: 1); public static let vertical = Axis.Set(rawValue: 2) } }
@frozen public enum Edge: Int8, CaseIterable { case top, leading, bottom, trailing
    @frozen public struct Set: OptionSet {
        public typealias Element = Edge.Set
        public let rawValue: Int8
        public init(rawValue: Int8) { self.rawValue = rawValue }
        public init(_ e: Edge) { rawValue = 1 << e.rawValue }
        public static let top = Set(.top), leading = Set(.leading), bottom = Set(.bottom), trailing = Set(.trailing)
        public static let all = Edge.Set(rawValue: 15), horizontal = Edge.Set(rawValue: 10), vertical = Edge.Set(rawValue: 5)
    } }
@frozen public struct _PaddingLayout: ViewModifier {
    public var edges: Edge.Set
    public var insets: EdgeInsets?
    public typealias Body = Never
    @inlinable public init(edges: Edge.Set = .all, insets: EdgeInsets?) { self.edges = edges; self.insets = insets }
}
extension _PaddingLayout: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] {
    let i = insets ?? EdgeInsets(_all: 16), e = EdgeInsets(top: edges.contains(.top) ? i.top : 0, leading: edges.contains(.leading) ? i.leading : 0, bottom: edges.contains(.bottom) ? i.bottom : 0, trailing: edges.contains(.trailing) ? i.trailing : 0)
    return inner(cx).map { Padded($0, e) } } }
@frozen public struct _FrameLayout: ViewModifier {
    let width: CGFloat?, height: CGFloat?, alignment: Alignment
    public typealias Body = Never
    @usableFromInline init(width: CGFloat?, height: CGFloat?, alignment: Alignment) { self.width = width; self.height = height; self.alignment = alignment }
}
extension _FrameLayout: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let (w, h) = (width, height); return inner(cx).map { Boxed($0, alignment) { a, i in let k = Ask(w ?? a.w, h ?? a.h); if let w = w, let h = h { return (CGSize(width: w, height: h), k) }; let s = i.size(k); return (CGSize(width: w ?? s.width, height: h ?? s.height), k) } } } }
@frozen public struct _FlexFrameLayout: ViewModifier {
    let minWidth: CGFloat?, idealWidth: CGFloat?, maxWidth: CGFloat?, minHeight: CGFloat?, idealHeight: CGFloat?, maxHeight: CGFloat?, alignment: Alignment
    public typealias Body = Never
    @usableFromInline init(minWidth: CGFloat? = nil, idealWidth: CGFloat? = nil, maxWidth: CGFloat? = nil, minHeight: CGFloat? = nil, idealHeight: CGFloat? = nil, maxHeight: CGFloat? = nil, alignment: Alignment) { self.minWidth = minWidth; self.idealWidth = idealWidth; self.maxWidth = maxWidth; self.minHeight = minHeight; self.idealHeight = idealHeight; self.maxHeight = maxHeight; self.alignment = alignment }
}
/// The documented rule: the offer, held between the least and the most; where one of them is missing, the size of what is inside stands in.
private func flex(_ ask: CGFloat?, _ lo: CGFloat?, _ best: CGFloat?, _ hi: CGFloat?) -> CGFloat? { guard let a = ask ?? best else { return nil }; return min(max(a, lo ?? -.infinity), hi ?? .infinity) }
private func flexed(_ ask: CGFloat?, _ lo: CGFloat?, _ best: CGFloat?, _ hi: CGFloat?, _ got: CGFloat) -> CGFloat {
    let least = lo ?? (hi == nil ? got : min(got, hi!)), most = hi ?? (lo == nil ? got : max(got, lo!))
    let v = ask.map { $0 == .infinity && most == .infinity ? 1e7 : $0 } ?? best ?? got
    return max(min(max(v, min(least, most)), most), 0)
}
extension _FlexFrameLayout: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx).map { Boxed($0, alignment) { a, i in
    let s = i.size(Ask(flex(a.w, minWidth, idealWidth, maxWidth), flex(a.h, minHeight, idealHeight, maxHeight)))
    let r = CGSize(width: flexed(a.w, minWidth, idealWidth, maxWidth, s.width), height: flexed(a.h, minHeight, idealHeight, maxHeight, s.height)); return (r, Ask(flex(a.w, minWidth, idealWidth, maxWidth), flex(a.h, minHeight, idealHeight, maxHeight))) } } } }
@frozen public struct _OverlayModifier<Overlay>: ViewModifier where Overlay: View {
    public var overlay: Overlay
    public var alignment: Alignment
    public typealias Body = Never
    @inlinable public init(overlay: Overlay, alignment: Alignment = .center) { self.overlay = overlay; self.alignment = alignment }
}
extension _OverlayModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let i = single(inner(cx)); return [Beside(i, one(overlay, cx.down("over")), alignment, front: true)] } }
@frozen public struct _BackgroundModifier<Background>: ViewModifier where Background: View {
    public var background: Background
    public var alignment: Alignment
    public typealias Body = Never
    @inlinable public init(background: Background, alignment: Alignment = .center) { self.background = background; self.alignment = alignment }
}
extension _BackgroundModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let i = single(inner(cx)); return [Beside(i, one(background, cx.down("under")), alignment, front: false)] } }
@frozen public struct _AlignmentWritingModifier: ViewModifier {
    @usableFromInline let key: AlignmentKey
    @usableFromInline let computeValue: (ViewDimensions) -> CGFloat
    public typealias Body = Never
    @inlinable init(key: AlignmentKey, computeValue: @escaping (ViewDimensions) -> CGFloat) { self.key = key; self.computeValue = computeValue }
}
extension _AlignmentWritingModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx).map { Guided($0, key, computeValue) } } }
struct Fixed: ViewModifier, PlainModifier { typealias Body = Never; let h: Bool, v: Bool; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx).map { Boxed($0, .topLeading) { a, i in let k = Ask(h ? nil : a.w, v ? nil : a.h); return (i.size(k), k) } } } }
struct Weighted: ViewModifier, PlainModifier { typealias Body = Never; let w: Double; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx).map { let a = Around($0); a.weight = w; return a } } }
extension View {
    public func frame(width: CGFloat? = nil, height: CGFloat? = nil, alignment: Alignment = .center) -> some View { modifier(_FrameLayout(width: width, height: height, alignment: alignment)) }
    public func frame(minWidth: CGFloat? = nil, idealWidth: CGFloat? = nil, maxWidth: CGFloat? = nil, minHeight: CGFloat? = nil, idealHeight: CGFloat? = nil, maxHeight: CGFloat? = nil, alignment: Alignment = .center) -> some View { modifier(_FlexFrameLayout(minWidth: minWidth, idealWidth: idealWidth, maxWidth: maxWidth, minHeight: minHeight, idealHeight: idealHeight, maxHeight: maxHeight, alignment: alignment)) }
    public func padding(_ insets: EdgeInsets) -> some View { modifier(_PaddingLayout(insets: insets)) }
    public func padding(_ edges: Edge.Set = .all, _ length: CGFloat? = nil) -> some View { modifier(_PaddingLayout(edges: edges, insets: length.map { EdgeInsets(_all: $0) })) }
    public func padding(_ length: CGFloat) -> some View { padding(.all, length) }
    @_disfavoredOverload public func overlay<Overlay>(_ overlay: Overlay, alignment: Alignment = .center) -> some View where Overlay: View { modifier(_OverlayModifier(overlay: overlay, alignment: alignment)) }
    @_disfavoredOverload public func background<Background>(_ background: Background, alignment: Alignment = .center) -> some View where Background: View { modifier(_BackgroundModifier(background: background, alignment: alignment)) }
    public func background<V>(alignment: Alignment = .center, @ViewBuilder content: () -> V) -> some View where V: View { modifier(_BackgroundModifier(background: content(), alignment: alignment)) }
    public func overlay<V>(alignment: Alignment = .center, @ViewBuilder content: () -> V) -> some View where V: View { modifier(_OverlayModifier(overlay: content(), alignment: alignment)) }
    public func alignmentGuide(_ g: HorizontalAlignment, computeValue: @escaping (ViewDimensions) -> CGFloat) -> some View { modifier(_AlignmentWritingModifier(key: g.key, computeValue: computeValue)) }
    public func alignmentGuide(_ g: VerticalAlignment, computeValue: @escaping (ViewDimensions) -> CGFloat) -> some View { modifier(_AlignmentWritingModifier(key: g.key, computeValue: computeValue)) }
    @inlinable public func layoutPriority(_ value: Double) -> some View { return _trait(LayoutPriorityTraitKey.self, value) }
}

// MARK: - GeometryReader

public struct GeometryProxy { let s: CGSize; public var size: CGSize { s }; public var safeAreaInsets: EdgeInsets { EdgeInsets() } }
final class Measured: Item {
    let f: (CGSize) -> [Item]; init(_ f: @escaping (CGSize) -> [Item]) { self.f = f }
    override func measure(_ a: Ask) -> CGSize { CGSize(width: a.w.map { $0 == .infinity ? 1e7 : $0 } ?? 10, height: a.h.map { $0 == .infinity ? 1e7 : $0 } ?? 10) }
    override func put(_ r: CGRect, _ c: Sheaf) { for i in f(r.size) { let s = i.size(Ask(r.size)); i.put(CGRect(origin: r.origin, size: s), c) } }
}
@frozen public struct GeometryReader<Content>: View where Content: View {
    public var content: (GeometryProxy) -> Content
    @inlinable public init(@ViewBuilder content: @escaping (GeometryProxy) -> Content) { self.content = content }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let f = view.value.content, cx = inputs.cx.down("geo"); return _ViewOutputs(items: [Measured { build(f(GeometryProxy(s: $0)), cx) }]) }
}
