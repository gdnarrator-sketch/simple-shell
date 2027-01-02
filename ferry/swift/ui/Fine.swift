import AppKit
import Combine
import Foundation
import Observation
import UniformTypeIdentifiers

// MARK: - layouts that apps make themselves

public struct ViewSpacing { var all: [End]?; public init() {}; public static let zero = ViewSpacing(); public mutating func formUnion(_ other: ViewSpacing, edges: Edge.Set = .all) {}; public func union(_ other: ViewSpacing, edges: Edge.Set = .all) -> ViewSpacing { self }; var a: Item?
    public func distance(to next: ViewSpacing, along axis: Axis) -> CGFloat { guard let x = a, let y = next.a else { return 8 }; return axis == .vertical ? End.gap(x, y) : x.isSpace || y.isSpace ? 0 : 8 } }
public struct LayoutProperties { public init() {}; public var stackOrientation: Axis? }
public protocol LayoutValueKey { associatedtype Value; static var defaultValue: Self.Value { get } }
public struct _LayoutTrait<K>: _ViewTraitKey where K: LayoutValueKey { public static var defaultValue: K.Value { return K.defaultValue } }
public struct LayoutPriorityTraitKey: _ViewTraitKey { public static var defaultValue: Double { 0 } }
final class Spots { var at: [(CGRect)?]; init(_ n: Int) { at = .init(repeating: nil, count: n) } }
public struct LayoutSubview: Equatable { let i: Item, n: Int, s: Spots
    public static func == (a: LayoutSubview, b: LayoutSubview) -> Bool { a.i === b.i }
    public var priority: Double { i.weight }
    public var spacing: ViewSpacing { var v = ViewSpacing(); v.a = i; return v }
    public subscript<K>(key: K.Type) -> K.Value where K: LayoutValueKey { i.traits[ObjectIdentifier(_LayoutTrait<K>.self)] as? K.Value ?? K.defaultValue }
    public func sizeThatFits(_ proposal: ProposedViewSize) -> CGSize { i.size(Ask(proposal.width, proposal.height)) }
    public func dimensions(in proposal: ProposedViewSize) -> ViewDimensions { ViewDimensions(item: i, size: sizeThatFits(proposal)) }
    public func place(at position: CGPoint, anchor: UnitPoint = .topLeading, proposal: ProposedViewSize) { let z = sizeThatFits(proposal); s.at[n] = CGRect(x: position.x - z.width * anchor.x, y: position.y - z.height * anchor.y, width: z.width, height: z.height) } }
public struct LayoutSubviews: Equatable, RandomAccessCollection { public typealias SubSequence = LayoutSubviews; public typealias Element = LayoutSubview; public typealias Index = Int; public typealias Indices = Range<Int>; public typealias Iterator = IndexingIterator<LayoutSubviews>
    var l: [LayoutSubview]; public var layoutDirection: LayoutDirection = .leftToRight
    public var startIndex: Int { 0 }; public var endIndex: Int { l.count }
    public subscript(index: Int) -> LayoutSubview { l[index] }
    public subscript(bounds: Range<Int>) -> LayoutSubviews { var c = self; c.l = Array(l[bounds]); return c }
    public subscript<S>(indices: S) -> LayoutSubviews where S: Sequence, S.Element == Int { var c = self; c.l = indices.map { l[$0] }; return c } }
public protocol Layout: Animatable {
    static var layoutProperties: LayoutProperties { get }
    associatedtype Cache = Void
    typealias Subviews = LayoutSubviews
    func makeCache(subviews: Self.Subviews) -> Self.Cache
    func updateCache(_ cache: inout Self.Cache, subviews: Self.Subviews)
    func spacing(subviews: Self.Subviews, cache: inout Self.Cache) -> ViewSpacing
    func sizeThatFits(proposal: ProposedViewSize, subviews: Self.Subviews, cache: inout Self.Cache) -> CGSize
    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Self.Subviews, cache: inout Self.Cache)
    func explicitAlignment(of guide: HorizontalAlignment, in bounds: CGRect, proposal: ProposedViewSize, subviews: Self.Subviews, cache: inout Self.Cache) -> CGFloat?
    func explicitAlignment(of guide: VerticalAlignment, in bounds: CGRect, proposal: ProposedViewSize, subviews: Self.Subviews, cache: inout Self.Cache) -> CGFloat?
    static func _makeLayoutView(root: _GraphValue<Self>, inputs: _ViewInputs, body: (_Graph, _ViewInputs) -> _ViewListOutputs) -> _ViewOutputs
}
extension Layout {
    public static var layoutProperties: LayoutProperties { .init() }
    public func updateCache(_ cache: inout Self.Cache, subviews: Self.Subviews) { cache = makeCache(subviews: subviews) }
    public func spacing(subviews: Self.Subviews, cache: inout Self.Cache) -> ViewSpacing { .init() }
    public func explicitAlignment(of guide: HorizontalAlignment, in bounds: CGRect, proposal: ProposedViewSize, subviews: Self.Subviews, cache: inout Self.Cache) -> CGFloat? { nil }
    public func explicitAlignment(of guide: VerticalAlignment, in bounds: CGRect, proposal: ProposedViewSize, subviews: Self.Subviews, cache: inout Self.Cache) -> CGFloat? { nil }
    public static func _makeLayoutView(root: _GraphValue<Self>, inputs: _ViewInputs, body: (_Graph, _ViewInputs) -> _ViewListOutputs) -> _ViewOutputs { _ViewOutputs(items: [Laid(root.value, body(_Graph(), _ViewInputs(cx: inputs.cx.down("laid"))).items)]) }
    @_alwaysEmitIntoClient public func callAsFunction<V>(@ViewBuilder _ content: () -> V) -> some View where V: View { return _VariadicView.Tree(_LayoutRoot(self), content: content) }
}
extension Layout where Self.Cache == () { public func makeCache(subviews: Self.Subviews) -> Self.Cache { () } }
final class Laid<L: Layout>: Item { let l: L, kids: [Item], spots: Spots, subs: LayoutSubviews; var cache: L.Cache
    init(_ l: L, _ k: [Item]) { self.l = l; kids = k; let s = Spots(k.count); spots = s; subs = LayoutSubviews(l: k.enumerated().map { LayoutSubview(i: $1, n: $0, s: s) }); cache = l.makeCache(subviews: subs) }
    override func measure(_ a: Ask) -> CGSize { l.sizeThatFits(proposal: ProposedViewSize(width: a.w, height: a.h), subviews: subs, cache: &cache) }
    override func put(_ r: CGRect, _ c: Sheaf) { spots.at = .init(repeating: nil, count: kids.count); let p = ProposedViewSize(width: r.width, height: r.height); _ = l.sizeThatFits(proposal: p, subviews: subs, cache: &cache); l.placeSubviews(in: r, proposal: p, subviews: subs, cache: &cache)
        for (k, q) in zip(kids, spots.at) { if let q = q { k.put(q, c) } else { let z = k.size(Ask(r.width, r.height)); k.put(CGRect(x: r.midX - z.width / 2, y: r.midY - z.height / 2, width: z.width, height: z.height), c) } } } }
@frozen public struct _LayoutRoot<L>: _VariadicView_ViewRoot where L: Layout { @usableFromInline var layout: L; public init(_ layout: L) { self.layout = layout }; public typealias Body = Never
    public static func _makeView(root: _GraphValue<Self>, inputs: _ViewInputs, body: (_Graph, _ViewInputs) -> _ViewListOutputs) -> _ViewOutputs { L._makeLayoutView(root: _GraphValue(root.value.layout), inputs: inputs, body: body) } }
public protocol _VariadicView_ViewRoot: _VariadicView_Root {
    static func _makeView(root: _GraphValue<Self>, inputs: _ViewInputs, body: (_Graph, _ViewInputs) -> _ViewListOutputs) -> _ViewOutputs
    static func _makeViewList(root: _GraphValue<Self>, inputs: _ViewListInputs, body: @escaping (_Graph, _ViewListInputs) -> _ViewListOutputs) -> _ViewListOutputs
    static func _viewListCount(inputs: _ViewListCountInputs, body: (_ViewListCountInputs) -> Int?) -> Int?
    associatedtype Body: View
    @ViewBuilder func body(children: _VariadicView.Children) -> Self.Body
}
extension _VariadicView_ViewRoot {
    public static func _makeView(root: _GraphValue<Self>, inputs: _ViewInputs, body: (_Graph, _ViewInputs) -> _ViewListOutputs) -> _ViewOutputs { var r = root.value; attach(&r, inputs.cx); return _ViewOutputs(items: build(r.body(children: .init(l: body(_Graph(), _ViewInputs(cx: inputs.cx.down("kids"))).items)), inputs.cx.down("body"))) }
    public static func _makeViewList(root: _GraphValue<Self>, inputs: _ViewListInputs, body: @escaping (_Graph, _ViewListInputs) -> _ViewListOutputs) -> _ViewListOutputs { _ViewListOutputs(items: _makeView(root: root, inputs: _ViewInputs(cx: inputs.cx)) { g, i in body(g, _ViewListInputs(cx: i.cx)) }.items) }
    public static func _viewListCount(inputs: _ViewListCountInputs, body: (_ViewListCountInputs) -> Int?) -> Int? { nil }
}
extension _VariadicView_ViewRoot where Body == Never { public func body(children: _VariadicView.Children) -> Never { fatalError() } }
public protocol _VariadicView_UnaryViewRoot: _VariadicView_ViewRoot {}
extension _VariadicView_UnaryViewRoot { public static func _makeViewList(root: _GraphValue<Self>, inputs: _ViewListInputs, body: @escaping (_Graph, _ViewListInputs) -> _ViewListOutputs) -> _ViewListOutputs { _ViewListOutputs(items: _makeView(root: root, inputs: _ViewInputs(cx: inputs.cx)) { g, i in body(g, _ViewListInputs(cx: i.cx)) }.items) }; public static func _viewListCount(inputs: _ViewListCountInputs, body: (_ViewListCountInputs) -> Int?) -> Int? { 1 } }
public protocol _VariadicView_MultiViewRoot: _VariadicView_ViewRoot {}
extension _VariadicView_MultiViewRoot {
    public static func _makeView(root: _GraphValue<Self>, inputs: _ViewInputs, body: (_Graph, _ViewInputs) -> _ViewListOutputs) -> _ViewOutputs { var r = root.value; attach(&r, inputs.cx); return _ViewOutputs(items: build(r.body(children: .init(l: body(_Graph(), _ViewInputs(cx: inputs.cx.down("kids"))).items)), inputs.cx.down("body"))) }
    public static func _viewListCount(inputs: _ViewListCountInputs, body: (_ViewListCountInputs) -> Int?) -> Int? { nil }
}
extension _VariadicView.Tree: View where Root: _VariadicView_ViewRoot, Content: View { public typealias Body = Never; public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let v = view.value; return Root._makeView(root: _GraphValue(v.root), inputs: inputs) { _, i in _ViewListOutputs(items: build(v.content, i.cx)) } } }
extension _VariadicView { public typealias Children = _VariadicView_Children }
public struct _VariadicView_Children: View, RandomAccessCollection { let l: [Item]; public typealias Body = Never; public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { .init(items: view.value.l) }
    public struct Element: View, Identifiable { let i: Item, n: Int; public var id: AnyHashable { i.mark ?? i.tag ?? AnyHashable(n) }; public func id<ID>(as _: ID.Type = ID.self) -> ID? where ID: Hashable { id.base as? ID }; public typealias Body = Never; public var body: Never { fatalError() }
        public subscript<Trait>(key: Trait.Type) -> Trait.Value where Trait: _ViewTraitKey { get { i.traits[ObjectIdentifier(key)] as? Trait.Value ?? Trait.defaultValue } set { i.traits[ObjectIdentifier(key)] = newValue } }
        public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { .init(items: [view.value.i]) } }
    public var startIndex: Int { 0 }; public var endIndex: Int { l.count }; public subscript(index: Int) -> Element { .init(i: l[index], n: index) } }
