import AppKit

// MARK: - colors

public class AnyColorBox { func ns() -> NSColor { .black } }
final class NSBox_: AnyColorBox { let f: () -> NSColor; init(_ f: @escaping () -> NSColor) { self.f = f }; override func ns() -> NSColor { f() } }
@frozen public struct Color: Hashable, CustomStringConvertible {
    var provider: AnyColorBox
    public enum RGBColorSpace { case sRGB, sRGBLinear, displayP3 }
    init(_ f: @escaping () -> NSColor) { provider = NSBox_(f) }
    public init(_ color: NSColor) { self.init { color } }
    public init(nsColor: NSColor) { self.init { nsColor } }
    public init(_ colorSpace: RGBColorSpace = .sRGB, red: Double, green: Double, blue: Double, opacity: Double = 1) { self.init { NSColor(srgbRed: red, green: green, blue: blue, alpha: opacity) } }
    public init(_ colorSpace: RGBColorSpace = .sRGB, white: Double, opacity: Double = 1) { self.init { NSColor(srgbRed: white, green: white, blue: white, alpha: opacity) } }
    public init(_ name: String, bundle: Bundle? = nil) { self.init { NSColor(named: name, bundle: bundle) ?? .black } }
    public func opacity(_ opacity: Double) -> Color { let p = provider; return Color { let c = p.ns(); return c.withAlphaComponent(c.alphaComponent * opacity) } }
    var ns: NSColor { provider.ns() }
    public static func == (a: Color, b: Color) -> Bool { a.provider === b.provider || a.ns == b.ns }
    public func hash(into h: inout Hasher) { h.combine(ns) }
    public var description: String { "\(ns)" }
    public static var clear: Color { Color { .clear } }
    public static var black: Color { Color { .black } }
    public static var white: Color { Color { .white } }
    public static var gray: Color { Color { .systemGray } }
    public static var red: Color { Color { .systemRed } }
    public static var green: Color { Color { .systemGreen } }
    public static var blue: Color { Color { .systemBlue } }
    public static var orange: Color { Color { .systemOrange } }
    public static var yellow: Color { Color { .systemYellow } }
    public static var pink: Color { Color { .systemPink } }
    public static var purple: Color { Color { .systemPurple } }
    public static var primary: Color { Color { .labelColor } }
    public static var secondary: Color { Color { .secondaryLabelColor } }
    public static var accentColor: Color { Color { .controlAccentColor } }
}
extension Color: View {
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Color>, inputs: _ViewInputs) -> _ViewOutputs { _ViewOutputs(items: [filling(inputs.cx, AnyShapeStyle(view.value), nil)]) }
}
/// A view that paints.
final class Fill: NSView {
    var paint: ((CGContext, CGRect) -> Void)? { didSet { needsDisplay = true } }
    override var isFlipped: Bool { true }
    override func draw(_ r: NSRect) { if let c = NSGraphicsContext.current?.cgContext { paint?(c, bounds) } }
    override func hitTest(_ p: NSPoint) -> NSView? { nil }
}
func all(_ v: CGFloat?) -> CGFloat { v.map { $0 == .infinity ? 1e7 : $0 } ?? 10 }
func filling(_ cx: Cx, _ s: AnyShapeStyle, _ path: ((CGRect) -> Path)?, _ stroke: StrokeStyle? = nil) -> Item {
    let f = cx.slot.keep("fill") { Fill() }
    f.paint = { c, r in
        guard let path = path else { s.fill(c, r, nil); return }
        var p = path(r).cgPath; if let k = stroke { p = p.copy(strokingWithWidth: k.lineWidth, lineCap: k.lineCap, lineJoin: k.lineJoin, miterLimit: k.miterLimit) }
        s.fill(c, r, p)
    }
    return Leaf(f) { CGSize(width: all($0.w), height: all($0.h)) }
}

// MARK: - styles

