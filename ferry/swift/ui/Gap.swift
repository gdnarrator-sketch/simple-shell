import AppKit
import Combine
import UniformTypeIdentifiers
import DeveloperToolsSupporz
import os.log
import Symbolz

// MARK: - lists that are bound

extension Binding: Identifiable where Value: Identifiable { public var id: Value.ID { wrappedValue.id } }
extension Binding: Sequence where Value: MutableCollection { public typealias Element = Binding<Value.Element>; public typealias Iterator = IndexingIterator<Binding<Value>>; public typealias SubSequence = Slice<Binding<Value>> }
extension Binding: Collection where Value: MutableCollection { public typealias Index = Value.Index; public typealias Indices = Value.Indices
    public var startIndex: Index { wrappedValue.startIndex }; public var endIndex: Index { wrappedValue.endIndex }; public var indices: Indices { wrappedValue.indices }
    public func index(after i: Index) -> Index { wrappedValue.index(after: i) }; public func formIndex(after i: inout Index) { wrappedValue.formIndex(after: &i) }
    public subscript(position: Index) -> Element { let l = location; return Binding<Value.Element>(get: { l.get()[position] }, set: { var v = l.get(); v[position] = $0; l.set(v) }) } }
extension Binding: BidirectionalCollection where Value: BidirectionalCollection, Value: MutableCollection { public func index(before i: Index) -> Index { wrappedValue.index(before: i) }; public func formIndex(before i: inout Index) { wrappedValue.formIndex(before: &i) } }
extension Binding: RandomAccessCollection where Value: MutableCollection, Value: RandomAccessCollection {}
extension ForEach where Content: View {
    public init<C>(_ data: Binding<C>, @ViewBuilder content: @escaping (Binding<C.Element>) -> Content) where Data == LazyMapSequence<C.Indices, (C.Index, ID)>, ID == C.Element.ID, C: MutableCollection, C: RandomAccessCollection, C.Element: Identifiable, C.Index: Hashable { self.init(data, id: \.id, content: content) }
    public init<C>(_ data: Binding<C>, id: KeyPath<C.Element, ID>, @ViewBuilder content: @escaping (Binding<C.Element>) -> Content) where Data == LazyMapSequence<C.Indices, (C.Index, ID)>, C: MutableCollection, C: RandomAccessCollection, C.Index: Hashable {
        let all = data.wrappedValue; self.init(data: all.indices.lazy.map { ($0, all[$0][keyPath: id]) }, content: { content(data[$0.0]) }, id: { $0.1 }) } }

// MARK: - colors

@available(macOS 11, *) extension NSColor { public convenience init(_ color: Color) { let c = color.ns.usingColorSpace(.sRGB) ?? .black; self.init(srgbRed: c.redComponent, green: c.greenComponent, blue: c.blueComponent, alpha: c.alphaComponent) } }
extension Color {
    public init(cgColor: CGColor) { let c = NSColor(cgColor: cgColor) ?? .black; self.init { c } }
    public init(_ cgColor: CGColor) { self.init(cgColor: cgColor) }
    public var cgColor: CGColor? { ns.cgColor }
    public init(hue: Double, saturation: Double, brightness: Double, opacity: Double = 1) { self.init { NSColor(hue: hue, saturation: saturation, brightness: brightness, alpha: opacity) } }
    public init(_ resource: DeveloperToolsSupporz.ColorResource) { self.init(resource.name, bundle: resource.bundle) }
    @frozen public struct Resolved: Hashable { public var linearRed: Float; public var linearGreen: Float; public var linearBlue: Float; public var opacity: Float
        public var red: Float { Resolved.bent(linearRed) }; public var green: Float { Resolved.bent(linearGreen) }; public var blue: Float { Resolved.bent(linearBlue) }
        static func bent(_ v: Float) -> Float { v <= 0.0031308 ? v * 12.92 : 1.055 * powf(v, 1 / 2.4) - 0.055 }; static func flat(_ v: Float) -> Float { v <= 0.04045 ? v / 12.92 : powf((v + 0.055) / 1.055, 2.4) }
        public init(colorSpace: Color.RGBColorSpace = .sRGB, red: Float, green: Float, blue: Float, opacity: Float = 1) { linearRed = Resolved.flat(red); linearGreen = Resolved.flat(green); linearBlue = Resolved.flat(blue); self.opacity = opacity }
        public var cgColor: CGColor { CGColor(srgbRed: CGFloat(red), green: CGFloat(green), blue: CGFloat(blue), alpha: CGFloat(opacity)) } }
    public func resolve(in environment: EnvironmentValues) -> Resolved { let c = ns.usingColorSpace(.sRGB) ?? .black; return Resolved(red: Float(c.redComponent), green: Float(c.greenComponent), blue: Float(c.blueComponent), opacity: Float(c.alphaComponent)) }
    public init(_ resolved: Resolved) { self.init(red: Double(resolved.red), green: Double(resolved.green), blue: Double(resolved.blue), opacity: Double(resolved.opacity)) }
    public func mix(with rhs: Color, by fraction: Double) -> Color { let a = self; return Color { a.ns.blended(withFraction: CGFloat(fraction), of: rhs.ns) ?? a.ns } }
}
@frozen public struct LinkShapeStyle: ShapeStyle { public init() {}; public func _apply(to shape: inout _ShapeStyle_Shape) { Color { .linkColor }._apply(to: &shape) } }
@frozen public struct FillShapeStyle: ShapeStyle { public init() {}; public func _apply(to shape: inout _ShapeStyle_Shape) { Color { NSColor.labelColor.withAlphaComponent(0.1) }._apply(to: &shape) } }
extension ShapeStyle where Self == LinkShapeStyle { public static var link: LinkShapeStyle { .init() } }
extension ShapeStyle where Self == FillShapeStyle { public static var fill: FillShapeStyle { .init() } }
extension HierarchicalShapeStyle { public static let quinary = HierarchicalShapeStyle(id: 4) }
extension ShapeStyle where Self == HierarchicalShapeStyle { public static var quinary: HierarchicalShapeStyle { .quinary } }
@frozen public struct HierarchicalShapeStyleModifier<Base>: ShapeStyle where Base: ShapeStyle { @usableFromInline var base: Base; @usableFromInline var id: UInt32; @inlinable init(base: Base, id: UInt32) { self.base = base; self.id = id }
    public func _apply(to shape: inout _ShapeStyle_Shape) { _OpacityShapeStyle(style: base, opacity: [1, 0.55, 0.3, 0.18, 0.1][min(Int(id), 4)])._apply(to: &shape) } }