@frozen public struct VStackLayout: Layout { @usableFromInline var _base: _VStackLayout; public var alignment: HorizontalAlignment { get { _base.alignment } set { _base.alignment = newValue } }; public var spacing: CGFloat? { get { _base.spacing } set { _base.spacing = newValue } }; public init(alignment: HorizontalAlignment = .center, spacing: CGFloat? = nil) { _base = .init(alignment: alignment, spacing: spacing) }
    public func makeCache(subviews: Subviews) -> StackCache { .init(s: Stack(true, .init(alignment, .center), spacing, subviews.l.map { $0.i })) }; public typealias AnimatableData = EmptyAnimatableData
    public func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout StackCache) -> CGSize { cache.s.size(Ask(proposal.width, proposal.height)) }
    public func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout StackCache) { cache.place(bounds, subviews) } }
@frozen public struct HStackLayout: Layout { @usableFromInline var _base: _HStackLayout; public var alignment: VerticalAlignment { get { _base.alignment } set { _base.alignment = newValue } }; public var spacing: CGFloat? { get { _base.spacing } set { _base.spacing = newValue } }; public init(alignment: VerticalAlignment = .center, spacing: CGFloat? = nil) { _base = .init(alignment: alignment, spacing: spacing) }
    public func makeCache(subviews: Subviews) -> StackCache { .init(s: Stack(false, .init(.center, alignment), spacing, subviews.l.map { $0.i })) }; public typealias AnimatableData = EmptyAnimatableData
    public func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout StackCache) -> CGSize { cache.s.size(Ask(proposal.width, proposal.height)) }
    public func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout StackCache) { cache.place(bounds, subviews) } }
@frozen public struct ZStackLayout: Layout { @usableFromInline var _base: _ZStackLayout; public var alignment: Alignment { get { _base.alignment } set { _base.alignment = newValue } }; public init(alignment: Alignment = .center) { _base = .init(alignment: alignment) }
    public func makeCache(subviews: Subviews) -> StackCache { .init(s: Stack(nil, alignment, 0, subviews.l.map { $0.i })) }; public typealias AnimatableData = EmptyAnimatableData
    public func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout StackCache) -> CGSize { cache.s.size(Ask(proposal.width, proposal.height)) }
    public func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout StackCache) { cache.place(bounds, subviews) } }
public struct StackCache { let s: Stack; func place(_ b: CGRect, _ v: LayoutSubviews) { for (x, r) in zip(v.l, s.spots(b.size)) { x.s.at[x.n] = r.offsetBy(dx: b.minX, dy: b.minY) } } }
@usableFromInline final class AnyLayoutBox { let make: (LayoutSubviews) -> Any, fit: (ProposedViewSize, LayoutSubviews, inout Any) -> CGSize, lay: (CGRect, ProposedViewSize, LayoutSubviews, inout Any) -> Void
    init<L>(_ layout: L) where L: Layout { make = { layout.makeCache(subviews: $0) }; fit = { p, s, c in var k = c as! L.Cache; let z = layout.sizeThatFits(proposal: p, subviews: s, cache: &k); c = k; return z }; lay = { b, p, s, c in var k = c as! L.Cache; layout.placeSubviews(in: b, proposal: p, subviews: s, cache: &k); c = k } } }
@frozen public struct AnyLayout: Layout { @usableFromInline var storage: AnyLayoutBox; public init<L>(_ layout: L) where L: Layout { storage = AnyLayoutBox(layout) }
    public struct Cache { var v: Any }; public typealias AnimatableData = EmptyAnimatableData
    public func makeCache(subviews: Subviews) -> Cache { .init(v: storage.make(subviews)) }
    public func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache) -> CGSize { storage.fit(proposal, subviews, &cache.v) }
    public func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache) { storage.lay(bounds, proposal, subviews, &cache.v) } }
extension View { @inlinable public func layoutValue<K>(key: K.Type, value: K.Value) -> some View where K: LayoutValueKey { return _trait(_LayoutTrait<K>.self, value) } }

// MARK: - numbers that can move

extension CGFloat: VectorArithmetic { public mutating func scale(by rhs: Double) { self *= CGFloat(rhs) }; public var magnitudeSquared: Double { Double(self * self) } }
extension Double: VectorArithmetic { public mutating func scale(by rhs: Double) { self *= rhs }; public var magnitudeSquared: Double { self * self } }
extension Float: VectorArithmetic { public mutating func scale(by rhs: Double) { self *= Float(rhs) }; public var magnitudeSquared: Double { Double(self * self) } }
@frozen public struct AnimatablePair<First, Second>: VectorArithmetic where First: VectorArithmetic, Second: VectorArithmetic { public var first: First; public var second: Second; @inlinable public init(_ first: First, _ second: Second) { self.first = first; self.second = second }
    public static var zero: Self { .init(.zero, .zero) }; public static func + (a: Self, b: Self) -> Self { .init(a.first + b.first, a.second + b.second) }; public static func - (a: Self, b: Self) -> Self { .init(a.first - b.first, a.second - b.second) }
    public mutating func scale(by rhs: Double) { first.scale(by: rhs); second.scale(by: rhs) }; public var magnitudeSquared: Double { first.magnitudeSquared + second.magnitudeSquared } }
extension Animatable where AnimatableData == EmptyAnimatableData { public static func _makeAnimatable(value: inout _GraphValue<Self>, inputs: _GraphInputs) {} }

// MARK: - more about shapes