public struct _ShapeStyle_Shape { var fill: ((CGContext, CGRect, CGPath?) -> Void)?; var env: EnvironmentValues? }
public protocol ShapeStyle { func _apply(to shape: inout _ShapeStyle_Shape) }
@frozen public struct AnyShapeStyle: ShapeStyle {
    @usableFromInline class Storage { func apply(_ s: inout _ShapeStyle_Shape) {} }
    final class Held<S: ShapeStyle>: Storage { let s: S; init(_ s: S) { self.s = s }; override func apply(_ x: inout _ShapeStyle_Shape) { s._apply(to: &x) } }
    @usableFromInline var storage: Storage
    public init<S>(_ style: S) where S: ShapeStyle { storage = (style as? AnyShapeStyle)?.storage ?? Held(style) }
    public func _apply(to shape: inout _ShapeStyle_Shape) { storage.apply(&shape) }
    public func _paint(_ c: CGContext, _ r: CGRect, _ p: CGPath?) { fill(c, r, p) }
    func fill(_ c: CGContext, _ r: CGRect, _ p: CGPath?) { var s = _ShapeStyle_Shape(); _apply(to: &s); s.fill?(c, r, p) }
}
private func flat(_ c: NSColor) -> (CGContext, CGRect, CGPath?) -> Void { { x, r, p in x.setFillColor(c.cgColor); if let p = p { x.addPath(p); x.fillPath() } else { x.fill(r) } } }
extension Color: ShapeStyle { public func _apply(to shape: inout _ShapeStyle_Shape) { shape.fill = flat(ns) } }
public struct SeparatorShapeStyle: ShapeStyle { public init() {}; public func _apply(to shape: inout _ShapeStyle_Shape) { shape.fill = flat(.separatorColor) } }
@frozen public struct ForegroundStyle: ShapeStyle { public init() {}; public func _apply(to shape: inout _ShapeStyle_Shape) { shape.fill = flat(.labelColor) } }
@frozen public struct BackgroundStyle: ShapeStyle { public init() {}; public func _apply(to shape: inout _ShapeStyle_Shape) { shape.fill = flat(.windowBackgroundColor) } }
@frozen public struct Gradient: Equatable {
    @frozen public struct Stop: Equatable { public var color: Color; public var location: CGFloat; public init(color: Color, location: CGFloat) { self.color = color; self.location = location } }
    public var stops: [Stop]
    public init(stops: [Stop]) { self.stops = stops }
    public init(colors: [Color]) { stops = colors.enumerated().map { Stop(color: $1, location: colors.count < 2 ? 0 : CGFloat($0) / CGFloat(colors.count - 1)) } }
    var cg: CGGradient? { CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB), colors: stops.map { $0.color.ns.cgColor } as CFArray, locations: stops.map { $0.location }) }
}
private func graded(_ g: Gradient, _ a: UnitPoint, _ b: UnitPoint) -> (CGContext, CGRect, CGPath?) -> Void { { x, r, p in
    x.saveGState(); if let p = p { x.addPath(p); x.clip() } else { x.clip(to: r) }
    if let g = g.cg { x.drawLinearGradient(g, start: a.at(r), end: b.at(r), options: [.drawsBeforeStartLocation, .drawsAfterEndLocation]) }; x.restoreGState() } }
extension Gradient: ShapeStyle { public func _apply(to shape: inout _ShapeStyle_Shape) { shape.fill = graded(self, .top, .bottom) } }
@frozen public struct UnitPoint: Hashable {
    public var x: CGFloat, y: CGFloat
    @inlinable public init() { x = 0; y = 0 }
    @inlinable public init(x: CGFloat, y: CGFloat) { self.x = x; self.y = y }
    func at(_ r: CGRect) -> CGPoint { CGPoint(x: r.minX + r.width * x, y: r.minY + r.height * y) }
    public static let zero = UnitPoint(x: 0, y: 0), center = UnitPoint(x: 0.5, y: 0.5), leading = UnitPoint(x: 0, y: 0.5), trailing = UnitPoint(x: 1, y: 0.5), top = UnitPoint(x: 0.5, y: 0), bottom = UnitPoint(x: 0.5, y: 1)
    public static let topLeading = UnitPoint(x: 0, y: 0), topTrailing = UnitPoint(x: 1, y: 0), bottomLeading = UnitPoint(x: 0, y: 1), bottomTrailing = UnitPoint(x: 1, y: 1)
}
@frozen public struct LinearGradient: ShapeStyle, View {
    var gradient: Gradient, startPoint: UnitPoint, endPoint: UnitPoint
    public init(gradient: Gradient, startPoint: UnitPoint, endPoint: UnitPoint) { self.gradient = gradient; self.startPoint = startPoint; self.endPoint = endPoint }
    public init(colors: [Color], startPoint: UnitPoint, endPoint: UnitPoint) { self.init(gradient: Gradient(colors: colors), startPoint: startPoint, endPoint: endPoint) }
    public func _apply(to shape: inout _ShapeStyle_Shape) { shape.fill = graded(gradient, startPoint, endPoint) }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { _ViewOutputs(items: [filling(inputs.cx, AnyShapeStyle(view.value), nil)]) }
}
@frozen public struct StrokeStyle: Equatable {
    public var lineWidth: CGFloat, lineCap: CGLineCap, lineJoin: CGLineJoin, miterLimit: CGFloat, dash: [CGFloat], dashPhase: CGFloat
    public init(lineWidth: CGFloat = 1, lineCap: CGLineCap = .butt, lineJoin: CGLineJoin = .miter, miterLimit: CGFloat = 10, dash: [CGFloat] = [], dashPhase: CGFloat = 0) { self.lineWidth = lineWidth; self.lineCap = lineCap; self.lineJoin = lineJoin; self.miterLimit = miterLimit; self.dash = dash; self.dashPhase = dashPhase }
}
@frozen public struct FillStyle: Equatable { public var isEOFilled: Bool; public var isAntialiased: Bool; @inlinable public init(eoFill: Bool = false, antialiased: Bool = true) { isEOFilled = eoFill; isAntialiased = antialiased } }

// MARK: - shapes