extension ShapeStyle { public var secondary: some ShapeStyle { HierarchicalShapeStyleModifier(base: self, id: 1) }; public var tertiary: some ShapeStyle { HierarchicalShapeStyleModifier(base: self, id: 2) }; public var quaternary: some ShapeStyle { HierarchicalShapeStyleModifier(base: self, id: 3) }; public var quinary: some ShapeStyle { HierarchicalShapeStyleModifier(base: self, id: 4) } }
public struct ShadowStyle: Equatable { let color: Color, radius: CGFloat, x: CGFloat, y: CGFloat, inside: Bool
    public static func drop(color: Color = .init(.sRGBLinear, white: 0, opacity: 0.33), radius: CGFloat, x: CGFloat = 0, y: CGFloat = 0) -> ShadowStyle { .init(color: color, radius: radius, x: x, y: y, inside: false) }
    public static func inner(color: Color = .init(.sRGBLinear, white: 0, opacity: 0.55), radius: CGFloat, x: CGFloat = 0, y: CGFloat = 0) -> ShadowStyle { .init(color: color, radius: radius, x: x, y: y, inside: true) } }
@frozen public struct _ShadowShapeStyle<Style>: ShapeStyle where Style: ShapeStyle { @usableFromInline var style: Style; @usableFromInline var shadowStyle: ShadowStyle; @inlinable init(style: Style, shadowStyle: ShadowStyle) { self.style = style; self.shadowStyle = shadowStyle }
    public func _apply(to shape: inout _ShapeStyle_Shape) { style._apply(to: &shape); guard let f = shape.fill else { return }; let s = shadowStyle; shape.fill = { c, r, p in c.saveGState(); if !s.inside { c.setShadow(offset: CGSize(width: s.x, height: -s.y), blur: s.radius * 2, color: s.color.ns.cgColor) }; f(c, r, p); c.restoreGState() } } }
@frozen public struct _BlendModeShapeStyle<Style>: ShapeStyle where Style: ShapeStyle { @usableFromInline var style: Style; @usableFromInline var blendMode: BlendMode; @inlinable init(style: Style, blendMode: BlendMode) { self.style = style; self.blendMode = blendMode }
    public func _apply(to shape: inout _ShapeStyle_Shape) { style._apply(to: &shape); guard let f = shape.fill else { return }; let m = blendMode.cg; shape.fill = { c, r, p in c.saveGState(); c.setBlendMode(m); f(c, r, p); c.restoreGState() } } }
extension ShapeStyle { @inlinable public func shadow(_ style: ShadowStyle) -> some ShapeStyle { return _ShadowShapeStyle(style: self, shadowStyle: style) }; @inlinable public func blendMode(_ mode: BlendMode) -> some ShapeStyle { return _BlendModeShapeStyle(style: self, blendMode: mode) } }

// MARK: - words