public enum ShapeRole { case fill, stroke, separator }
public enum LayoutDirectionBehavior: Hashable { case fixed; case mirrors(in: LayoutDirection); public static var mirrors: LayoutDirectionBehavior { .mirrors(in: .rightToLeft) } }
extension Shape {
    public static var role: ShapeRole { .fill }
    public var layoutDirectionBehavior: LayoutDirectionBehavior { .mirrors }
    public func sizeThatFits(_ proposal: ProposedViewSize) -> CGSize { proposal.replacingUnspecifiedDimensions() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { _ViewOutputs(items: build(_ShapeView<Self, ForegroundStyle>(shape: view.value, style: ForegroundStyle()), inputs.cx.down("shape"))) }
    public static func _makeViewList(view: _GraphValue<Self>, inputs: _ViewListInputs) -> _ViewListOutputs { _ViewListOutputs(items: _makeView(view: view, inputs: _ViewInputs(cx: inputs.cx)).items) }
    @inlinable public func trim(from startFraction: CGFloat = 0, to endFraction: CGFloat = 1) -> some Shape { return _TrimmedShape(shape: self, startFraction: startFraction, endFraction: endFraction) }
    public func stroke<S>(_ content: S, style: StrokeStyle, antialiased: Bool = true) -> StrokeShapeView<Self, S, EmptyView> where S: ShapeStyle { .init(shape: self, style: content, strokeStyle: style, isAntialiased: antialiased, background: EmptyView()) }
    public func stroke<S>(_ content: S, lineWidth: CGFloat = 1, antialiased: Bool = true) -> StrokeShapeView<Self, S, EmptyView> where S: ShapeStyle { stroke(content, style: StrokeStyle(lineWidth: lineWidth), antialiased: antialiased) }
    @inlinable public func rotation(_ angle: Angle, anchor: UnitPoint = .center) -> RotatedShape<Self> { return RotatedShape(shape: self, angle: angle, anchor: anchor) }
    @inlinable public func offset(_ offset: CGSize) -> OffsetShape<Self> { return OffsetShape(shape: self, offset: offset) }
    @inlinable public func offset(x: CGFloat = 0, y: CGFloat = 0) -> OffsetShape<Self> { return offset(CGSize(width: x, height: y)) }
}
@frozen public struct _TrimmedShape<S>: Shape where S: Shape { public var shape: S; public var startFraction: CGFloat; public var endFraction: CGFloat; @inlinable public init(shape: S, startFraction: CGFloat = 0, endFraction: CGFloat = 1) { self.shape = shape; self.startFraction = startFraction; self.endFraction = endFraction }; public func path(in rect: CGRect) -> Path { shape.path(in: rect).trimmedPath(from: startFraction, to: endFraction) }; public typealias AnimatableData = EmptyAnimatableData }
@frozen public struct RotatedShape<Content>: Shape where Content: Shape { public var shape: Content; public var angle: Angle; public var anchor: UnitPoint; @inlinable public init(shape: Content, angle: Angle, anchor: UnitPoint = .center) { self.shape = shape; self.angle = angle; self.anchor = anchor }; public func path(in r: CGRect) -> Path { let a = anchor.at(r); return shape.path(in: r).applying(CGAffineTransform(translationX: a.x, y: a.y).rotated(by: angle.radians).translatedBy(x: -a.x, y: -a.y)) }; public typealias AnimatableData = EmptyAnimatableData }
@frozen public struct OffsetShape<Content>: Shape where Content: Shape { public var shape: Content; public var offset: CGSize; @inlinable public init(shape: Content, offset: CGSize) { self.shape = shape; self.offset = offset }; public func path(in r: CGRect) -> Path { shape.path(in: r).applying(CGAffineTransform(translationX: offset.width, y: offset.height)) }; public typealias AnimatableData = EmptyAnimatableData }
@usableFromInline final class AnyShapeBox { let f: (CGRect) -> Path; init(_ f: @escaping (CGRect) -> Path) { self.f = f } }
@frozen public struct AnyShape: Shape { @usableFromInline var storage: AnyShapeBox; public init<S>(_ shape: S) where S: Shape { storage = AnyShapeBox { shape.path(in: $0) } }; public func path(in rect: CGRect) -> Path { storage.f(rect) }; public typealias AnimatableData = EmptyAnimatableData }
@frozen public struct StrokeShapeView<Content, Style, Background>: View where Content: Shape, Style: ShapeStyle, Background: View {
    @usableFromInline var view: ModifiedContent<_ShapeView<_StrokedShape<Content>, Style>, _BackgroundModifier<Background>>
    public init(shape: Content, style: Style, strokeStyle: StrokeStyle, isAntialiased: Bool, background: Background) { view = .init(content: _ShapeView(shape: _StrokedShape(shape: shape, style: strokeStyle), style: style, fillStyle: FillStyle(antialiased: isAntialiased)), modifier: _BackgroundModifier(background: background)) }
    public typealias Body = Never; public var body: Never { fatalError() }
    public static func _makeView(view v: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { .init(items: build(v.value.view, inputs.cx.down("line"))) } }
@frozen public struct RectangleCornerRadii: Equatable { public var topLeading: CGFloat; public var bottomLeading: CGFloat; public var bottomTrailing: CGFloat; public var topTrailing: CGFloat; public init(topLeading: CGFloat = 0, bottomLeading: CGFloat = 0, bottomTrailing: CGFloat = 0, topTrailing: CGFloat = 0) { self.topLeading = topLeading; self.bottomLeading = bottomLeading; self.bottomTrailing = bottomTrailing; self.topTrailing = topTrailing } }
@frozen public struct UnevenRoundedRectangle: Shape { public var cornerRadii: RectangleCornerRadii; public var style: RoundedCornerStyle; public init(cornerRadii: RectangleCornerRadii, style: RoundedCornerStyle = .continuous) { self.cornerRadii = cornerRadii; self.style = style }
    public init(topLeadingRadius: CGFloat = 0, bottomLeadingRadius: CGFloat = 0, bottomTrailingRadius: CGFloat = 0, topTrailingRadius: CGFloat = 0, style: RoundedCornerStyle = .continuous) { self.init(cornerRadii: .init(topLeading: topLeadingRadius, bottomLeading: bottomLeadingRadius, bottomTrailing: bottomTrailingRadius, topTrailing: topTrailingRadius), style: style) }
    public func path(in r: CGRect) -> Path { let c = CGMutablePath(), m = min(r.width, r.height) / 2, k = cornerRadii; c.move(to: CGPoint(x: r.midX, y: r.minY)); for (a, b, q) in [(CGPoint(x: r.maxX, y: r.minY), CGPoint(x: r.maxX, y: r.maxY), k.topTrailing), (CGPoint(x: r.maxX, y: r.maxY), CGPoint(x: r.minX, y: r.maxY), k.bottomTrailing), (CGPoint(x: r.minX, y: r.maxY), CGPoint(x: r.minX, y: r.minY), k.bottomLeading), (CGPoint(x: r.minX, y: r.minY), CGPoint(x: r.maxX, y: r.minY), k.topLeading)] { c.addArc(tangent1End: a, tangent2End: b, radius: min(q, m)) }; c.closeSubpath(); return Path(c) }
    public typealias AnimatableData = EmptyAnimatableData }
extension Shape where Self == Rectangle { public static var rect: Rectangle { .init() } }
extension Shape where Self == Circle { public static var circle: Circle { .init() } }
extension Shape where Self == Ellipse { public static var ellipse: Ellipse { .init() } }
extension Shape where Self == Capsule { public static var capsule: Capsule { .init() }; public static func capsule(style: RoundedCornerStyle) -> Capsule { .init(style: style) } }
extension Shape where Self == RoundedRectangle { public static func rect(cornerRadius: CGFloat, style: RoundedCornerStyle = .continuous) -> RoundedRectangle { .init(cornerRadius: cornerRadius, style: style) } }
extension Path {
    public mutating func addArc(center: CGPoint, radius: CGFloat, startAngle: Angle, endAngle: Angle, clockwise: Bool, transform: CGAffineTransform = .identity) { change { $0.addArc(center: center, radius: radius, startAngle: startAngle.radians, endAngle: endAngle.radians, clockwise: clockwise, transform: transform) } }
    public mutating func addRelativeArc(center: CGPoint, radius: CGFloat, startAngle: Angle, delta: Angle, transform: CGAffineTransform = .identity) { change { $0.addRelativeArc(center: center, radius: radius, startAngle: startAngle.radians, delta: delta.radians, transform: transform) } }
    public mutating func addArc(tangent1End: CGPoint, tangent2End: CGPoint, radius: CGFloat, transform: CGAffineTransform = .identity) { change { $0.addArc(tangent1End: tangent1End, tangent2End: tangent2End, radius: radius, transform: transform) } }
    public mutating func addEllipse(in rect: CGRect, transform: CGAffineTransform = .identity) { change { $0.addEllipse(in: rect, transform: transform) } }
    public mutating func addRoundedRect(in rect: CGRect, cornerSize: CGSize, style: RoundedCornerStyle = .continuous, transform: CGAffineTransform = .identity) { change { $0.addRoundedRect(in: rect, cornerWidth: min(cornerSize.width, rect.width / 2), cornerHeight: min(cornerSize.height, rect.height / 2), transform: transform) } }
    public mutating func addPath(_ path: Path, transform: CGAffineTransform = .identity) { change { $0.addPath(path.cgPath, transform: transform) } }
    public func applying(_ transform: CGAffineTransform) -> Path { let c = CGMutablePath(); c.addPath(cgPath, transform: transform); return Path(c) }
    public func offsetBy(dx: CGFloat, dy: CGFloat) -> Path { applying(CGAffineTransform(translationX: dx, y: dy)) }
    public func contains(_ p: CGPoint, eoFill: Bool = false) -> Bool { cgPath.contains(p, using: eoFill ? .evenOdd : .winding) }
    public func strokedPath(_ style: StrokeStyle) -> Path { var p = cgPath; if !style.dash.isEmpty { p = p.copy(dashingWithPhase: style.dashPhase, lengths: style.dash) }; return Path(p.copy(strokingWithWidth: style.lineWidth, lineCap: style.lineCap, lineJoin: style.lineJoin, miterLimit: style.miterLimit)) }
    public var currentPoint: CGPoint? { isEmpty ? nil : cgPath.currentPoint }
    /// Walks along the path in short straight pieces and keeps those between the two parts of its length.
    public func trimmedPath(from: CGFloat, to: CGFloat) -> Path {
        if from <= 0 && to >= 1 { return self }; if to <= from { return Path() }
        var l: [(CGPoint, CGPoint, CGFloat)] = [], at = CGPoint.zero, start = CGPoint.zero, whole: CGFloat = 0
        func line(_ p: CGPoint) { let d = hypot(p.x - at.x, p.y - at.y); if d > 0 { l.append((at, p, d)); whole += d }; at = p }
        cgPath.applyWithBlock { e in let p = e.pointee.points; switch e.pointee.type {
            case .moveToPoint: at = p[0]; start = at
            case .addLineToPoint: line(p[0])
            case .addQuadCurveToPoint: let a = at, b = p[0], c = p[1]; for i in 1...24 { let t = CGFloat(i) / 24, u = 1 - t; line(CGPoint(x: u * u * a.x + 2 * u * t * b.x + t * t * c.x, y: u * u * a.y + 2 * u * t * b.y + t * t * c.y)) }
            case .addCurveToPoint: let a = at, b = p[0], c = p[1], d = p[2]; for i in 1...32 { let t = CGFloat(i) / 32, u = 1 - t, k = (u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t); line(CGPoint(x: k.0 * a.x + k.1 * b.x + k.2 * c.x + k.3 * d.x, y: k.0 * a.y + k.1 * b.y + k.2 * c.y + k.3 * d.y)) }
            case .closeSubpath: line(start)
            @unknown default: break } }
        let a = max(from, 0) * whole, b = min(to, 1) * whole, o = CGMutablePath(); var n: CGFloat = 0, last: CGPoint?
        for (p, q, d) in l { let s = max(a, n), e = min(b, n + d); if s < e { func on(_ v: CGFloat) -> CGPoint { let t = (v - n) / d; return CGPoint(x: p.x + (q.x - p.x) * t, y: p.y + (q.y - p.y) * t) }; let f = on(s); if last == nil || hypot(last!.x - f.x, last!.y - f.y) > 0.01 { o.move(to: f) }; last = on(e); o.addLine(to: last!) }; n += d }
        return Path(o)
    }
}
@frozen public struct RadialGradient: ShapeStyle, View { var gradient: Gradient, center: UnitPoint, startRadius: CGFloat, endRadius: CGFloat; public init(gradient: Gradient, center: UnitPoint, startRadius: CGFloat, endRadius: CGFloat) { self.gradient = gradient; self.center = center; self.startRadius = startRadius; self.endRadius = endRadius }
    public init(colors: [Color], center: UnitPoint, startRadius: CGFloat, endRadius: CGFloat) { self.init(gradient: Gradient(colors: colors), center: center, startRadius: startRadius, endRadius: endRadius) }
    public init(stops: [Gradient.Stop], center: UnitPoint, startRadius: CGFloat, endRadius: CGFloat) { self.init(gradient: Gradient(stops: stops), center: center, startRadius: startRadius, endRadius: endRadius) }
    public func _apply(to shape: inout _ShapeStyle_Shape) { let s = self; shape.fill = { x, r, p in cropped(x, r, p) { if let g = s.gradient.cg { let c = s.center.at(r); x.drawRadialGradient(g, startCenter: c, startRadius: s.startRadius, endCenter: c, endRadius: s.endRadius, options: [.drawsBeforeStartLocation, .drawsAfterEndLocation]) } } } }
    public typealias Body = Never; public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { _ViewOutputs(items: [filling(inputs.cx, AnyShapeStyle(view.value), nil)]) } }
@frozen public struct AngularGradient: ShapeStyle, View { var gradient: Gradient, center: UnitPoint, startAngle: Angle, endAngle: Angle; public init(gradient: Gradient, center: UnitPoint, startAngle: Angle = .radians(0), endAngle: Angle = .radians(0)) { self.gradient = gradient; self.center = center; self.startAngle = startAngle; self.endAngle = endAngle }
    public init(gradient: Gradient, center: UnitPoint, angle: Angle = .radians(0)) { self.init(gradient: gradient, center: center, startAngle: angle, endAngle: Angle(radians: angle.radians + 2 * .pi)) }
    public init(colors: [Color], center: UnitPoint, startAngle: Angle, endAngle: Angle) { self.init(gradient: Gradient(colors: colors), center: center, startAngle: startAngle, endAngle: endAngle) }
    public init(colors: [Color], center: UnitPoint, angle: Angle = .radians(0)) { self.init(gradient: Gradient(colors: colors), center: center, angle: angle) }
    public func _apply(to shape: inout _ShapeStyle_Shape) { let s = self; shape.fill = { x, r, p in cropped(x, r, p) { let c = s.center.at(r), far = hypot(r.width, r.height), n = 180, a = s.startAngle.radians, w = (s.endAngle.radians - a) / Double(n)
        for i in 0..<n { x.setFillColor(s.gradient.mix((CGFloat(i) + 0.5) / CGFloat(n)).cgColor); let f = a + w * Double(i), t = f + w * 1.3; x.move(to: c); x.addLine(to: CGPoint(x: c.x + far * cos(f), y: c.y + far * sin(f))); x.addLine(to: CGPoint(x: c.x + far * cos(t), y: c.y + far * sin(t))); x.closePath(); x.fillPath() } } } }
    public typealias Body = Never; public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { _ViewOutputs(items: [filling(inputs.cx, AnyShapeStyle(view.value), nil)]) } }
func cropped(_ x: CGContext, _ r: CGRect, _ p: CGPath?, _ f: () -> Void) { x.saveGState(); if let p = p { x.addPath(p); x.clip() } else { x.clip(to: r) }; f(); x.restoreGState() }
extension Gradient { func mix(_ t: CGFloat) -> NSColor { guard let f = stops.first, let l = stops.last else { return .clear }; if t <= f.location { return f.color.ns }; if t >= l.location { return l.color.ns }; for (a, b) in zip(stops, stops.dropFirst()) where t <= b.location { return a.color.ns.blended(withFraction: (t - a.location) / max(b.location - a.location, 1e-6), of: b.color.ns) ?? b.color.ns }; return l.color.ns } }
extension ShapeStyle where Self == RadialGradient { public static func radialGradient(_ gradient: Gradient, center: UnitPoint = .center, startRadius: CGFloat = 0, endRadius: CGFloat) -> RadialGradient { .init(gradient: gradient, center: center, startRadius: startRadius, endRadius: endRadius) }; public static func radialGradient(colors: [Color], center: UnitPoint = .center, startRadius: CGFloat = 0, endRadius: CGFloat) -> RadialGradient { .init(colors: colors, center: center, startRadius: startRadius, endRadius: endRadius) } }
extension ShapeStyle where Self == LinearGradient { public static func linearGradient(_ gradient: Gradient, startPoint: UnitPoint, endPoint: UnitPoint) -> LinearGradient { .init(gradient: gradient, startPoint: startPoint, endPoint: endPoint) }; public static func linearGradient(colors: [Color], startPoint: UnitPoint, endPoint: UnitPoint) -> LinearGradient { .init(colors: colors, startPoint: startPoint, endPoint: endPoint) } }
extension ShapeStyle where Self == AngularGradient { public static func angularGradient(_ gradient: Gradient, center: UnitPoint = .center, startAngle: Angle, endAngle: Angle) -> AngularGradient { .init(gradient: gradient, center: center, startAngle: startAngle, endAngle: endAngle) }; public static func conicGradient(_ gradient: Gradient, center: UnitPoint = .center, angle: Angle = .radians(0)) -> AngularGradient { .init(gradient: gradient, center: center, angle: angle) } }

// MARK: - effects

@frozen public struct _ShadowEffect: ViewModifier, Equatable { public var color: Color; public var radius: CGFloat; public var offset: CGSize; public typealias Body = Never; @inlinable public init(color: Color, radius: CGFloat, offset: CGSize) { self.color = color; self.radius = radius; self.offset = offset } }
extension _ShadowEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let b = cx.slot.keep("shade") { Box() }, s = self; return [Inside(single(inner(cx)), b) { b, _ in b.wantsLayer = true; if let l = b.layer { l.masksToBounds = false; let c = s.color.ns; l.shadowColor = c.withAlphaComponent(1).cgColor; l.shadowOpacity = Float(c.alphaComponent); l.shadowRadius = s.radius; l.shadowOffset = CGSize(width: s.offset.width, height: -s.offset.height) } }] } }
@frozen public struct _BlurEffect: ViewModifier, Equatable { public var radius: CGFloat; public var isOpaque: Bool; public typealias Body = Never; @inlinable public init(radius: CGFloat, isOpaque: Bool) { self.radius = radius; self.isOpaque = isOpaque } }
extension _BlurEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _CompositingGroupEffect: ViewModifier, Equatable { public typealias Body = Never; @inlinable public init() {} }
extension _CompositingGroupEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _SafeAreaRegionsIgnoringLayout: ViewModifier { public var regions: SafeAreaRegions; public var edges: Edge.Set; public typealias Body = Never; @inlinable init(regions: SafeAreaRegions, edges: Edge.Set) { self.regions = regions; self.edges = edges } }
extension _SafeAreaRegionsIgnoringLayout: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _SafeAreaIgnoringLayout: ViewModifier { public var edges: Edge.Set; public typealias Body = Never; @inlinable public init(edges: Edge.Set = .all) { self.edges = edges } }
extension _SafeAreaIgnoringLayout: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _AnimationModifier<Value>: ViewModifier where Value: Equatable { public var animation: Animation?; public var value: Value; public typealias Body = Never; @inlinable public init(animation: Animation?, value: Value) { self.animation = animation; self.value = value } }
extension _AnimationModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _MatchedGeometryEffect<ID>: ViewModifier where ID: Hashable { public var id: ID; public var namespace: Namespace.ID; public var args: (properties: MatchedGeometryProperties, anchor: UnitPoint, isSource: Bool); public typealias Body = Never; @inlinable public init(id: ID, namespace: Namespace.ID, properties: MatchedGeometryProperties, anchor: UnitPoint, isSource: Bool) { self.id = id; self.namespace = namespace; self.args = (properties: properties, anchor: anchor, isSource: isSource) } }
extension _MatchedGeometryEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _InsettableBackgroundShapeModifier<Style, Bounds>: ViewModifier where Style: ShapeStyle, Bounds: InsettableShape { public var style: Style; public var shape: Bounds; public var fillStyle: FillStyle; public typealias Body = Never; @inlinable public init(style: Style, shape: Bounds, fillStyle: FillStyle) { self.style = style; self.shape = shape; self.fillStyle = fillStyle } }
extension _InsettableBackgroundShapeModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let s = shape; return [Beside(single(inner(cx)), filling(cx.down("under"), AnyShapeStyle(style), { s.path(in: $0) }), .center, front: false)] } }
@frozen public struct _BackgroundShapeModifier<Style, Bounds>: ViewModifier where Style: ShapeStyle, Bounds: Shape { public var style: Style; public var shape: Bounds; public var fillStyle: FillStyle; public typealias Body = Never; @inlinable public init(style: Style, shape: Bounds, fillStyle: FillStyle) { self.style = style; self.shape = shape; self.fillStyle = fillStyle } }
extension _BackgroundShapeModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let s = shape; return [Beside(single(inner(cx)), filling(cx.down("under"), AnyShapeStyle(style), { s.path(in: $0) }), .center, front: false)] } }
@frozen public struct _OverlayStyleModifier<Style>: ViewModifier where Style: ShapeStyle { public var style: Style; public var ignoresSafeAreaEdges: Edge.Set; public typealias Body = Never; @inlinable public init(style: Style, ignoresSafeAreaEdges: Edge.Set) { self.style = style; self.ignoresSafeAreaEdges = ignoresSafeAreaEdges } }
extension _OverlayStyleModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { [Beside(single(inner(cx)), filling(cx.down("over"), AnyShapeStyle(style), nil), .center, front: true)] } }
@frozen public struct _OverlayShapeModifier<Style, Bounds>: ViewModifier where Style: ShapeStyle, Bounds: Shape { public var style: Style; public var shape: Bounds; public var fillStyle: FillStyle; public typealias Body = Never; @inlinable public init(style: Style, shape: Bounds, fillStyle: FillStyle) { self.style = style; self.shape = shape; self.fillStyle = fillStyle } }
extension _OverlayShapeModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let s = shape; return [Beside(single(inner(cx)), filling(cx.down("over"), AnyShapeStyle(style), { s.path(in: $0) }), .center, front: true)] } }
@frozen public struct _InsetViewModifier<Content_>: ViewModifier where Content_: View { @usableFromInline var content: Content_; @usableFromInline var properties: (regions: SafeAreaRegions, spacing: CGFloat?, edge: Edge, alignmentKey: AlignmentKey); public typealias Body = Never; @usableFromInline init(content: Content_, properties: (regions: SafeAreaRegions, spacing: CGFloat?, edge: Edge, alignmentKey: AlignmentKey)) { self.content = content; self.properties = properties } }
extension _InsetViewModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let m = single(inner(cx)), o = one(content, cx.down("inset")), down = properties.edge == .top || properties.edge == .bottom, first = properties.edge == .top || properties.edge == .leading, g = Wide_(m); return [Stack(down, .center, properties.spacing ?? 0, first ? [o, g] : [g, o])] } }
public enum BlendMode { case normal, multiply, screen, overlay, darken, lighten, colorDodge, colorBurn, softLight, hardLight, difference, exclusion, hue, saturation, color, luminosity, sourceAtop, destinationOver, destinationOut, plusDarker, plusLighter
    var cg: CGBlendMode { [.normal, .multiply, .screen, .overlay, .darken, .lighten, .colorDodge, .colorBurn, .softLight, .hardLight, .difference, .exclusion, .hue, .saturation, .color, .luminosity, .sourceAtop, .destinationOver, .destinationOut, .plusDarker, .plusLighter][place] }
    private var place: Int { switch self { case .normal: return 0; case .multiply: return 1; case .screen: return 2; case .overlay: return 3; case .darken: return 4; case .lighten: return 5; case .colorDodge: return 6; case .colorBurn: return 7; case .softLight: return 8; case .hardLight: return 9; case .difference: return 10; case .exclusion: return 11; case .hue: return 12; case .saturation: return 13; case .color: return 14; case .luminosity: return 15; case .sourceAtop: return 16; case .destinationOver: return 17; case .destinationOut: return 18; case .plusDarker: return 19; case .plusLighter: return 20 } } }