@frozen public struct Path: Equatable {
    @usableFromInline final class Lines { let cg: CGMutablePath; init(_ c: CGMutablePath) { cg = c } }
    @usableFromInline @frozen enum Storage { case empty; case rect(CGRect); case lines(Lines) }
    @usableFromInline var storage: Storage
    public init() { storage = .empty }
    private init(_ f: (CGMutablePath) -> Void) { let c = CGMutablePath(); f(c); storage = .lines(Lines(c)) }
    public init(_ path: CGPath) { self.init { (c: CGMutablePath) in c.addPath(path) } }
    public init(_ rect: CGRect) { storage = .rect(rect) }
    public init(ellipseIn rect: CGRect) { self.init { (c: CGMutablePath) in c.addEllipse(in: rect) } }
    public init(roundedRect rect: CGRect, cornerRadius: CGFloat, style: RoundedCornerStyle = .continuous) { let k = max(0, min(cornerRadius, min(rect.width, rect.height) / 2)); self.init { (c: CGMutablePath) in c.addRoundedRect(in: rect, cornerWidth: k, cornerHeight: k) } }
    public init(_ callback: (inout Path) -> Void) { self.init(); callback(&self) }
    public var cgPath: CGPath { switch storage { case .empty: return CGMutablePath(); case .rect(let r): return CGPath(rect: r, transform: nil); case .lines(let l): return l.cg } }
    public var isEmpty: Bool { cgPath.isEmpty }
    mutating func change(_ f: (CGMutablePath) -> Void) { add(f) }
    private mutating func add(_ f: (CGMutablePath) -> Void) { let c = cgPath.mutableCopy()!; f(c); storage = .lines(Lines(c)) }
    public mutating func move(to p: CGPoint) { add { $0.move(to: p) } }
    public mutating func addLine(to p: CGPoint) { add { $0.addLine(to: p) } }
    public mutating func addLines(_ lines: [CGPoint]) { add { $0.addLines(between: lines) } }
    public mutating func addRect(_ rect: CGRect) { add { $0.addRect(rect) } }
    public mutating func addQuadCurve(to p: CGPoint, control: CGPoint) { add { $0.addQuadCurve(to: p, control: control) } }
    public mutating func addCurve(to p: CGPoint, control1: CGPoint, control2: CGPoint) { add { $0.addCurve(to: p, control1: control1, control2: control2) } }
    public mutating func closeSubpath() { add { $0.closeSubpath() } }
    public var boundingRect: CGRect { cgPath.boundingBoxOfPath }
    public static func == (a: Path, b: Path) -> Bool { a.cgPath == b.cgPath }
}
public protocol Animatable { associatedtype AnimatableData: VectorArithmetic; var animatableData: AnimatableData { get set }; static func _makeAnimatable(value: inout _GraphValue<Self>, inputs: _GraphInputs) }
extension Animatable { public static func _makeAnimatable(value: inout _GraphValue<Self>, inputs: _GraphInputs) {} }
public protocol VectorArithmetic: AdditiveArithmetic { mutating func scale(by rhs: Double); var magnitudeSquared: Double { get } }
@frozen public struct EmptyAnimatableData: VectorArithmetic { public init() {}; public static var zero: EmptyAnimatableData { .init() }; public static func + (a: Self, b: Self) -> Self { a }; public static func - (a: Self, b: Self) -> Self { a }; public mutating func scale(by rhs: Double) {}; public var magnitudeSquared: Double { 0 } }
extension Animatable where AnimatableData == EmptyAnimatableData { public var animatableData: EmptyAnimatableData { get { .init() } set {} } }
public protocol Shape: Animatable, View { func path(in rect: CGRect) -> Path; static var role: ShapeRole { get }; var layoutDirectionBehavior: LayoutDirectionBehavior { get }; func sizeThatFits(_ proposal: ProposedViewSize) -> CGSize }
extension Shape where AnimatableData == EmptyAnimatableData {}
extension Shape {
    public var body: _ShapeView<Self, ForegroundStyle> { _ShapeView(shape: self, style: ForegroundStyle()) }
    public func fill<S>(_ content: S, style: FillStyle = FillStyle()) -> some View where S: ShapeStyle { _ShapeView(shape: self, style: content, fillStyle: style) }
}
@frozen public struct _ShapeView<Content, Style>: View where Content: Shape, Style: ShapeStyle {
    public var shape: Content, style: Style, fillStyle: FillStyle
    @inlinable public init(shape: Content, style: Style, fillStyle: FillStyle = FillStyle()) { self.shape = shape; self.style = style; self.fillStyle = fillStyle }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        let v = view.value, cx = inputs.cx; var s = AnyShapeStyle(v.style); if v.style is ForegroundStyle, let c = cx.env.foregroundStyle_ ?? cx.env.foregroundColor.map({ AnyShapeStyle($0) }) { s = c }
        return _ViewOutputs(items: [filling(cx, s, { v.shape.path(in: $0) })])
    }
}
public enum RoundedCornerStyle { case circular, continuous }
@frozen public struct Rectangle: Shape { @inlinable public init() {}; public func path(in rect: CGRect) -> Path { Path(rect) }; public typealias AnimatableData = EmptyAnimatableData }
@frozen public struct Circle: Shape { @inlinable public init() {}; public func path(in r: CGRect) -> Path { let d = min(r.width, r.height); return Path(ellipseIn: CGRect(x: r.midX - d / 2, y: r.midY - d / 2, width: d, height: d)) }; public typealias AnimatableData = EmptyAnimatableData }
@frozen public struct Ellipse: Shape { @inlinable public init() {}; public func path(in rect: CGRect) -> Path { Path(ellipseIn: rect) }; public typealias AnimatableData = EmptyAnimatableData }
@frozen public struct Capsule: Shape { public var style: RoundedCornerStyle; @inlinable public init(style: RoundedCornerStyle = .continuous) { self.style = style }; public func path(in r: CGRect) -> Path { Path(roundedRect: r, cornerRadius: min(r.width, r.height) / 2) }; public typealias AnimatableData = EmptyAnimatableData }
@frozen public struct RoundedRectangle: Shape {
    public var cornerSize: CGSize
    public var style: RoundedCornerStyle
    @inlinable public init(cornerSize: CGSize, style: RoundedCornerStyle = .continuous) { self.cornerSize = cornerSize; self.style = style }
    @inlinable public init(cornerRadius: CGFloat, style: RoundedCornerStyle = .continuous) { self.init(cornerSize: CGSize(width: cornerRadius, height: cornerRadius), style: style) }
    public func path(in rect: CGRect) -> Path { Path(roundedRect: rect, cornerRadius: cornerSize.width) }
    public typealias AnimatableData = EmptyAnimatableData
}