public enum Log { public static let runtimeIssuesLog = OSLog(subsystem: "com.apple.runtime-issues", category: "SwiftUI") }
extension Text {
    public struct LineStyle: Hashable { let k: Int; public struct Pattern { let k: Int; public static let solid = Pattern(k: 0), dot = Pattern(k: 1), dash = Pattern(k: 2), dashDot = Pattern(k: 3), dashDotDot = Pattern(k: 4) }; public init(pattern: Pattern = .solid, color: Color? = nil) { k = pattern.k }; public static let single = LineStyle() }
    public func foregroundStyle<S>(_ style: S) -> Text where S: ShapeStyle { foregroundColor(asColor(style)) }
    public func monospacedDigit() -> Text { self }
    public func monospaced(_ isActive: Bool = true) -> Text { isActive ? font(.system(size: 13, design: .monospaced)) : self }
    public func baselineOffset(_ baselineOffset: CGFloat) -> Text { var t = self; t.modifiers.append(.baseline(baselineOffset)); return t }
    public func underline(_ isActive: Bool = true, pattern: LineStyle.Pattern, color: Color? = nil) -> Text { underline(isActive, color: color) }
    public func strikethrough(_ isActive: Bool = true, pattern: LineStyle.Pattern, color: Color? = nil) -> Text { strikethrough(isActive, color: color) }
    public func bold(_ isActive: Bool) -> Text { isActive ? bold() : self }
    public func italic(_ isActive: Bool) -> Text { isActive ? italic() : self }
    public func fontDesign(_ design: Font.Design?) -> Text { self }
    public func textCase(_ textCase: Text.Case?) -> some View { environment(\.textCase, textCase) }
}
extension Font { public func monospaced() -> Font { let p = provider; return Font { let n = p.ns(EnvironmentValues()); return NSFont(name: "Menlo", size: n.pointSize) ?? n } }
    public static func system(_ style: Font.TextStyle, design: Font.Design? = nil, weight: Font.Weight? = nil) -> Font { let f = system(style, design: design ?? .default); return weight.map { f.weight($0) } ?? f }
    public func leading(_ leading: Font.Leading) -> Font { self }; public enum Leading { case standard, tight, loose }; public func smallCaps() -> Font { self }; public func width(_ width: CGFloat) -> Font { self } }
extension Image { public init(_ resource: DeveloperToolsSupporz.ImageResource) { self.init(resource.name, bundle: resource.bundle) }; public func symbolRenderingMode(_ mode: SymbolRenderingMode?) -> Image { self }; public func symbolVariant(_ variant: SymbolVariants) -> some View { self }
    public init(size: CGSize, label: Text? = nil, opaque: Bool = false, colorMode: ColorRenderingMode = .nonLinear, renderer: @escaping (inout GraphicsContext) -> Void) { self.init(nsImage: NSImage(size: size, flipped: true) { r in if let x = NSGraphicsContext.current?.cgContext { var g = GraphicsContext(.init(x, r.size, EnvironmentValues(), [])); renderer(&g) }; return true }) } }
extension Path { public func union(_ other: Path, eoFill: Bool = false) -> Path { var p = self; p.addPath(other); return p } }
extension RectangleCornerRadii { public init(topLeft: CGFloat = 0, topRight: CGFloat = 0, bottomRight: CGFloat = 0, bottomLeft: CGFloat = 0) { self.init(topLeading: topLeft, bottomLeading: bottomLeft, bottomTrailing: bottomRight, topTrailing: topRight) } }
final class FormatHand { var last = "" }
extension TextField where Label == Text {
    init<V>(_ l: Text, _ v: Binding<V>, _ said: @escaping (V) -> String, _ read: @escaping (String) -> V?) { self.init(l, Binding<String>(get: { said(v.wrappedValue) }, set: { if let n = read($0) { v.wrappedValue = n } }), { _ in }, {}) }
    public init<V>(_ titleKey: LocalizedStringKey, value: Binding<V>, formatter: Formatter, onEditingChanged: @escaping (Bool) -> Void = { _ in }, onCommit: @escaping () -> Void = {}) { self.init(Text(titleKey), value, { formatter.string(for: $0) ?? "\($0)" }, { s in var o: AnyObject?; return formatter.getObjectValue(&o, for: s, errorDescription: nil) ? o as? V : nil }) }
    public init<V>(_ titleKey: LocalizedStringKey, value: Binding<V>, formatter: Formatter) { self.init(titleKey, value: value, formatter: formatter, onEditingChanged: { _ in }, onCommit: {}) }
    public init<S, V>(_ title: S, value: Binding<V>, formatter: Formatter) where S: StringProtocol { self.init(Text(title), value, { formatter.string(for: $0) ?? "\($0)" }, { s in var o: AnyObject?; return formatter.getObjectValue(&o, for: s, errorDescription: nil) ? o as? V : nil }) }
    @available(macOS 12, *) public init<F>(_ titleKey: LocalizedStringKey, value: Binding<F.FormatInput>, format: F, prompt: Text? = nil) where F: ParseableFormatStyle, F.FormatOutput == String { self.init(Text(titleKey), value, { format.format($0) }, { try? format.parseStrategy.parse($0) }) }
    @available(macOS 12, *) public init<S, F>(_ title: S, value: Binding<F.FormatInput>, format: F, prompt: Text? = nil) where S: StringProtocol, F: ParseableFormatStyle, F.FormatOutput == String { self.init(Text(title), value, { format.format($0) }, { try? format.parseStrategy.parse($0) }) }
    @available(macOS 12, *) public init<F>(_ titleKey: LocalizedStringKey, value: Binding<F.FormatInput?>, format: F, prompt: Text? = nil) where F: ParseableFormatStyle, F.FormatOutput == String { self.init(Text(titleKey), value, { $0.map { format.format($0) } ?? "" }, { s in s.isEmpty ? .some(nil) : (try? format.parseStrategy.parse(s)).map { .some($0) } }) }
}