@frozen public struct _BlendModeEffect: ViewModifier { public var blendMode: BlendMode; public typealias Body = Never; @inlinable public init(blendMode: BlendMode) { self.blendMode = blendMode } }
extension _BlendModeEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _ContrastEffect: ViewModifier { public var amount: Double; public typealias Body = Never; @inlinable public init(amount: Double) { self.amount = amount } }
extension _ContrastEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _GrayscaleEffect: ViewModifier { public var amount: Double; public typealias Body = Never; @inlinable public init(amount: Double) { self.amount = amount } }
extension _GrayscaleEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _HueRotationEffect: ViewModifier { public var angle: Angle; public typealias Body = Never; @inlinable public init(angle: Angle) { self.angle = angle } }
extension _HueRotationEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _ColorInvertEffect: ViewModifier { public typealias Body = Never; @inlinable public init() {} }
extension _ColorInvertEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _ColorMultiplyEffect: ViewModifier { public var color: Color; public typealias Body = Never; @inlinable public init(color: Color) { self.color = color } }
extension _ColorMultiplyEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _Rotation3DEffect: ViewModifier { public var angle: Angle; public var axis: (x: CGFloat, y: CGFloat, z: CGFloat); public var anchor: UnitPoint; public var anchorZ: CGFloat; public var perspective: CGFloat; public typealias Body = Never; @inlinable public init(angle: Angle, axis: (x: CGFloat, y: CGFloat, z: CGFloat), anchor: UnitPoint = .center, anchorZ: CGFloat = 0, perspective: CGFloat = 1) { self.angle = angle; self.axis = axis; self.anchor = anchor; self.anchorZ = anchorZ; self.perspective = perspective } }
extension _Rotation3DEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
extension View {
    @inlinable public func shadow(color: Color = Color(.sRGBLinear, white: 0, opacity: 0.33), radius: CGFloat, x: CGFloat = 0, y: CGFloat = 0) -> some View { return modifier(_ShadowEffect(color: color, radius: radius, offset: CGSize(width: x, height: y))) }
    @inlinable public func blur(radius: CGFloat, opaque: Bool = false) -> some View { return modifier(_BlurEffect(radius: radius, isOpaque: opaque)) }
    @inlinable public func compositingGroup() -> some View { return modifier(_CompositingGroupEffect()) }
    public func drawingGroup(opaque: Bool = false, colorMode: ColorRenderingMode = .nonLinear) -> some View { self }
    @inlinable public func ignoresSafeArea(_ regions: SafeAreaRegions = .all, edges: Edge.Set = .all) -> some View { return modifier(_SafeAreaRegionsIgnoringLayout(regions: regions, edges: edges)) }
    @inlinable public func edgesIgnoringSafeArea(_ edges: Edge.Set) -> some View { return modifier(_SafeAreaIgnoringLayout(edges: edges)) }
    @inlinable public func animation<V>(_ animation: Animation?, value: V) -> some View where V: Equatable { return modifier(_AnimationModifier(animation: animation, value: value)) }
    @inlinable public func matchedGeometryEffect<ID>(id: ID, in namespace: Namespace.ID, properties: MatchedGeometryProperties = .frame, anchor: UnitPoint = .center, isSource: Bool = true) -> some View where ID: Hashable { return modifier(_MatchedGeometryEffect(id: id, namespace: namespace, properties: properties, anchor: anchor, isSource: isSource)) }
    @inlinable public func background<S, T>(_ style: S, in shape: T, fillStyle: FillStyle = FillStyle()) -> some View where S: ShapeStyle, T: InsettableShape { return modifier(_InsettableBackgroundShapeModifier(style: style, shape: shape, fillStyle: fillStyle)) }
    @inlinable public func overlay<S>(_ style: S, ignoresSafeAreaEdges edges: Edge.Set = .all) -> some View where S: ShapeStyle { return modifier(_OverlayStyleModifier(style: style, ignoresSafeAreaEdges: edges)) }
    @inlinable public func overlay<S, T>(_ style: S, in shape: T, fillStyle: FillStyle = FillStyle()) -> some View where S: ShapeStyle, T: Shape { return modifier(_OverlayShapeModifier(style: style, shape: shape, fillStyle: fillStyle)) }
    @inlinable public func safeAreaInset<V>(edge: VerticalEdge, alignment: HorizontalAlignment = .center, spacing: CGFloat? = nil, @ViewBuilder content: () -> V) -> some View where V: View { return modifier(_InsetViewModifier(content: content(), properties: (regions: .container, spacing: spacing, edge: Edge(rawValue: edge == .top ? 0 : 2)!, alignmentKey: alignment._key))) }
    @inlinable public func safeAreaInset<V>(edge: HorizontalEdge, alignment: VerticalAlignment = .center, spacing: CGFloat? = nil, @ViewBuilder content: () -> V) -> some View where V: View { return modifier(_InsetViewModifier(content: content(), properties: (regions: .container, spacing: spacing, edge: Edge(rawValue: edge == .leading ? 1 : 3)!, alignmentKey: alignment._key))) }
    @inlinable public func blendMode(_ blendMode: BlendMode) -> some View { return modifier(_BlendModeEffect(blendMode: blendMode)) }
    @inlinable public func contrast(_ amount: Double) -> some View { return modifier(_ContrastEffect(amount: amount)) }
    @inlinable public func grayscale(_ amount: Double) -> some View { return modifier(_GrayscaleEffect(amount: amount)) }
    @inlinable public func hueRotation(_ angle: Angle) -> some View { return modifier(_HueRotationEffect(angle: angle)) }
    @inlinable public func colorInvert() -> some View { return modifier(_ColorInvertEffect()) }
    @inlinable public func colorMultiply(_ color: Color) -> some View { return modifier(_ColorMultiplyEffect(color: color)) }
    @inlinable public func rotation3DEffect(_ angle: Angle, axis: (x: CGFloat, y: CGFloat, z: CGFloat), anchor: UnitPoint = .center, anchorZ: CGFloat = 0, perspective: CGFloat = 1) -> some View { return modifier(_Rotation3DEffect(angle: angle, axis: axis, anchor: anchor, anchorZ: anchorZ, perspective: perspective)) }
}
extension HorizontalAlignment { @usableFromInline var _key: AlignmentKey { key } }
extension VerticalAlignment { @usableFromInline var _key: AlignmentKey { key } }

// MARK: - drawing by hand