// MARK: - effects

@frozen public struct _BackgroundStyleModifier<Style>: ViewModifier where Style: ShapeStyle { public var style: Style; public var ignoresSafeAreaEdges: Edge.Set; public typealias Body = Never; @inlinable public init(style: Style, ignoresSafeAreaEdges: Edge.Set) { self.style = style; self.ignoresSafeAreaEdges = ignoresSafeAreaEdges } }
extension _BackgroundStyleModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let i = single(inner(cx)); return [Beside(i, filling(cx.down("under"), AnyShapeStyle(style), nil), .center, front: false)] } }
@frozen public struct _ClipEffect<ClipShape>: ViewModifier where ClipShape: Shape { public var shape: ClipShape; public var style: FillStyle; public typealias Body = Never; @inlinable public init(shape: ClipShape, style: FillStyle = FillStyle()) { self.shape = shape; self.style = style } }
extension _ClipEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] {
    let i = single(inner(cx)), b = cx.slot.keep("clip") { Box() }, s = shape
    return [Inside(i, b) { b, r in b.wantsLayer = true; if let q = s as? RoundedRectangle { b.layer?.cornerRadius = min(q.cornerSize.width, r.height / 2, r.width / 2) } else if s is Circle || s is Capsule { b.layer?.cornerRadius = min(r.width, r.height) / 2 }; b.layer?.masksToBounds = true }] } }
@frozen public struct _ScaleEffect: ViewModifier { public var scale: CGSize; public var anchor: UnitPoint; public typealias Body = Never; @inlinable public init(scale: CGSize, anchor: UnitPoint = .center) { self.scale = scale; self.anchor = anchor } }
extension _ScaleEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] {
    let b = cx.slot.keep("scale") { Box() }, s = scale, a = anchor
    return [Inside(single(inner(cx)), b) { b, r in b.setFrameOrigin(NSPoint(x: r.minX + r.width * (1 - s.width) * a.x, y: r.minY + r.height * (1 - s.height) * a.y)); b.setFrameSize(NSSize(width: r.width * s.width, height: r.height * s.height)); b.setBoundsSize(r.size) }] } }
@frozen public struct _OpacityEffect: ViewModifier { public var opacity: Double; public typealias Body = Never; @inlinable public init(opacity: Double) { self.opacity = opacity } }
extension _OpacityEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let b = cx.slot.keep("fade") { Box() }, o = opacity; return [Inside(single(inner(cx)), b) { b, _ in b.alphaValue = o }] } }
@frozen public struct _OffsetEffect: ViewModifier { public var offset: CGSize; public typealias Body = Never; @inlinable public init(offset: CGSize) { self.offset = offset } }
final class Moved: Around { let o: CGSize; init(_ i: Item, _ o: CGSize) { self.o = o; super.init(i) }; override func put(_ r: CGRect, _ c: Sheaf) { inner.put(r.offsetBy(dx: o.width, dy: o.height), c) } }
extension _OffsetEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx).map { Moved($0, offset) } } }
extension View {
    public func background<S>(_ style: S, ignoresSafeAreaEdges edges: Edge.Set = .all) -> some View where S: ShapeStyle { modifier(_BackgroundStyleModifier(style: style, ignoresSafeAreaEdges: edges)) }
    public func tint(_ tint: Color?) -> some View { environment(\.tintColor, tint) }
    public func accentColor(_ accentColor: Color?) -> some View { environment(\.tintColor, accentColor) }
    public func clipShape<S>(_ shape: S, style: FillStyle = FillStyle()) -> some View where S: Shape { modifier(_ClipEffect(shape: shape, style: style)) }
    public func cornerRadius(_ radius: CGFloat, antialiased: Bool = true) -> some View { clipShape(RoundedRectangle(cornerRadius: radius)) }
    public func clipped(antialiased: Bool = false) -> some View { clipShape(Rectangle()) }
    public func scaleEffect(_ scale: CGSize, anchor: UnitPoint = .center) -> some View { modifier(_ScaleEffect(scale: scale, anchor: anchor)) }
    public func scaleEffect(_ s: CGFloat, anchor: UnitPoint = .center) -> some View { scaleEffect(CGSize(width: s, height: s), anchor: anchor) }
    public func opacity(_ opacity: Double) -> some View { modifier(_OpacityEffect(opacity: opacity)) }
    public func offset(_ offset: CGSize) -> some View { modifier(_OffsetEffect(offset: offset)) }
    public func offset(x: CGFloat = 0, y: CGFloat = 0) -> some View { offset(CGSize(width: x, height: y)) }
}