// MARK: - where things are

extension GeometryProxy {
    public func frame(in coordinateSpace: CoordinateSpace) -> CGRect { CGRect(origin: .zero, size: size) }
    public func frame(in coordinateSpace: some CoordinateSpaceProtocol) -> CGRect { CGRect(origin: .zero, size: size) }
    public func bounds(of coordinateSpace: NamedCoordinateSpace) -> CGRect? { CGRect(origin: .zero, size: size) }
    public subscript<T>(anchor: Anchor<T>) -> T { fatalError("anchors are not here yet") }
}
@frozen public struct _GeometryActionModifier<Value>: ViewModifier where Value: Equatable { public var value: (GeometryProxy) -> Value; public var action: (Value) -> Void; public typealias Body = Never; public init(value: @escaping (GeometryProxy) -> Value, action: @escaping (Value) -> Void) { self.value = value; self.action = action } }
final class Notices: Around { let f: (CGSize) -> Void; init(_ i: Item, _ f: @escaping (CGSize) -> Void) { self.f = f; super.init(i) }; override func put(_ r: CGRect, _ c: Sheaf) { inner.put(r, c); f(r.size) } }
extension _GeometryActionModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let s = cx.slot, v = value, a = action; return [Notices(single(inner(cx))) { z in let n = v(GeometryProxy(s: z)); if s.kept["size"] as? Value != n { s.kept["size"] = n; DispatchQueue.main.async { a(n) } } }] } }
extension View {
    public func onGeometryChange<T>(for type: T.Type, of transform: @escaping (GeometryProxy) -> T, action: @escaping (_ newValue: T) -> Void) -> some View where T: Equatable { modifier(_GeometryActionModifier<T>(value: transform, action: action)) }
    public func onGeometryChange<T>(for type: T.Type, of transform: @escaping (GeometryProxy) -> T, action: @escaping (_ oldValue: T, _ newValue: T) -> Void) -> some View where T: Equatable { var was: T?; return modifier(_GeometryActionModifier<T>(value: transform) { n in action(was ?? n, n); was = n }) }
}
public struct ContentMarginPlacement { public static var automatic: Self { .init() }; public static var scrollContent: Self { .init() }; public static var scrollIndicators: Self { .init() } }

// MARK: - surroundings

enum KCanScroll {}; enum KTurnInto {}; enum KRowSize {}
public enum SidebarRowSize: Hashable { case small, medium, large }
extension EnvironmentValues {
    public var isScrollEnabled: Bool { get { self[Key<KCanScroll, Bool?>.self] ?? true } set { self[Key<KCanScroll, Bool?>.self] = newValue } }
    public var contentTransition: ContentTransition { get { self[Key<KTurnInto, ContentTransition?>.self] ?? .identity } set { self[Key<KTurnInto, ContentTransition?>.self] = newValue } }
    public var sidebarRowSize: SidebarRowSize { get { self[Key<KRowSize, SidebarRowSize?>.self] ?? .medium } set { self[Key<KRowSize, SidebarRowSize?>.self] = newValue } }
}
public struct IsSelectionEnabledTraitKey: _ViewTraitKey { public static var defaultValue: Bool { true } }
@propertyWrapper public struct LazyState<Value>: DynamicProperty, Held { public enum Storage { case value(Value); case later(() -> Value) }
    var s: Storage, l: AnyLocation<Value>?
    public init(wrappedValue: @autoclosure @escaping () -> Value) { s = .later(wrappedValue) }
    var now: Value { if let l = l { return l.get() }; switch s { case .value(let v): return v; case .later(let f): return f() } }
    public var wrappedValue: Value { get { now } nonmutating set { l?.set(newValue) } }
    public var projectedValue: Binding<Value> { if let l = l { return Binding(location: l) }; return .constant(now) }
    mutating func hold(_ cx: Cx, _ at: Int) { let v = { [s] () -> Value in switch s { case .value(let v): return v; case .later(let f): return f() } }; l = cx.slot.keep("state\(at)") { Cell(v(), cx.host) } } }