public enum ColorRenderingMode: Hashable { case nonLinear, linear, extendedLinear }
@frozen public struct GraphicsContext {
    @frozen public struct BlendMode: RawRepresentable, Equatable { public let rawValue: Int32; public init(rawValue: Int32) { self.rawValue = rawValue }; public static var normal: Self { .init(rawValue: CGBlendMode.normal.rawValue) }; public static var multiply: Self { .init(rawValue: CGBlendMode.multiply.rawValue) }; public static var screen: Self { .init(rawValue: CGBlendMode.screen.rawValue) }; public static var overlay: Self { .init(rawValue: CGBlendMode.overlay.rawValue) }; public static var darken: Self { .init(rawValue: CGBlendMode.darken.rawValue) }; public static var lighten: Self { .init(rawValue: CGBlendMode.lighten.rawValue) }; public static var clear: Self { .init(rawValue: CGBlendMode.clear.rawValue) }; public static var copy: Self { .init(rawValue: CGBlendMode.copy.rawValue) }; public static var destinationOut: Self { .init(rawValue: CGBlendMode.destinationOut.rawValue) }; public static var destinationIn: Self { .init(rawValue: CGBlendMode.destinationIn.rawValue) }; public static var sourceAtop: Self { .init(rawValue: CGBlendMode.sourceAtop.rawValue) }; public static var plusLighter: Self { .init(rawValue: CGBlendMode.plusLighter.rawValue) }; public static var difference: Self { .init(rawValue: CGBlendMode.difference.rawValue) } }
    @frozen public struct ClipOptions: OptionSet { public let rawValue: UInt32; public init(rawValue: UInt32) { self.rawValue = rawValue }; public static var inverse: Self { .init(rawValue: 1) } }
    public struct Filter { let f: (inout Held) -> Void
        public static func shadow(color: Color = Color(.sRGBLinear, white: 0, opacity: 0.33), radius: CGFloat, x: CGFloat = 0, y: CGFloat = 0, blendMode: GraphicsContext.BlendMode = .normal, options: GraphicsContext.ShadowOptions = ShadowOptions()) -> Filter { .init { $0.shade = (color.ns.cgColor, radius, CGSize(width: x, height: y)) } }
        public static func blur(radius: CGFloat, options: GraphicsContext.BlurOptions = BlurOptions()) -> Filter { .init { _ in } } }
    @frozen public struct ShadowOptions: OptionSet { public let rawValue: UInt32; public init(rawValue: UInt32) { self.rawValue = rawValue } }
    @frozen public struct BlurOptions: OptionSet { public let rawValue: UInt32; public init(rawValue: UInt32) { self.rawValue = rawValue } }
    @frozen public struct FilterOptions: OptionSet { public let rawValue: UInt32; public init(rawValue: UInt32) { self.rawValue = rawValue } }
    @frozen public struct GradientOptions: OptionSet { public let rawValue: UInt32; public init(rawValue: UInt32) { self.rawValue = rawValue } }
    struct Held { var shade: (CGColor, CGFloat, CGSize)? }
    public struct Shading { let f: (CGContext, CGRect, CGPath, EnvironmentValues) -> Void
        static func of(_ s: AnyShapeStyle) -> Shading { .init { x, _, p, _ in s.fill(x, p.boundingBoxOfPath, p) } }
        public static var foreground: Shading { .init { x, _, p, e in (e.foregroundStyle_ ?? AnyShapeStyle(e.foregroundColor ?? .primary)).fill(x, p.boundingBoxOfPath, p) } }
        public static func color(_ color: Color) -> Shading { of(AnyShapeStyle(color)) }
        public static func color(_ colorSpace: Color.RGBColorSpace = .sRGB, red: Double, green: Double, blue: Double, opacity: Double = 1) -> Shading { color(Color(colorSpace, red: red, green: green, blue: blue, opacity: opacity)) }
        public static func color(_ colorSpace: Color.RGBColorSpace = .sRGB, white: Double, opacity: Double = 1) -> Shading { color(Color(colorSpace, white: white, opacity: opacity)) }
        public static func style<S>(_ style: S) -> Shading where S: ShapeStyle { of(AnyShapeStyle(style)) }
        public static func linearGradient(_ gradient: Gradient, startPoint: CGPoint, endPoint: CGPoint, options: GradientOptions = GradientOptions()) -> Shading { .init { x, r, p, _ in cropped(x, r, p) { if let g = gradient.cg { x.drawLinearGradient(g, start: startPoint, end: endPoint, options: [.drawsBeforeStartLocation, .drawsAfterEndLocation]) } } } }
        public static func radialGradient(_ gradient: Gradient, center: CGPoint, startRadius: CGFloat, endRadius: CGFloat, options: GradientOptions = GradientOptions()) -> Shading { .init { x, r, p, _ in cropped(x, r, p) { if let g = gradient.cg { x.drawRadialGradient(g, startCenter: center, startRadius: startRadius, endCenter: center, endRadius: endRadius, options: [.drawsBeforeStartLocation, .drawsAfterEndLocation]) } } } } }
    public struct ResolvedText { let s: NSAttributedString; public var shading: Shading = .foreground; public func measure(in size: CGSize) -> CGSize { let r = s.boundingRect(with: size, options: [.usesLineFragmentOrigin]); return CGSize(width: min(r.width.rounded(.up), size.width), height: r.height.rounded(.up)) }; public func firstBaseline(in size: CGSize) -> CGFloat { measure(in: size).height * 0.8 }; public func lastBaseline(in size: CGSize) -> CGFloat { measure(in: size).height * 0.8 } }
    public struct ResolvedImage { let i: NSImage?; public var size: CGSize { i?.size ?? .zero }; public let baseline: CGFloat = 0; public var shading: Shading? }
    public struct ResolvedSymbol { let i: Item?; public var size: CGSize { i?.size(Ask(nil, nil)) ?? .zero } }
    @usableFromInline final class Storage { let x: CGContext, size: CGSize, env: EnvironmentValues, marks: [Item]; var state = State_(); init(_ x: CGContext, _ s: CGSize, _ e: EnvironmentValues, _ m: [Item]) { self.x = x; size = s; env = e; marks = m } }
    @usableFromInline var storage: Storage
    var state: State_ { get { storage.state } set { if !isKnownUniquelyReferenced(&storage) { let n = Storage(storage.x, storage.size, storage.env, storage.marks); n.state = storage.state; storage = n }; storage.state = newValue } }
    struct State_ { var opacity = 1.0, blend = CGBlendMode.normal, t = CGAffineTransform.identity, clips: [(CGPath, Bool, Bool)] = [], held = Held() }
    init(_ s: Storage) { storage = s }
    public var opacity: Double { get { state.opacity } set { state.opacity = newValue } }
    public var blendMode: BlendMode { get { .init(rawValue: state.blend.rawValue) } set { state.blend = CGBlendMode(rawValue: newValue.rawValue) ?? .normal } }
    public var environment: EnvironmentValues { storage.env }
    public var transform: CGAffineTransform { get { state.t } set { state.t = newValue } }
    public mutating func scaleBy(x: CGFloat, y: CGFloat) { state.t = state.t.scaledBy(x: x, y: y) }
    public mutating func translateBy(x: CGFloat, y: CGFloat) { state.t = state.t.translatedBy(x: x, y: y) }
    public mutating func rotate(by angle: Angle) { state.t = state.t.rotated(by: angle.radians) }
    public mutating func concatenate(_ matrix: CGAffineTransform) { state.t = matrix.concatenating(state.t) }
    public var clipBoundingRect: CGRect { CGRect(origin: .zero, size: storage.size) }
    public mutating func clip(to path: Path, style: FillStyle = FillStyle(), options: ClipOptions = ClipOptions()) { var t = state.t; if let p = path.cgPath.copy(using: &t) { state.clips.append((p, style.isEOFilled, options.contains(.inverse))) } }
    public mutating func addFilter(_ filter: Filter, options: FilterOptions = FilterOptions()) { filter.f(&state.held) }
    private func on(_ f: (CGContext) -> Void) { let x = storage.x; x.saveGState(); for (p, eo, out) in state.clips { if out { x.addRect(CGRect(origin: .zero, size: storage.size).insetBy(dx: -1e4, dy: -1e4)); x.addPath(p); x.clip(using: .evenOdd) } else { x.addPath(p); x.clip(using: eo ? .evenOdd : .winding) } }; x.concatenate(state.t); x.setAlpha(state.opacity); x.setBlendMode(state.blend); if let (c, r, o) = state.held.shade { x.setShadow(offset: CGSize(width: o.width, height: -o.height), blur: r * 2, color: c) }; f(x); x.restoreGState() }
    public func fill(_ path: Path, with shading: Shading, style: FillStyle = FillStyle()) { on { shading.f($0, clipBoundingRect, path.cgPath, storage.env) } }
    public func stroke(_ path: Path, with shading: Shading, style: StrokeStyle) { on { shading.f($0, clipBoundingRect, path.strokedPath(style).cgPath, storage.env) } }
    public func stroke(_ path: Path, with shading: Shading, lineWidth: CGFloat = 1) { stroke(path, with: shading, style: StrokeStyle(lineWidth: lineWidth)) }
    public func resolve(_ text: Text) -> ResolvedText { .init(s: text.made(storage.env)) }
    public func resolve(_ image: Image) -> ResolvedImage { .init(i: image.provider.f(storage.env)) }
    public func resolve(_ shading: Shading) -> Shading { shading }
    public func resolveSymbol<ID>(id: ID) -> ResolvedSymbol? where ID: Hashable { storage.marks.first { $0.tag == AnyHashable(id) || $0.mark == AnyHashable(id) }.map { .init(i: $0) } }
    public func draw(_ text: ResolvedText, in rect: CGRect) { on { x in paint(x) { text.s.draw(with: rect, options: [.usesLineFragmentOrigin]) } } }
    public func draw(_ text: ResolvedText, at point: CGPoint, anchor: UnitPoint = .center) { let s = text.measure(in: CGSize(width: 1e5, height: 1e5)); draw(text, in: CGRect(x: point.x - s.width * anchor.x, y: point.y - s.height * anchor.y, width: s.width + 1, height: s.height)) }
    public func draw(_ text: Text, in rect: CGRect) { draw(resolve(text), in: rect) }
    public func draw(_ text: Text, at point: CGPoint, anchor: UnitPoint = .center) { draw(resolve(text), at: point, anchor: anchor) }
    public func draw(_ image: ResolvedImage, in rect: CGRect, style: FillStyle = FillStyle()) { on { x in paint(x) { image.i?.draw(in: rect, from: .zero, operation: .sourceOver, fraction: 1, respectFlipped: true, hints: nil) } } }
    public func draw(_ image: ResolvedImage, at point: CGPoint, anchor: UnitPoint = .center) { let s = image.size; draw(image, in: CGRect(x: point.x - s.width * anchor.x, y: point.y - s.height * anchor.y, width: s.width, height: s.height)) }
    public func draw(_ image: Image, in rect: CGRect, style: FillStyle = FillStyle()) { draw(resolve(image), in: rect, style: style) }
    public func draw(_ image: Image, at point: CGPoint, anchor: UnitPoint = .center) { draw(resolve(image), at: point, anchor: anchor) }
    public func draw(_ symbol: ResolvedSymbol, at point: CGPoint, anchor: UnitPoint = .center) { let s = symbol.size; draw(symbol, in: CGRect(x: point.x - s.width * anchor.x, y: point.y - s.height * anchor.y, width: s.width, height: s.height)) }
    public func draw(_ symbol: ResolvedSymbol, in rect: CGRect) { guard let i = symbol.i else { return }; on { x in let b = Box(frame: CGRect(origin: .zero, size: rect.size)); b.canvas.begin(); i.put(b.bounds, b.canvas); b.canvas.end(); x.translateBy(x: rect.minX, y: rect.minY); paint(x) { show(b, x) } } }
    public func drawLayer(content: (inout GraphicsContext) throws -> Void) rethrows { var c = self; c.state.held = Held(); try content(&c) }
    public func withCGContext(content: (CGContext) throws -> Void) rethrows { var e: Error?; on { x in do { try content(x) } catch let k { e = k } }; if let e = e { try { throw e }() as Void } }
}
private func paint(_ x: CGContext, _ f: () -> Void) { let was = NSGraphicsContext.current; NSGraphicsContext.current = NSGraphicsContext(cgContext: x, flipped: true); f(); NSGraphicsContext.current = was }
private func show(_ v: NSView, _ x: CGContext) { v.draw(v.bounds); for k in v.subviews { x.saveGState(); x.translateBy(x: k.frame.minX, y: k.frame.minY); show(k, x); x.restoreGState() } }
final class Drawn: NSView { var paint: ((CGContext, CGSize) -> Void)? { didSet { needsDisplay = true } }; override var isFlipped: Bool { true }; override func draw(_ r: NSRect) { if let c = NSGraphicsContext.current?.cgContext { paint?(c, bounds.size) } }; override func hitTest(_ p: NSPoint) -> NSView? { nil } }
public struct Canvas<Symbols>: View where Symbols: View { public var symbols: Symbols; public var renderer: (inout GraphicsContext, CGSize) -> Void; public var isOpaque: Bool; public var colorMode: ColorRenderingMode; public var rendersAsynchronously: Bool
    public init(opaque: Bool = false, colorMode: ColorRenderingMode = .nonLinear, rendersAsynchronously: Bool = false, renderer: @escaping (inout GraphicsContext, CGSize) -> Void, @ViewBuilder symbols: () -> Symbols) { self.symbols = symbols(); self.renderer = renderer; isOpaque = opaque; self.colorMode = colorMode; self.rendersAsynchronously = rendersAsynchronously }
    public typealias Body = Never; public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let v = view.value, cx = inputs.cx, d = cx.slot.keep("drawn") { Drawn() }, m = build(v.symbols, cx.down("marks")), f = v.renderer, e = cx.env; d.paint = { x, s in var g = GraphicsContext(.init(x, s, e, m)); f(&g, s) }; return .init(items: [Leaf(d) { CGSize(width: all($0.w), height: all($0.h)) }]) } }