// MARK: - animation: everything jumps to its end for now

@frozen public struct Animation: Equatable { @usableFromInline class Box_ {}; @usableFromInline var box: Box_; init() { box = Box_() }; public static func == (a: Animation, b: Animation) -> Bool { a.box === b.box }
    public static let `default` = Animation(), linear = Animation(), easeIn = Animation(), easeOut = Animation(), easeInOut = Animation()
    public static func linear(duration: Double) -> Animation { .linear }; public static func easeIn(duration: Double) -> Animation { .linear }; public static func easeOut(duration: Double) -> Animation { .linear }; public static func easeInOut(duration: Double) -> Animation { .linear }
    public static func spring(response: Double = 0.55, dampingFraction: Double = 0.825, blendDuration: Double = 0) -> Animation { .linear } }
public func withAnimation<Result>(_ animation: Animation? = .default, _ body: () throws -> Result) rethrows -> Result { try body() }
public func withTransaction<Result>(_ transaction: Transaction, _ body: () throws -> Result) rethrows -> Result { try body() }
public struct AnimationCompletionCriteria: Hashable { let k: Int; public static let logicallyComplete = Self(k: 0), removed = Self(k: 1) }
public func withAnimation<Result>(_ animation: Animation? = .default, completionCriteria: AnimationCompletionCriteria = .logicallyComplete, _ body: () throws -> Result, completion: @escaping () -> Void) rethrows -> Result { let r = try body(); DispatchQueue.main.async { completion() }; return r }
extension Animation { public func speed(_ speed: Double) -> Animation { self }; public func delay(_ delay: Double) -> Animation { self }; public func repeatCount(_ repeatCount: Int, autoreverses: Bool = true) -> Animation { self }; public func repeatForever(autoreverses: Bool = true) -> Animation { self } }
extension View { @_disfavoredOverload public func animation(_ animation: Animation?) -> some View { modifier(_TransactionModifier(transform: { _ in })) } }

// MARK: - fonts

public class AnyFontBox { func ns(_ e: EnvironmentValues) -> NSFont { .systemFont(ofSize: 13) } }
final class FontBox: AnyFontBox { let f: () -> NSFont; init(_ f: @escaping () -> NSFont) { self.f = f }; override func ns(_ e: EnvironmentValues) -> NSFont { f() } }
@frozen public struct Font: Hashable {
    var provider: AnyFontBox
    init(_ f: @escaping () -> NSFont) { provider = FontBox(f) }
    var ns: NSFont { provider.ns(EnvironmentValues()) }
    public static func == (a: Font, b: Font) -> Bool { a.provider === b.provider || a.ns == b.ns }
    public func hash(into h: inout Hasher) { h.combine(ns) }
    public enum Design: Hashable { case `default`, serif, rounded, monospaced }
    @frozen public struct Weight: Hashable {
        var value: CGFloat
        public static let ultraLight = Weight(value: -0.8), thin = Weight(value: -0.6), light = Weight(value: -0.4), regular = Weight(value: 0), medium = Weight(value: 0.23), semibold = Weight(value: 0.3), bold = Weight(value: 0.4), heavy = Weight(value: 0.56), black = Weight(value: 0.62)
        var ns: NSFont.Weight { NSFont.Weight(value) }
    }
    public enum TextStyle: CaseIterable { case largeTitle, title, title2, title3, headline, subheadline, body, callout, footnote, caption, caption2 }
    static func made(_ size: CGFloat, _ w: NSFont.Weight, _ d: Design) -> Font { Font { d == .monospaced ? NSFont(name: "Menlo", size: size) ?? .systemFont(ofSize: size, weight: w) : .systemFont(ofSize: size, weight: w) } }
    public static func system(size: CGFloat, weight: Weight = .regular, design: Design = .default) -> Font { made(size, weight.ns, design) }
    @available(macOS 13, *) @_disfavoredOverload public static func system(size: CGFloat, weight: Weight? = nil, design: Design? = nil) -> Font { made(size, (weight ?? .regular).ns, design ?? .default) }
    public static func system(_ style: TextStyle, design: Design = .default) -> Font { let (s, w) = sizes(style); return made(s, w, design) }
    public static func custom(_ name: String, size: CGFloat) -> Font { Font { NSFont(name: name, size: size) ?? .systemFont(ofSize: size) } }
    public init(_ font: CTFont) { self.init { font as NSFont } }
    private static func sizes(_ s: TextStyle) -> (CGFloat, NSFont.Weight) { switch s { case .largeTitle: return (26, .regular); case .title: return (22, .regular); case .title2: return (17, .regular); case .title3: return (15, .regular); case .headline: return (13, .bold); case .subheadline: return (11, .regular); case .body: return (13, .regular); case .callout: return (12, .regular); case .footnote, .caption: return (10, .regular); case .caption2: return (10, .medium) } }
    public static let largeTitle = system(.largeTitle), title = system(.title), title2 = system(.title2), title3 = system(.title3), headline = system(.headline), subheadline = system(.subheadline), body = system(.body), callout = system(.callout), footnote = system(.footnote), caption = system(.caption), caption2 = system(.caption2)
    public func weight(_ w: Weight) -> Font { let p = provider; return Font { .systemFont(ofSize: p.ns(EnvironmentValues()).pointSize, weight: w.ns) } }
    public func bold() -> Font { weight(.bold) }
    public func italic() -> Font { let p = provider; return Font { NSFontManager.shared.convert(p.ns(EnvironmentValues()), toHaveTrait: .italicFontMask) } }
    public func monospacedDigit() -> Font { let p = provider; return Font { .monospacedDigitSystemFont(ofSize: p.ns(EnvironmentValues()).pointSize, weight: .regular) } }
}