// MARK: - tools

extension _ConditionalContent: CustomizableToolbarContent where TrueContent: CustomizableToolbarContent, FalseContent: CustomizableToolbarContent {}
public struct LimitedAvailabilityToolbarContent: ToolbarContent { let f: (Cx) -> [OneTool]; public init<C>(erasing content: C) where C: ToolbarContent { f = { toolList(content, $0) } }; public typealias Body = Never; public var body: Never { return fatalError() }; public static func _makeToolbar(content: _GraphValue<Self>, inputs: _ToolbarInputs) -> _ToolbarOutputs { .init(l: content.value.f(inputs.cx)) } }
struct SameTools<C: CustomizableToolbarContent>: CustomizableToolbarContent { let c: C; typealias Body = Never; var body: Never { return fatalError() }; static func _makeToolbar(content: _GraphValue<Self>, inputs: _ToolbarInputs) -> _ToolbarOutputs { .init(l: toolList(content.value.c, inputs.cx)) } }
extension ToolbarContentBuilder {
    public static func buildBlock<Content>(_ content: Content) -> some CustomizableToolbarContent where Content: CustomizableToolbarContent { content }
    public static func buildExpression<Content>(_ content: Content) -> Content where Content: CustomizableToolbarContent { content }
    public static func buildEither<A, B>(first: A) -> _ConditionalContent<A, B> where A: CustomizableToolbarContent, B: CustomizableToolbarContent { _ConditionalContent(storage: .trueContent(first)) }
    public static func buildEither<A, B>(second: B) -> _ConditionalContent<A, B> where A: CustomizableToolbarContent, B: CustomizableToolbarContent { _ConditionalContent(storage: .falseContent(second)) }
    public static func buildLimitedAvailability<Content>(_ content: Content) -> LimitedAvailabilityToolbarContent where Content: ToolbarContent { .init(erasing: content) }
}
extension ToolbarContent { public func sharedBackgroundVisibility(_ visibility: Visibility) -> some ToolbarContent { self } }
extension CustomizableToolbarContent { public func sharedBackgroundVisibility(_ visibility: Visibility) -> some CustomizableToolbarContent { self } }
public struct BorderedButtonMenuStyle: MenuStyle { public init() {} }

// MARK: - dragging with more to say

public struct DragConfiguration { public struct OperationsWithinApp { public init(allowCopy: Bool = true, allowMove: Bool = false, allowDelete: Bool = false) {} }; public struct OperationsOutsideApp { public init(allowCopy: Bool = true, allowMove: Bool = false, allowDelete: Bool = false) {} }
    public init(operationsWithinApp: OperationsWithinApp = .init(), operationsOutsideApp: OperationsOutsideApp = .init()) {}; public init(allowMove: Bool, allowDelete: Bool = false) {} }
public struct DragSession { public enum Phase { case initial, active; case ended(DropOperation); case dataTransferCompleted }; public let phase: Phase }
public struct DropSession { public enum Phase { case entering, active, exiting; case ended(DropOperation); case dataTransferCompleted }; public let phase: Phase; public let location: CGPoint; public let size: CGSize }
extension View {
    public func dragConfiguration(_ configuration: DragConfiguration) -> some View { self }
    public func onDragSessionUpdated(_ onUpdate: @escaping (DragSession) -> Void) -> some View { self }
    public func onDropSessionUpdated(_ onUpdate: @escaping (DropSession) -> Void) -> some View { self }
    public func onDrop(of supportedTypes: [String], isTargeted: Binding<Bool>?, perform action: @escaping (_ providers: [NSItemProvider], _ location: CGPoint) -> Bool) -> some View { modifier(Drops(t: supportedTypes.compactMap { UTType($0) }, over: isTargeted, f: action)) }
}

// MARK: - glass, as apps ask for it

@available(macOS 11, *) public struct Glass: Equatable { let k: Int; var color: Color?, lively = false; public static var regular: Glass { .init(k: 0) }; public static var clear: Glass { .init(k: 1) }; public static var identity: Glass { .init(k: 2) }
    public func tint(_ color: Color?) -> Glass { var g = self; g.color = color; return g }; public func interactive(_ isEnabled: Bool = true) -> Glass { var g = self; g.lively = isEnabled; return g } }