extension Canvas where Symbols == EmptyView { public init(opaque: Bool = false, colorMode: ColorRenderingMode = .nonLinear, rendersAsynchronously: Bool = false, renderer: @escaping (inout GraphicsContext, CGSize) -> Void) { self.init(opaque: opaque, colorMode: colorMode, rendersAsynchronously: rendersAsynchronously, renderer: renderer) { EmptyView() } } }

// MARK: - views that follow the clock

public enum TimelineScheduleMode { case normal, lowFrequency }
public protocol TimelineSchedule { typealias Mode = TimelineScheduleMode; associatedtype Entries: Sequence where Self.Entries.Element == Date; func entries(from startDate: Date, mode: Self.Mode) -> Self.Entries }
public struct PeriodicTimelineSchedule: TimelineSchedule { let a: Date, by: TimeInterval; public struct Entries: Sequence, IteratorProtocol { var n: Date; let by: TimeInterval; public mutating func next() -> Date? { let v = n; n = n.addingTimeInterval(by); return v } }; public init(from startDate: Date, by interval: TimeInterval) { a = startDate; by = interval }
    public func entries(from startDate: Date, mode: TimelineScheduleMode) -> Entries { let k = (startDate.timeIntervalSince(a) / by).rounded(.down); return Entries(n: a.addingTimeInterval(k * by), by: by) } }
public struct EveryMinuteTimelineSchedule: TimelineSchedule { public struct Entries: Sequence, IteratorProtocol { var n: Date; public mutating func next() -> Date? { let v = n; n = n.addingTimeInterval(60); return v } }; public init() {}; public func entries(from startDate: Date, mode: TimelineScheduleMode) -> Entries { Entries(n: Date(timeIntervalSinceReferenceDate: (startDate.timeIntervalSinceReferenceDate / 60).rounded(.down) * 60)) } }
public struct ExplicitTimelineSchedule<Entries>: TimelineSchedule where Entries: Sequence, Entries.Element == Date { let d: Entries; public init(_ dates: Entries) { d = dates }; public func entries(from startDate: Date, mode: TimelineScheduleMode) -> Entries { d } }
public struct AnimationTimelineSchedule: TimelineSchedule { let by: Double, off: Bool; public init(minimumInterval: Double? = nil, paused: Bool = false) { by = max(minimumInterval ?? 1 / 60, 1 / 60); off = paused }; public struct Entries: Sequence, IteratorProtocol { var n: Date; let by: Double, off: Bool; var some = false; public mutating func next() -> Date? { if off && some { return nil }; some = true; let v = n; n = n.addingTimeInterval(by); return v } }; public func entries(from start: Date, mode: TimelineScheduleMode) -> Entries { Entries(n: start, by: by, off: off) } }
extension TimelineSchedule where Self == PeriodicTimelineSchedule { public static func periodic(from startDate: Date, by interval: TimeInterval) -> PeriodicTimelineSchedule { .init(from: startDate, by: interval) } }
extension TimelineSchedule where Self == EveryMinuteTimelineSchedule { public static var everyMinute: EveryMinuteTimelineSchedule { .init() } }
extension TimelineSchedule where Self == AnimationTimelineSchedule { public static var animation: AnimationTimelineSchedule { .init() }; public static func animation(minimumInterval: Double? = nil, paused: Bool = false) -> AnimationTimelineSchedule { .init(minimumInterval: minimumInterval, paused: paused) } }
extension TimelineSchedule { public static func explicit<S>(_ dates: S) -> ExplicitTimelineSchedule<S> where Self == ExplicitTimelineSchedule<S>, S: Sequence, S.Element == Date { .init(dates) } }
public typealias TimelineViewDefaultContext = TimelineView<EveryMinuteTimelineSchedule, Never>.Context
public struct TimelineView<Schedule, Content> where Schedule: TimelineSchedule { let s: Schedule, c: (Date) -> Content
    public struct Context { public enum Cadence: Comparable { case live, seconds, minutes }; public let date: Date; public let cadence: Cadence } }
extension TimelineView: View where Content: View { public typealias Body = Never; public var body: Never { fatalError() }
    public init(_ schedule: Schedule, @ViewBuilder content: @escaping (TimelineViewDefaultContext) -> Content) { s = schedule; c = { content(.init(date: $0, cadence: .live)) } }
    @_disfavoredOverload public init(_ schedule: Schedule, @ViewBuilder content: @escaping (Context) -> Content) { s = schedule; c = { content(.init(date: $0, cadence: .live)) } }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let v = view.value, cx = inputs.cx, now = Date(); var at = now, next: Date?, n = 0; for d in v.s.entries(from: now, mode: .normal) { n += 1; if d <= now && n < 100_000 { at = d } else { next = d; break } }
        (cx.slot.kept["clock"] as? Timer)?.invalidate(); if let d = next { let h = cx.host, t = Timer(timeInterval: max(d.timeIntervalSinceNow, 1 / 60), repeats: false) { [weak h] _ in h?.invalidate() }; RunLoop.main.add(t, forMode: .common); cx.slot.kept["clock"] = t; cx.slot.gone = [{ t.invalidate() }] }
        return .init(items: build(v.c(at), cx.down("now"))) } }

// MARK: - words: dates, formats

func written(_ f: Formatter?, _ v: Any) -> String { f?.string(for: v) ?? String(describing: v) }
extension Text {
    public struct DateStyle: Equatable, Codable { let k: Int; public static let time = DateStyle(k: 0), date = DateStyle(k: 1), relative = DateStyle(k: 2), offset = DateStyle(k: 3), timer = DateStyle(k: 4)
        func said(_ d: Date) -> String { let s = Int(abs(d.timeIntervalSinceNow)); func two(_ n: Int) -> String { n < 10 ? "0\(n)" : "\(n)" }; switch k { case 0: return DateFormatter.localizedString(from: d, dateStyle: .none, timeStyle: .short); case 1: return DateFormatter.localizedString(from: d, dateStyle: .long, timeStyle: .none); case 4: return s >= 3600 ? "\(s / 3600):\(two(s / 60 % 60)):\(two(s % 60))" : "\(s / 60):\(two(s % 60))"
            default: let p = [(s / 86400, "day"), (s / 3600 % 24, "hr"), (s / 60 % 60, "min"), (s % 60, "sec")], f = p.firstIndex { $0.0 > 0 } ?? 3; let w = p[f..<min(f + 2, 4)].filter { $0.0 > 0 || f == 3 }.map { "\($0.0) \($0.1)\($0.1 == "day" && $0.0 != 1 ? "s" : "")" }.joined(separator: ", "); return k == 2 ? w : (d.timeIntervalSinceNow > 0 ? "+" : "-") + w } } }
    public init(_ date: Date, style: DateStyle) { self.init(verbatim: style.said(date)) }
    public init(_ dates: ClosedRange<Date>) { let f = DateIntervalFormatter(); f.dateStyle = .none; f.timeStyle = .short; self.init(verbatim: f.string(from: dates.lowerBound, to: dates.upperBound)) }
    public init(_ interval: DateInterval) { self.init(interval.start...interval.end) }
    public init<Subject>(_ subject: Subject, formatter: Formatter) where Subject: ReferenceConvertible { self.init(verbatim: written(formatter, subject)) }
    public init<Subject>(_ subject: Subject, formatter: Formatter) where Subject: NSObject { self.init(verbatim: written(formatter, subject)) }
    @available(macOS 12, *) public init<F>(_ input: F.FormatInput, format: F) where F: FormatStyle, F.FormatInput: Equatable, F.FormatOutput == String { self.init(verbatim: format.format(input)) }
    public init(timerInterval: ClosedRange<Date>, pauseTime: Date? = nil, countsDown: Bool = true, showsHours: Bool = true) { self.init(countsDown ? timerInterval.upperBound : timerInterval.lowerBound, style: .timer) }
}
extension LocalizedStringKey.StringInterpolation {
    mutating func words(_ s: String) { appendInterpolation(s) }
    public mutating func appendInterpolation(_ date: Date, style: Text.DateStyle) { words(style.said(date)) }
    public mutating func appendInterpolation(_ dates: ClosedRange<Date>) { let f = DateIntervalFormatter(); f.dateStyle = .none; f.timeStyle = .short; words(f.string(from: dates.lowerBound, to: dates.upperBound)) }
    public mutating func appendInterpolation<Subject>(_ subject: Subject, formatter: Formatter? = nil) where Subject: ReferenceConvertible { words(written(formatter, subject)) }
    public mutating func appendInterpolation<Subject>(_ subject: Subject, formatter: Formatter? = nil) where Subject: NSObject { words(written(formatter, subject)) }
    @available(macOS 12, *) public mutating func appendInterpolation<F>(_ input: F.FormatInput, format: F) where F: FormatStyle, F.FormatInput: Equatable, F.FormatOutput == String { words(format.format(input)) }
    public mutating func appendInterpolation(_ image: Image) { words("") }
}

// MARK: - surroundings

public enum ScenePhase: Comparable { case background, inactive, active }
public enum ControlActiveState: Equatable, CaseIterable { case key, active, inactive }
enum KPhase {}; enum KActive {}; enum KUndo {}
extension EnvironmentValues {
    public var scenePhase: ScenePhase { get { self[Key<KPhase, ScenePhase?>.self] ?? .active } set { self[Key<KPhase, ScenePhase?>.self] = newValue } }
    public var controlActiveState: ControlActiveState { get { self[Key<KActive, ControlActiveState?>.self] ?? (NSApp.isActive ? .key : .inactive) } set { self[Key<KActive, ControlActiveState?>.self] = newValue } }
    public var undoManager: UndoManager? { self[Key<KUndo, UndoManager?>.self] ?? NSApp.keyWindow?.undoManager }
}
extension EnvironmentKey { public static func _valuesEqual(_ lhs: Value, _ rhs: Value) -> Bool { false } }
extension EnvironmentKey where Value: Equatable { public static func _valuesEqual(_ lhs: Value, _ rhs: Value) -> Bool { lhs == rhs } }
public struct PreferredColorSchemeKey: PreferenceKey { public typealias Value = ColorScheme?; public static func reduce(value: inout ColorScheme?, nextValue: () -> ColorScheme?) { value = value ?? nextValue() } }
struct Dressed: ViewModifier, PlainModifier { typealias Body = Never; let s: ColorScheme?; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let h = cx.host, s = s; h.after.append { h.view?.window?.appearance = s.flatMap { NSAppearance(named: $0 == .dark ? .darkAqua : .aqua) } }; var c = cx; if let s = s { c.env.colorScheme = s }; return inner(c) } }

// MARK: - how things come and go (they come and go at once for now)