// MARK: - text

@frozen public struct LocalizedStringKey: Equatable, ExpressibleByStringInterpolation {
    var key: String
    var hasFormatting: Bool = false
    var arguments: [FormatArgument] = []
    @usableFromInline struct FormatArgument: Equatable { var v: CVarArg; @usableFromInline static func == (a: Self, b: Self) -> Bool { "\(a.v)" == "\(b.v)" } }
    public init(_ value: String) { key = value }
    public init(stringLiteral value: String) { key = value }
    public init(stringInterpolation: StringInterpolation) { key = stringInterpolation.key; arguments = stringInterpolation.a; hasFormatting = true }
    public struct StringInterpolation: StringInterpolationProtocol {
        var key = "", a: [FormatArgument] = []
        public init(literalCapacity: Int, interpolationCount: Int) {}
        public mutating func appendLiteral(_ literal: String) { key += literal.replacingOccurrences(of: "%", with: "%%") }
        public mutating func appendInterpolation(_ string: String) { key += "%@"; a.append(.init(v: string as NSString)) }
        public mutating func appendInterpolation<T>(_ value: T) where T: _FormatSpecifiable { key += value._specifier; a.append(.init(v: value._arg)) }
    }
    public var _plain: String { text(nil, nil) }
    func text(_ table: String?, _ b: Bundle?) -> String { let s = (b ?? .main).localizedString(forKey: key, value: key, table: table); return hasFormatting ? String(format: s, arguments: arguments.map { $0.v }) : s }
}
public protocol _FormatSpecifiable: Equatable { associatedtype _Arg: CVarArg; var _arg: _Arg { get }; var _specifier: String { get } }
extension Int: _FormatSpecifiable { public var _arg: Int64 { Int64(self) }; public var _specifier: String { "%lld" } }
extension Double: _FormatSpecifiable { public var _arg: Double { self }; public var _specifier: String { "%lf" } }
public class AnyTextStorage { func text() -> NSAttributedString { NSAttributedString() } }
final class Keyed: AnyTextStorage { let k: LocalizedStringKey, t: String?, b: Bundle?; init(_ k: LocalizedStringKey, _ t: String?, _ b: Bundle?) { self.k = k; self.t = t; self.b = b }; override func text() -> NSAttributedString { marked(k.text(t, b)) } }
/// Words from an app may carry marks for bold, slanted, code, struck out and links. The looks are settled once the font is known.
let strong = NSAttributedString.Key("SimpleStrong"), slanted = NSAttributedString.Key("SimpleSlanted"), coded = NSAttributedString.Key("SimpleCoded")
func marked(_ t: String) -> NSAttributedString { if !t.contains(where: { "*_`~[".contains($0) }) { return NSAttributedString(string: t) }; return piece(Array(t)) }
private func piece(_ c: [Character]) -> NSMutableAttributedString {
    let o = NSMutableAttributedString(); var plain = "", i = 0
    func flush() { if !plain.isEmpty { o.append(NSAttributedString(string: plain)); plain = "" } }
    func word(_ k: Int) -> Bool { c.indices.contains(k) && (c[k].isLetter || c[k].isNumber) }
    func end(_ m: [Character], _ from: Int) -> Int? { var k = from; while k + m.count <= c.count { if Array(c[k..<k + m.count]) == m, k > from, !c[k - 1].isWhitespace, m[0] != "_" || !word(k + m.count) { return k }; k += 1 }; return nil }
    func add(_ inner: NSMutableAttributedString, _ k: NSAttributedString.Key, _ v: Any) { flush(); inner.addAttribute(k, value: v, range: NSRange(location: 0, length: inner.length)); o.append(inner) }
    loop: while i < c.count {
        if c[i] == "\\", i + 1 < c.count, "*_`~[]\\".contains(c[i + 1]) { plain.append(c[i + 1]); i += 2; continue }
        for (m, k) in [("**", strong), ("__", strong), ("~~", .strikethroughStyle), ("`", coded), ("*", slanted), ("_", slanted)] as [(String, NSAttributedString.Key)] { let m = Array(m)
            if i + m.count < c.count, Array(c[i..<i + m.count]) == m, !c[i + m.count].isWhitespace, m[0] != "_" || !word(i - 1), let e = end(m, i + m.count) { let body = Array(c[i + m.count..<e]); add(k == coded ? NSMutableAttributedString(string: String(body)) : piece(body), k, 1); i = e + m.count; continue loop } }
        if c[i] == "[", let e = c[i...].firstIndex(of: "]"), e > i + 1, e + 1 < c.count, c[e + 1] == "(", let f = c[e...].firstIndex(of: ")"), let u = URL(string: String(c[e + 2..<f])) { let t = piece(Array(c[i + 1..<e])); t.addAttribute(.foregroundColor, value: NSColor.linkColor, range: NSRange(location: 0, length: t.length)); add(t, .link, u); i = f + 1; continue }
        plain.append(c[i]); i += 1
    }
    flush(); return o
}
final class Joined: AnyTextStorage { let a: Text, b: Text; init(_ a: Text, _ b: Text) { self.a = a; self.b = b }; override func text() -> NSAttributedString { let s = NSMutableAttributedString(attributedString: a.made(nil)); s.append(b.made(nil)); return s } }
final class Ready: AnyTextStorage { let s: NSAttributedString; init(_ s: NSAttributedString) { self.s = s }; override func text() -> NSAttributedString { s } }
public class AnyTextModifier { func change(_ a: inout [NSAttributedString.Key: Any]) {} }
final class Line: AnyTextModifier { let k: NSAttributedString.Key; init(_ k: NSAttributedString.Key) { self.k = k }; override func change(_ a: inout [NSAttributedString.Key: Any]) { a[k] = 1 } }
@frozen public struct Text: Equatable {
    @usableFromInline @frozen enum Storage { case verbatim(String); case anyTextStorage(AnyTextStorage) }
    @usableFromInline @frozen enum Modifier { case color(Color?); case font(Font?); case italic; case weight(Font.Weight?); case kerning(CGFloat); case tracking(CGFloat); case baseline(CGFloat); case rounded; case anyTextModifier(AnyTextModifier) }
    @usableFromInline var storage: Storage
    @usableFromInline var modifiers: [Modifier] = []
    public enum TruncationMode { case head, tail, middle }
    public init(verbatim content: String) { storage = .verbatim(content) }
    public init<S>(_ content: S) where S: StringProtocol { storage = .verbatim(String(content)) }
    public init(_ key: LocalizedStringKey, tableName: String? = nil, bundle: Bundle? = nil, comment: StaticString? = nil) { storage = .anyTextStorage(Keyed(key, tableName, bundle)) }
    init(_ s: AnyTextStorage) { storage = .anyTextStorage(s) }
    private func with(_ m: Modifier) -> Text { var t = self; t.modifiers.append(m); return t }
    public func foregroundColor(_ color: Color?) -> Text { with(.color(color)) }
    public func font(_ font: Font?) -> Text { with(.font(font)) }
    public func fontWeight(_ weight: Font.Weight?) -> Text { with(.weight(weight)) }
    public func bold() -> Text { with(.weight(.bold)) }
    public func italic() -> Text { with(.italic) }
    public func kerning(_ kerning: CGFloat) -> Text { with(.kerning(kerning)) }
    public func tracking(_ tracking: CGFloat) -> Text { with(.tracking(tracking)) }
    public func underline(_ active: Bool = true, color: Color? = nil) -> Text { active ? with(.anyTextModifier(Line(.underlineStyle))) : self }
    public func strikethrough(_ active: Bool = true, color: Color? = nil) -> Text { active ? with(.anyTextModifier(Line(.strikethroughStyle))) : self }
    public static func + (lhs: Text, rhs: Text) -> Text { Text(Joined(lhs, rhs)) }
    public static func == (a: Text, b: Text) -> Bool { a.made(nil) == b.made(nil) }
    func made(_ e: EnvironmentValues?) -> NSAttributedString {
        var a: [NSAttributedString.Key: Any] = [:]; var f = e.map { ($0.font ?? .body).ns }, color = e.map { $0.foregroundColor ?? .primary }
        for m in modifiers { switch m {
            case .color(let c): if let c = c { color = c }
            case .font(let n): if let n = n { f = n.ns }
            case .italic: f = NSFontManager.shared.convert(f ?? .systemFont(ofSize: 13), toHaveTrait: .italicFontMask)
            case .weight(let w): if let w = w { f = .systemFont(ofSize: f?.pointSize ?? 13, weight: w.ns) }
            case .kerning(let k), .tracking(let k): a[.kern] = k
            case .baseline(let b): a[.baselineOffset] = b
            case .rounded: break
            case .anyTextModifier(let x): x.change(&a)
        } }
        if let f = f { a[.font] = f }; if let c = color { a[.foregroundColor] = e?.isEnabled == false ? NSColor.disabledControlTextColor : c.ns }
        if let e = e { let p = NSMutableParagraphStyle(); p.alignment = [.leading: .left, .center: .center, .trailing: .right][e.multilineTextAlignment]!; p.lineSpacing = e.lineSpacing; a[.paragraphStyle] = p }
        let s: NSAttributedString; switch storage { case .verbatim(let t): s = NSAttributedString(string: t); case .anyTextStorage(let t): s = t.text() }
        let o = NSMutableAttributedString(string: s.string, attributes: a); s.enumerateAttributes(in: NSRange(location: 0, length: s.length)) { k, r, _ in if k.isEmpty { return }; o.addAttributes(k, range: r); if k[strong] == nil && k[slanted] == nil && k[coded] == nil { return }
            var g = (k[.font] as? NSFont) ?? f ?? .systemFont(ofSize: 13); if k[coded] != nil { g = .monospacedSystemFont(ofSize: g.pointSize, weight: .regular) }; if k[strong] != nil { g = .systemFont(ofSize: g.pointSize, weight: .bold) }; if k[slanted] != nil { g = NSFontManager.shared.convert(g, toHaveTrait: .italicFontMask) }; o.addAttribute(.font, value: g, range: r) }
        return o
    }
}
/// Words on the screen.
final class Words: NSView { var sizes: [CGFloat: CGSize] = [:], most: Int?
    var s = NSAttributedString() { didSet { needsDisplay = true } }
    /// On a line that is chosen everything is white.
    var white = false { didSet { if white != oldValue { needsDisplay = true } } }
    private var shown: NSAttributedString { if !white { return s }; let m = NSMutableAttributedString(attributedString: s); m.addAttribute(.foregroundColor, value: NSColor.alternateSelectedControlTextColor, range: NSRange(location: 0, length: m.length)); return m }
    override var isFlipped: Bool { true }
    override func draw(_ r: NSRect) { shown.draw(with: bounds, options: [.usesLineFragmentOrigin, .truncatesLastVisibleLine]) }
    override func hitTest(_ p: NSPoint) -> NSView? { nil }
    override func accessibilityValue() -> Any? { s.string }
}
func whiten(_ v: NSView, _ on: Bool) { for k in v.subviews { if let w = k as? Words { w.white = on } else if let i = k as? NSImageView, i.image?.isTemplate == true { i.contentTintColor = on ? .alternateSelectedControlTextColor : nil } else { whiten(k, on) } } }
func extent(_ s: NSAttributedString, _ w: CGFloat?, _ lines: Int?) -> CGSize {
    let free = s.boundingRect(with: NSSize(width: 1e6, height: 1e6), options: [.usesLineFragmentOrigin]).size
    let full = CGSize(width: free.width.rounded(.up), height: free.height.rounded(.up))
    guard let w = w, w < full.width else { return full }
    if lines == 1 { return CGSize(width: max(w, 0), height: full.height) }
    let b = s.boundingRect(with: NSSize(width: max(w, 1), height: 1e6), options: [.usesLineFragmentOrigin]).size
    let one = s.length == 0 ? 0 : s.boundingRect(with: NSSize(width: 1e6, height: 1e6), options: []).height
    return CGSize(width: min(b.width.rounded(.up), max(w, 0)), height: min(b.height.rounded(.up), lines.map { one * CGFloat($0) } ?? .infinity))
}
extension Text: View {
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Text>, inputs: _ViewInputs) -> _ViewOutputs {
        let cx = inputs.cx, s = view.value.made(cx.env), w = cx.slot.keep("words") { Words() }, lines = cx.env.lineLimit; if w.s != s { w.s = s; w.sizes = [:] }; if w.most != lines { w.most = lines; w.sizes = [:] }
        let f = s.length > 0 ? s.attribute(.font, at: 0, effectiveRange: nil) as? NSFont ?? .systemFont(ofSize: 13) : .systemFont(ofSize: 13)
        let i = Leaf(w, base: { s, first in first ? f.ascender : s.height + f.descender }) { [unowned w] a in let k = a.w ?? -1; if let z = w.sizes[k] { return z }; let z = extent(s, a.w, lines); if w.sizes.count > 64 { w.sizes = [:] }; w.sizes[k] = z; return z }; i.words = s; i.end = .text(f.pointSize)
        return _ViewOutputs(items: [i])
    }
}