public struct DefaultGlassEffectShape: Shape { public init() {}; public func path(in rect: CGRect) -> Path { Capsule().path(in: rect) }; public typealias AnimatableData = EmptyAnimatableData }
struct Glazed<S: Shape>: ViewModifier { let g: Glass, s: S; func body(content: Content) -> some View { if g.k == 2 { content } else { content.background(ZStack { s.fill(Color { NSColor.windowBackgroundColor.withAlphaComponent(g.k == 1 ? 0.6 : 0.93) }); if let c = g.color { s.fill(c.opacity(0.6)) }; s.stroke(Color { NSColor.white.withAlphaComponent(0.45) }, lineWidth: 0.75) }) } } }
public struct GlassEffectContainer<Content>: View where Content: View { let c: Content; public init(spacing: CGFloat? = nil, @ViewBuilder content: () -> Content) { c = content() }; public var body: some View { c } }
public struct GlassButtonStyle: PrimitiveButtonStyle { public init() {}; public init(_ glass: Glass) {}; public func makeBody(configuration: Configuration) -> some View { Pressed(look: .bordered, c: configuration) } }
public struct GlassProminentButtonStyle: PrimitiveButtonStyle { public init() {}; public func makeBody(configuration: Configuration) -> some View { Pressed(look: .prominent, c: configuration) } }
extension PrimitiveButtonStyle where Self == GlassButtonStyle { public static var glass: GlassButtonStyle { .init() }; public static func glass(_ glass: Glass) -> GlassButtonStyle { .init() } }
extension PrimitiveButtonStyle where Self == GlassProminentButtonStyle { public static var glassProminent: GlassProminentButtonStyle { .init() } }
public struct GlassEffectTransition { public static var identity: Self { .init() }; public static var matchedGeometry: Self { .init() }; public static var materialize: Self { .init() } }
extension View {
    public func glassEffect(_ glass: Glass = .regular, in shape: some Shape = DefaultGlassEffectShape()) -> some View { modifier(Glazed(g: glass, s: shape)) }
    public func glassEffectID<ID>(_ id: ID?, in namespace: Namespace.ID) -> some View where ID: Hashable { self }
    public func glassEffectTransition(_ transition: GlassEffectTransition) -> some View { self }
    public func glassEffectUnion<ID>(id: ID?, namespace: Namespace.ID) -> some View where ID: Hashable { self }
    public func backgroundExtensionEffect() -> some View { self }
    public func scrollEdgeEffectStyle(_ style: ScrollEdgeEffectStyle?, for edges: Edge.Set) -> some View { self }
}
public struct ScrollEdgeEffectStyle: Hashable { let k: Int; public static var automatic: Self { .init(k: 0) }; public static var hard: Self { .init(k: 1) }; public static var soft: Self { .init(k: 2) } }

// MARK: - keys, and the rest

final class KeyTaker: Box { var take: ((KeyPress) -> KeyPress.Result)?
    override func keyDown(with e: NSEvent) { let m = e.modifierFlags; var k: EventModifiers = []; if m.contains(.shift) { k.insert(.shift) }; if m.contains(.control) { k.insert(.control) }; if m.contains(.option) { k.insert(.option) }; if m.contains(.command) { k.insert(.command) }; let s = e.charactersIgnoringModifiers ?? ""
        if let c = s.first, take?(KeyPress(phase: e.isARepeat ? .repeat : .down, key: KeyEquivalent(c), characters: e.characters ?? "", modifiers: k)) == .handled { return }; super.keyDown(with: e) } }