@frozen public enum TransitionPhase { case willAppear, identity, didDisappear; public var isIdentity: Bool { self == .identity }; public var value: Double { self == .willAppear ? -1 : self == .identity ? 0 : 1 } }
public struct TransitionProperties { public var hasMotion: Bool; public init(hasMotion: Bool = true) { self.hasMotion = hasMotion } }
public struct PlaceholderContentView<Value>: View { let v: AnyView; public var body: some View { v } }
public protocol Transition { associatedtype Body: View; @ViewBuilder func body(content: Self.Content, phase: TransitionPhase) -> Self.Body; static var properties: TransitionProperties { get }; typealias Content = PlaceholderContentView<Self> }
extension Transition { public static var properties: TransitionProperties { .init() }; public func combined<T>(with other: T) -> some Transition where T: Transition { Both(a: self, b: other) }; public func animation(_ animation: Animation?) -> some Transition { Both(a: self, b: IdentityTransition()) }; public func apply<V>(content: V, phase: TransitionPhase) -> some View where V: View { body(content: .init(v: AnyView(content)), phase: phase) } }
struct Both<A: Transition, B: Transition>: Transition { let a: A, b: B; func body(content: Content, phase: TransitionPhase) -> some View { content } }
public struct OpacityTransition: Transition { public init() {}; public func body(content: Content, phase: TransitionPhase) -> some View { content.opacity(phase.isIdentity ? 1 : 0) } }
public struct IdentityTransition: Transition { public init() {}; public func body(content: Content, phase: TransitionPhase) -> some View { content } }
public struct SlideTransition: Transition { public init() {}; public func body(content: Content, phase: TransitionPhase) -> some View { content } }
public struct MoveTransition: Transition { public var edge: Edge; public init(edge: Edge) { self.edge = edge }; public func body(content: Content, phase: TransitionPhase) -> some View { content } }
public struct OffsetTransition: Transition { public var offset: CGSize; public init(_ offset: CGSize) { self.offset = offset }; public func body(content: Content, phase: TransitionPhase) -> some View { content.offset(phase.isIdentity ? .zero : offset) } }
public struct ScaleTransition: Transition { public var scale: Double; public var anchor: UnitPoint; public init(_ scale: Double, anchor: UnitPoint = .center) { self.scale = scale; self.anchor = anchor }; public func body(content: Content, phase: TransitionPhase) -> some View { content.scaleEffect(phase.isIdentity ? 1 : scale, anchor: anchor) } }
public struct PushTransition: Transition { public var edge: Edge; public init(edge: Edge) { self.edge = edge }; public func body(content: Content, phase: TransitionPhase) -> some View { content } }
public struct AsymmetricTransition<Insertion, Removal>: Transition where Insertion: Transition, Removal: Transition { public var insertion: Insertion, removal: Removal; public init(insertion: Insertion, removal: Removal) { self.insertion = insertion; self.removal = removal }; public func body(content: Content, phase: TransitionPhase) -> some View { content } }
extension Transition where Self == OpacityTransition { public static var opacity: OpacityTransition { .init() } }
extension Transition where Self == IdentityTransition { public static var identity: IdentityTransition { .init() } }
extension Transition where Self == SlideTransition { public static var slide: SlideTransition { .init() } }
extension Transition where Self == MoveTransition { public static func move(edge: Edge) -> MoveTransition { .init(edge: edge) } }
extension Transition where Self == OffsetTransition { public static func offset(_ offset: CGSize) -> OffsetTransition { .init(offset) }; public static func offset(x: CGFloat = 0, y: CGFloat = 0) -> OffsetTransition { .init(CGSize(width: x, height: y)) } }
extension Transition where Self == ScaleTransition { public static var scale: ScaleTransition { .init(0) }; public static func scale(_ scale: Double, anchor: UnitPoint = .center) -> ScaleTransition { .init(scale, anchor: anchor) } }
extension Transition where Self == PushTransition { public static func push(from edge: Edge) -> PushTransition { .init(edge: edge) } }
extension Transition { public static func asymmetric<A, B>(insertion: A, removal: B) -> Self where Self == AsymmetricTransition<A, B>, A: Transition, B: Transition { .init(insertion: insertion, removal: removal) } }
extension AnyTransition { public init<T>(_ transition: T) where T: Transition { self = .opacity }; }
extension View { public func transition<T>(_ transition: T) -> some View where T: Transition { _trait(TransitionTraitKey.self, AnyTransition(transition)) } }

// MARK: - rows that can be taken out and moved

public protocol DynamicViewContent: View { associatedtype Data: Collection; var data: Self.Data { get } }
extension ForEach: DynamicViewContent where Content: View {}
extension ModifiedContent: DynamicViewContent where Content: DynamicViewContent, Modifier: ViewModifier { public var data: Content.Data { content.data } }
public struct OnDeleteTraitKey: _ViewTraitKey { public static var defaultValue: ((IndexSet) -> Void)? { nil } }
public struct OnMoveTraitKey: _ViewTraitKey { public static var defaultValue: ((IndexSet, Int) -> Void)? { nil } }
public struct OnInsertTraitKey: _ViewTraitKey { public struct Taker { let f: (Int, [NSItemProvider]) -> Void, t: [UTType] }; public static var defaultValue: Taker? { nil } }
struct RowNumber: _ViewTraitKey { static var defaultValue: Int { -1 } }
extension DynamicViewContent {
    @inlinable public func onDelete(perform action: ((IndexSet) -> Void)?) -> some DynamicViewContent { return modifier(_TraitWritingModifier<OnDeleteTraitKey>(value: action)) }
    @inlinable public func onMove(perform action: ((IndexSet, Int) -> Void)?) -> some DynamicViewContent { return modifier(_TraitWritingModifier<OnMoveTraitKey>(value: action)) }
    public func onInsert(of supportedContentTypes: [UTType], perform action: @escaping (Int, [NSItemProvider]) -> Void) -> some DynamicViewContent { modifier(_TraitWritingModifier<OnInsertTraitKey>(value: .init(f: action, t: supportedContentTypes))) }
}
extension RangeReplaceableCollection where Self: MutableCollection { public mutating func remove(atOffsets offsets: IndexSet) { var n = 0; removeAll { _ in defer { n += 1 }; return offsets.contains(n) } } }

// MARK: - dragging, dropping, pointing

final class Dropper: Box { override var solid: Bool { true }; var types: [UTType] = [], over: ((Bool) -> Void)?, got: (([NSItemProvider], CGPoint) -> Bool)?
    func say() { registerForDraggedTypes(types.map { NSPasteboard.PasteboardType($0.identifier) } + (types.contains { $0.conforms(to: .fileURL) || $0.conforms(to: .url) || $0.conforms(to: .item) } ? [.fileURL] : []) + (types.contains { $0.conforms(to: .text) } ? [.string] : [])) }
    override func draggingEntered(_ i: NSDraggingInfo) -> NSDragOperation { over?(true); return .copy }
    override func draggingExited(_ i: NSDraggingInfo?) { over?(false) }
    override func prepareForDragOperation(_ i: NSDraggingInfo) -> Bool { true }
    override func performDragOperation(_ i: NSDraggingInfo) -> Bool { over?(false); let b = i.draggingPasteboard; var l = ((b.readObjects(forClasses: [NSURL.self], options: nil) as? [NSURL]) ?? []).map { NSItemProvider(object: $0) }; if l.isEmpty, let s = b.string(forType: .string) { l = [NSItemProvider(object: s as NSString)] }; return got?(l, convert(i.draggingLocation, from: nil)) ?? false } }
struct Drops: ViewModifier, PlainModifier { typealias Body = Never; let t: [UTType], over: Binding<Bool>?, f: ([NSItemProvider], CGPoint) -> Bool; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let b = cx.slot.keep("drop") { Dropper() }, o = over; b.got = f; b.over = { o?.wrappedValue = $0 }; if b.types != t { b.types = t; b.say() }; return [Inside(single(inner(cx)), b) { _, _ in }] } }
public struct DropInfo { public let location: CGPoint; let l: [NSItemProvider]; public func itemProviders(for contentTypes: [UTType]) -> [NSItemProvider] { l.filter { p in contentTypes.contains { p.hasItemConformingToTypeIdentifier($0.identifier) } } }; public func hasItemsConforming(to contentTypes: [UTType]) -> Bool { !itemProviders(for: contentTypes).isEmpty } }
public enum DropOperation { case cancel, forbidden, copy, move, delete }
public struct DropProposal { public let operation: DropOperation; public init(operation: DropOperation) { self.operation = operation } }
public protocol DropDelegate { func validateDrop(info: DropInfo) -> Bool; func performDrop(info: DropInfo) -> Bool; func dropEntered(info: DropInfo); func dropUpdated(info: DropInfo) -> DropProposal?; func dropExited(info: DropInfo) }
extension DropDelegate { public func validateDrop(info: DropInfo) -> Bool { true }; public func dropEntered(info: DropInfo) {}; public func dropUpdated(info: DropInfo) -> DropProposal? { nil }; public func dropExited(info: DropInfo) {} }
final class Dragger: Box, NSDraggingSource { override var solid: Bool { true }; var give: (() -> NSItemProvider)?, from: NSEvent?
    func draggingSession(_ s: NSDraggingSession, sourceOperationMaskFor c: NSDraggingContext) -> NSDragOperation { .copy }
    override func mouseDown(with e: NSEvent) { from = e; super.mouseDown(with: e) }
    override func mouseDragged(with e: NSEvent) { guard let f = from, hypot(e.locationInWindow.x - f.locationInWindow.x, e.locationInWindow.y - f.locationInWindow.y) > 4, let p = give?() else { return }; from = nil
        p.loadObject(ofClass: NSString.self) { [weak self] o, _ in DispatchQueue.main.async { guard let s = self, let t = o as? NSString else { return }; let i = NSDraggingItem(pasteboardWriter: t); i.setDraggingFrame(s.bounds, contents: nil); s.beginDraggingSession(with: [i], event: f, source: s) } } } }
struct Drags: ViewModifier, PlainModifier { typealias Body = Never; let f: () -> NSItemProvider; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let b = cx.slot.keep("drag") { Dragger() }; b.give = f; return [Inside(single(inner(cx)), b) { _, _ in }] } }
@frozen public enum HoverPhase: Equatable { case active(CGPoint); case ended }
final class Follows: Box { var f: ((HoverPhase) -> Void)?, look: NSCursor?; override func updateTrackingAreas() { super.updateTrackingAreas(); for t in trackingAreas { removeTrackingArea(t) }; addTrackingArea(NSTrackingArea(rect: bounds, options: [.mouseEnteredAndExited, .mouseMoved, .activeInActiveApp, .inVisibleRect], owner: self, userInfo: nil)) }
    override func mouseMoved(with e: NSEvent) { f?(.active(convert(e.locationInWindow, from: nil))) }
    override func mouseEntered(with e: NSEvent) { f?(.active(convert(e.locationInWindow, from: nil))) }
    override func mouseExited(with e: NSEvent) { f?(.ended) }
    override func resetCursorRects() { if let c = look { addCursorRect(bounds, cursor: c) } } }
struct Following: ViewModifier, PlainModifier { typealias Body = Never; let f: ((HoverPhase) -> Void)?, look: NSCursor?; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let b = cx.slot.keep("follow") { Follows() }; b.f = f; b.look = look; return [Inside(single(inner(cx)), b) { b, _ in b.updateTrackingAreas() }] } }
public struct PointerStyle: Hashable { let k: Int; public static var `default`: Self { .init(k: 0) }; public static var link: Self { .init(k: 1) }; public static var horizontalText: Self { .init(k: 2) }; public static var verticalText: Self { .init(k: 3) }; public static var grabIdle: Self { .init(k: 4) }; public static var grabActive: Self { .init(k: 5) }; public static var rectSelection: Self { .init(k: 6) }; public static var columnResize: Self { .init(k: 7) }; public static var rowResize: Self { .init(k: 8) }; public static var zoomIn: Self { .init(k: 9) }; public static var zoomOut: Self { .init(k: 10) }
    var ns: NSCursor { switch k { case 1: return .pointingHand; case 2: return .iBeam; case 3: return .iBeamCursorForVerticalLayout; case 4: return .openHand; case 5: return .closedHand; case 6: return .crosshair; case 7: return .resizeLeftRight; case 8: return .resizeUpDown; default: return .arrow } } }
public enum MoveCommandDirection: Hashable { case up, down, left, right }
/// Keys that reach a view because something inside it has the keyboard.
final class Hears_: Box { var f: ((Int) -> Bool)?; override func keyDown(with e: NSEvent) { if f?(Int(e.keyCode)) != true { super.keyDown(with: e) } }; override func cancelOperation(_ s: Any?) { if f?(53) != true { super.cancelOperation(s) } } }
struct KeysTo: ViewModifier, PlainModifier { typealias Body = Never; let f: (Int) -> Bool; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let b = cx.slot.keep("keys") { Hears_() }; b.f = f; return [Inside(single(inner(cx)), b) { _, _ in }] } }

// MARK: - documents and files

public struct FileDocumentReadConfiguration { public let contentType: UTType; public let file: FileWrapper }
public struct FileDocumentWriteConfiguration { public let contentType: UTType; public let existingFile: FileWrapper? }
public protocol FileDocument { static var readableContentTypes: [UTType] { get }; static var writableContentTypes: [UTType] { get }; init(configuration: Self.ReadConfiguration) throws; typealias ReadConfiguration = FileDocumentReadConfiguration; func fileWrapper(configuration: Self.WriteConfiguration) throws -> FileWrapper; typealias WriteConfiguration = FileDocumentWriteConfiguration }
extension FileDocument { public static var writableContentTypes: [UTType] { readableContentTypes } }
func saving(_ w: NSWindow?, _ on: Binding<Bool>, _ t: UTType, _ n: String?, _ f: @escaping (URL) throws -> Void, _ done: @escaping (Result<URL, Error>) -> Void) { let p = NSSavePanel(); p.allowedContentTypes = [t]; if let n = n { p.nameFieldStringValue = n }; let end: (NSApplication.ModalResponse) -> Void = { r in on.wrappedValue = false; if r == .OK, let u = p.url { do { try f(u); done(.success(u)) } catch { done(.failure(error)) } } }; if let w = w { p.beginSheetModal(for: w, completionHandler: end) } else { end(p.runModal()) } }

// MARK: - what these give to every view

extension View {
    public func onDrop(of supportedContentTypes: [UTType], isTargeted: Binding<Bool>?, perform action: @escaping (_ providers: [NSItemProvider]) -> Bool) -> some View { modifier(Drops(t: supportedContentTypes, over: isTargeted) { l, _ in action(l) }) }
    public func onDrop(of supportedContentTypes: [UTType], isTargeted: Binding<Bool>?, perform action: @escaping (_ providers: [NSItemProvider], _ location: CGPoint) -> Bool) -> some View { modifier(Drops(t: supportedContentTypes, over: isTargeted, f: action)) }
    public func onDrop(of supportedContentTypes: [UTType], delegate: DropDelegate) -> some View { modifier(Drops(t: supportedContentTypes, over: nil) { l, p in let i = DropInfo(location: p, l: l); return delegate.validateDrop(info: i) && delegate.performDrop(info: i) }) }
    public func onDrop(of supportedTypes: [String], isTargeted: Binding<Bool>?, perform action: @escaping (_ providers: [NSItemProvider]) -> Bool) -> some View { modifier(Drops(t: supportedTypes.compactMap { UTType($0) }, over: isTargeted) { l, _ in action(l) }) }
    public func onDrag(_ data: @escaping () -> NSItemProvider) -> some View { modifier(Drags(f: data)) }
    public func onDrag<V>(_ data: @escaping () -> NSItemProvider, @ViewBuilder preview: () -> V) -> some View where V: View { modifier(Drags(f: data)) }
    public func onContinuousHover(coordinateSpace: some CoordinateSpaceProtocol = .local, perform action: @escaping (HoverPhase) -> Void) -> some View { modifier(Following(f: action, look: nil)) }
    @_disfavoredOverload public func onContinuousHover(coordinateSpace: CoordinateSpace = .local, perform action: @escaping (HoverPhase) -> Void) -> some View { modifier(Following(f: action, look: nil)) }
    public func pointerStyle(_ style: PointerStyle?) -> some View { modifier(Following(f: nil, look: style?.ns)) }
    public func onMoveCommand(perform action: ((_ direction: MoveCommandDirection) -> Void)?) -> some View { modifier(KeysTo { k in guard let f = action, let d = [126: MoveCommandDirection.up, 125: .down, 123: .left, 124: .right][k] else { return false }; f(d); return true }) }
    public func refreshable(action: @escaping @Sendable () async -> Void) -> some View { self }
    public func swipeActions<T>(edge: HorizontalEdge = .trailing, allowsFullSwipe: Bool = true, @ViewBuilder content: () -> T) -> some View where T: View { self }
    public func fontWeight(_ weight: Font.Weight?) -> some View { modifier(EnvChange { if let w = weight { $0.font = ($0.font ?? .body).weight(w) } }) }
    public func fontDesign(_ design: Font.Design?) -> some View { modifier(EnvChange { if design == .monospaced { let s = ($0.font ?? .body).ns.pointSize; $0.font = .system(size: s, design: .monospaced) } }) }
    public func bold(_ isActive: Bool = true) -> some View { fontWeight(isActive ? .bold : nil) }
    public func italic(_ isActive: Bool = true) -> some View { modifier(EnvChange { if isActive { $0.font = ($0.font ?? .body).italic() } }) }
    public func preferredColorScheme(_ colorScheme: ColorScheme?) -> some View { modifier(_PreferenceWritingModifier<PreferredColorSchemeKey>(value: colorScheme)) }
    public func onLongPressGesture(minimumDuration: Double = 0.5, maximumDistance: CGFloat = 10, pressing: ((Bool) -> Void)?, perform action: @escaping () -> Void) -> some View { onLongPressGesture(minimumDuration: minimumDuration, maximumDistance: maximumDistance, perform: action, onPressingChanged: pressing) }
    public func confirmationDialog<A>(_ titleKey: LocalizedStringKey, isPresented: Binding<Bool>, titleVisibility: Visibility = .automatic, @ViewBuilder actions: () -> A) -> some View where A: View { alert(titleKey, isPresented: isPresented, actions: actions) }
    public func confirmationDialog<S, A>(_ title: S, isPresented: Binding<Bool>, titleVisibility: Visibility = .automatic, @ViewBuilder actions: () -> A) -> some View where S: StringProtocol, A: View { alert(title, isPresented: isPresented, actions: actions) }
    public func confirmationDialog<A, M, T>(_ titleKey: LocalizedStringKey, isPresented: Binding<Bool>, titleVisibility: Visibility = .automatic, presenting data: T?, @ViewBuilder actions: (T) -> A, @ViewBuilder message: (T) -> M) -> some View where A: View, M: View { alert(titleKey.text(nil, nil), isPresented: isPresented, presenting: data, actions: actions, message: message) }
    public func fileExporter<D>(isPresented: Binding<Bool>, document: D?, contentType: UTType, defaultFilename: String? = nil, onCompletion: @escaping (_ result: Result<URL, Error>) -> Void) -> some View where D: FileDocument { modifier(Picks(on: isPresented) { w in guard let d = document else { isPresented.wrappedValue = false; return }; saving(w, isPresented, contentType, defaultFilename, { u in try d.fileWrapper(configuration: .init(contentType: contentType, existingFile: nil)).write(to: u, options: .atomic, originalContentsURL: nil) }, onCompletion) }) }
}
extension ModifiedContent where Modifier == AccessibilityAttachmentModifier {
    public func accessibilityHidden(_ hidden: Bool) -> ModifiedContent<Content, Modifier> { self }
    public func accessibilityIdentifier(_ identifier: String) -> ModifiedContent<Content, Modifier> { self }
    public func accessibilityLabel(_ label: Text) -> ModifiedContent<Content, Modifier> { self }
    public func accessibilityLabel(_ labelKey: LocalizedStringKey) -> ModifiedContent<Content, Modifier> { self }
    public func accessibilityLabel<S>(_ label: S) -> ModifiedContent<Content, Modifier> where S: StringProtocol { self }
    public func accessibilityValue(_ value: Text) -> ModifiedContent<Content, Modifier> { self }
    public func accessibilityValue(_ valueKey: LocalizedStringKey) -> ModifiedContent<Content, Modifier> { self }
    public func accessibilityValue<S>(_ value: S) -> ModifiedContent<Content, Modifier> where S: StringProtocol { self }
    public func accessibilityHint(_ hint: Text) -> ModifiedContent<Content, Modifier> { self }
    public func accessibilityHint(_ hintKey: LocalizedStringKey) -> ModifiedContent<Content, Modifier> { self }
    public func accessibilityHint<S>(_ hint: S) -> ModifiedContent<Content, Modifier> where S: StringProtocol { self }
    public func accessibilityAddTraits(_ traits: AccessibilityTraits) -> ModifiedContent<Content, Modifier> { self }
    public func accessibilityRemoveTraits(_ traits: AccessibilityTraits) -> ModifiedContent<Content, Modifier> { self }
    public func accessibilitySortPriority(_ sortPriority: Double) -> ModifiedContent<Content, Modifier> { self }
    public func accessibilityAction(_ actionKind: AccessibilityActionKind = .default, _ handler: @escaping () -> Void) -> ModifiedContent<Content, Modifier> { self }
}
public struct AccessibilityActionKind: Equatable { let k: Int; public static let `default` = Self(k: 0), escape = Self(k: 1), magicTap = Self(k: 2), delete = Self(k: 3), showMenu = Self(k: 4); public init(named name: Text) { k = 5 }; init(k: Int) { self.k = k } }
extension View {
    public func accessibilityIdentifier(_ identifier: String) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { modifier(AccessibilityAttachmentModifier()) }
    public func accessibilityValue(_ value: Text) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { modifier(AccessibilityAttachmentModifier()) }
    public func accessibilityValue(_ valueKey: LocalizedStringKey) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { modifier(AccessibilityAttachmentModifier()) }
    public func accessibilityValue<S>(_ value: S) -> ModifiedContent<Self, AccessibilityAttachmentModifier> where S: StringProtocol { modifier(AccessibilityAttachmentModifier()) }
    public func accessibilityHint(_ hint: Text) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { modifier(AccessibilityAttachmentModifier()) }
    public func accessibilityHint(_ hintKey: LocalizedStringKey) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { modifier(AccessibilityAttachmentModifier()) }
    public func accessibilityHint<S>(_ hint: S) -> ModifiedContent<Self, AccessibilityAttachmentModifier> where S: StringProtocol { modifier(AccessibilityAttachmentModifier()) }
    public func accessibilityRemoveTraits(_ traits: AccessibilityTraits) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { modifier(AccessibilityAttachmentModifier()) }
    public func accessibilitySortPriority(_ sortPriority: Double) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { modifier(AccessibilityAttachmentModifier()) }
    public func accessibilityAction(_ actionKind: AccessibilityActionKind = .default, _ handler: @escaping () -> Void) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { modifier(AccessibilityAttachmentModifier()) }
}
extension TextField where Label == Text { public init(_ titleKey: LocalizedStringKey, text: Binding<String>, prompt: Text?) { self.init(Text(titleKey), text, prompt) }; public init<S>(_ title: S, text: Binding<String>, prompt: Text?) where S: StringProtocol { self.init(Text(title), text, prompt) } }
struct ObjectOf<T: AnyObject>: Hashable {}
extension EnvironmentValues { subscript<T>(o: ObjectOf<T>) -> T? { get { objects[ObjectIdentifier(T.self)] as? T } set { objects[ObjectIdentifier(T.self)] = newValue } }; subscript<T>(sure o: ObjectOf<T>) -> T { guard let v = objects[ObjectIdentifier(T.self)] as? T else { fatalError("No Observable object of type \(T.self) found.") }; return v } }
@available(macOS 14, *) extension Environment { public init(_ objectType: Value.Type) where Value: AnyObject, Value: Observation.Observable { self.init(\.[sure: ObjectOf<Value>()]) }; public init<T>(_ objectType: T.Type) where Value == T?, T: AnyObject, T: Observation.Observable { self.init(\.[ObjectOf<T>()]) } }
extension ObservableObject { public static var environmentStore: WritableKeyPath<EnvironmentValues, Self?> { \EnvironmentValues[ObjectOf<Self>()] } }