struct TakesKeys: ViewModifier, PlainModifier { typealias Body = Never; let f: (KeyPress) -> KeyPress.Result; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let b = cx.slot.keep("taker") { KeyTaker() }; b.take = f; return [Inside(single(inner(cx)), b) { _, _ in }] } }
extension View {
    public func onKeyPress(_ key: KeyEquivalent, action: @escaping () -> KeyPress.Result) -> some View { modifier(TakesKeys { $0.key == key ? action() : .ignored }) }
    public func onKeyPress(_ key: KeyEquivalent, phases: KeyPress.Phases, action: @escaping (KeyPress) -> KeyPress.Result) -> some View { modifier(TakesKeys { $0.key == key && phases.contains($0.phase) ? action($0) : .ignored }) }
    public func onKeyPress(keys: Set<KeyEquivalent>, phases: KeyPress.Phases = [.down, .repeat], action: @escaping (KeyPress) -> KeyPress.Result) -> some View { modifier(TakesKeys { keys.contains($0.key) && phases.contains($0.phase) ? action($0) : .ignored }) }
    public func onKeyPress(phases: KeyPress.Phases = [.down, .repeat], action: @escaping (KeyPress) -> KeyPress.Result) -> some View { modifier(TakesKeys { phases.contains($0.phase) ? action($0) : .ignored }) }
    public func contentMargins(_ edges: Edge.Set = .all, _ insets: EdgeInsets, for placement: ContentMarginPlacement = .automatic) -> some View { self }
    public func contentMargins(_ edges: Edge.Set = .all, _ length: CGFloat?, for placement: ContentMarginPlacement = .automatic) -> some View { self }
    public func contentMargins(_ length: CGFloat, for placement: ContentMarginPlacement = .automatic) -> some View { self }
    public func scrollIndicatorsFlash(trigger value: some Equatable) -> some View { self }
    public func scrollIndicatorsFlash(onAppear: Bool) -> some View { self }
    public func underline(_ isActive: Bool = true, pattern: Text.LineStyle.Pattern = .solid, color: Color? = nil) -> some View { self }
    public func strikethrough(_ isActive: Bool = true, pattern: Text.LineStyle.Pattern = .solid, color: Color? = nil) -> some View { self }
    public func navigationBarBackButtonHidden(_ hidesBackButton: Bool = true) -> some View { self }
    public func lineLimit(_ limit: Int, reservesSpace: Bool) -> some View { lineLimit(limit) }
    public func lineLimit(_ limit: ClosedRange<Int>) -> some View { lineLimit(limit.upperBound) }
    public func lineLimit(_ limit: PartialRangeFrom<Int>) -> some View { lineLimit(nil as Int?) }
    public func lineLimit(_ limit: PartialRangeThrough<Int>) -> some View { lineLimit(limit.upperBound) }
    public func dialogSuppressionToggle(isSuppressed: Binding<Bool>) -> some View { self }
    public func dialogIcon(_ icon: Image?) -> some View { self }
    public func alert<E, A>(isPresented: Binding<Bool>, error: E?, @ViewBuilder actions: () -> A) -> some View where E: LocalizedError, A: View { alert(error?.errorDescription ?? "", isPresented: isPresented, actions: actions) }
    public func alert<E, A, M>(isPresented: Binding<Bool>, error: E?, @ViewBuilder actions: (E) -> A, @ViewBuilder message: (E) -> M) -> some View where E: LocalizedError, A: View, M: View { alert(error?.errorDescription ?? "", isPresented: isPresented, presenting: error, actions: actions, message: message) }
    public func accessibilityAction(named name: Text, _ handler: @escaping () -> Void) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { modifier(AccessibilityAttachmentModifier()) }
    public func accessibilityAction(named nameKey: LocalizedStringKey, _ handler: @escaping () -> Void) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { modifier(AccessibilityAttachmentModifier()) }
}
extension ModifiedContent where Modifier == AccessibilityAttachmentModifier {
    public func accessibilityAction(named name: Text, _ handler: @escaping () -> Void) -> ModifiedContent<Content, Modifier> { self }
    public func accessibilityAction(named nameKey: LocalizedStringKey, _ handler: @escaping () -> Void) -> ModifiedContent<Content, Modifier> { self }
}
extension Section where Parent: View, Content: View, Footer: View { public func collapsible(_ collapsible: Bool) -> some View { self } }
extension Section where Parent: View, Content: View, Footer == EmptyView { public init(isExpanded: Binding<Bool>, @ViewBuilder content: () -> Content, @ViewBuilder header: () -> Parent) { self.init(header: header(), footer: EmptyView(), content: content); open = isExpanded } }
extension Section where Parent == Text, Content: View, Footer == EmptyView { public init(_ titleKey: LocalizedStringKey, isExpanded: Binding<Bool>, @ViewBuilder content: () -> Content) { self.init(header: Text(titleKey), footer: EmptyView(), content: content); open = isExpanded }; public init<S>(_ title: S, isExpanded: Binding<Bool>, @ViewBuilder content: () -> Content) where S: StringProtocol { self.init(header: Text(title), footer: EmptyView(), content: content); open = isExpanded } }

extension Button where Label == PrimitiveButtonStyleConfiguration.Label { public init(_ configuration: PrimitiveButtonStyleConfiguration) { self.init(role: configuration.role, action: configuration.go, label: { configuration.label }) } }

// MARK: - symbols that move (ours keep still), and looks that depend on the place

extension ContentTransition { public static var symbolEffect: ContentTransition { .identity }; public static func symbolEffect<T>(_ effect: T, options: Symbolz.SymbolEffectOptions = .default) -> ContentTransition where T: Symbolz.ContentTransitionSymbolEffect, T: Symbolz.SymbolEffect { .identity } }
public protocol VisualEffect: Animatable {}
public struct EmptyVisualEffect: VisualEffect { public init() {}; public typealias AnimatableData = EmptyAnimatableData }
extension VisualEffect {
    public func opacity(_ opacity: Double) -> some VisualEffect { self }; public func offset(_ offset: CGSize) -> some VisualEffect { self }; public func offset(x: CGFloat = 0, y: CGFloat = 0) -> some VisualEffect { self }
    public func scaleEffect(_ scale: CGSize, anchor: UnitPoint = .center) -> some VisualEffect { self }; public func scaleEffect(_ s: CGFloat, anchor: UnitPoint = .center) -> some VisualEffect { self }; public func scaleEffect(x: CGFloat = 1, y: CGFloat = 1, anchor: UnitPoint = .center) -> some VisualEffect { self }
    public func rotationEffect(_ angle: Angle, anchor: UnitPoint = .center) -> some VisualEffect { self }; public func blur(radius: CGFloat, opaque: Bool = false) -> some VisualEffect { self }; public func brightness(_ amount: Double) -> some VisualEffect { self }; public func saturation(_ amount: Double) -> some VisualEffect { self }; public func hueRotation(_ angle: Angle) -> some VisualEffect { self }; public func grayscale(_ amount: Double) -> some VisualEffect { self }
}
@frozen public enum ScrollTransitionPhase: Hashable { case topLeading, identity, bottomTrailing; public var isIdentity: Bool { self == .identity }; public var value: Double { self == .identity ? 0 : self == .topLeading ? -1 : 1 } }
public struct ScrollTransitionConfiguration { public static func animated(_ animation: Animation = .default) -> Self { .init() }; public static let animated = ScrollTransitionConfiguration(), interactive = ScrollTransitionConfiguration(), identity = ScrollTransitionConfiguration(); public static func interactive(timingCurve: UnitCurve = .easeInOut) -> Self { .init() }; public func animation(_ animation: Animation) -> Self { self }; public func threshold(_ threshold: Threshold) -> Self { self }; public struct Threshold { public static let visible = Threshold(), hidden = Threshold(), centered = Threshold(); public static func visible(_ amount: Double) -> Threshold { .init() } } }
extension View {
    public func symbolEffect<T>(_ effect: T, options: Symbolz.SymbolEffectOptions = .default, isActive: Bool = true) -> some View where T: Symbolz.IndefiniteSymbolEffect, T: Symbolz.SymbolEffect { modifier(_IndefiniteSymbolEffectModifier(config: effect.configuration, options: options, isActive: isActive)) }
    public func symbolEffect<T, U>(_ effect: T, options: Symbolz.SymbolEffectOptions = .default, value: U) -> some View where T: Symbolz.DiscreteSymbolEffect, T: Symbolz.SymbolEffect, U: Equatable { modifier(_DiscreteSymbolEffectModifier(config: effect.configuration, options: options, value: value)) }
    public func symbolEffectsRemoved(_ isEnabled: Bool = true) -> some View { self }
    public func visualEffect(_ effect: @escaping (EmptyVisualEffect, GeometryProxy) -> some VisualEffect) -> some View { self }
    public func scrollTransition(_ configuration: ScrollTransitionConfiguration = .interactive, axis: Axis? = nil, transition: @escaping (EmptyVisualEffect, ScrollTransitionPhase) -> some VisualEffect) -> some View { self }
    public func scrollTransition(topLeading: ScrollTransitionConfiguration, bottomTrailing: ScrollTransitionConfiguration, axis: Axis? = nil, transition: @escaping (EmptyVisualEffect, ScrollTransitionPhase) -> some VisualEffect) -> some View { self }
}
public struct UnitCurve: Hashable { let a: Double, b: Double, c: Double, d: Double
    public static let linear = UnitCurve(a: 0, b: 0, c: 1, d: 1), easeInOut = UnitCurve(a: 0.42, b: 0, c: 0.58, d: 1), easeIn = UnitCurve(a: 0.42, b: 0, c: 1, d: 1), easeOut = UnitCurve(a: 0, b: 0, c: 0.58, d: 1)
    public static func bezier(startControlPoint: UnitPoint, endControlPoint: UnitPoint) -> UnitCurve { .init(a: startControlPoint.x, b: startControlPoint.y, c: endControlPoint.x, d: endControlPoint.y) }
    public func value(at progress: Double) -> Double { let x = min(max(progress, 0), 1); var lo = 0.0, hi = 1.0; func p(_ t: Double, _ u: Double, _ v: Double) -> Double { let m = 1 - t; return 3 * m * m * t * u + 3 * m * t * t * v + t * t * t }; for _ in 0..<30 { let t = (lo + hi) / 2; if p(t, a, c) < x { lo = t } else { hi = t } }; return p((lo + hi) / 2, b, d) } }

extension EnvironmentObject { @usableFromInline func error() -> Never { fatalError("No ObservableObject of type \(ObjectType.self) found. A View.environmentObject(_:) for it may be missing above this view.") } }
