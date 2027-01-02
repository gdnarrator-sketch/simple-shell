import AppKit
import Combine

// MARK: - the older names for what is said aloud

extension View {
    public func accessibility(label: Text) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { accessibilityLabel(label) }
    public func accessibility(hidden: Bool) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { accessibilityHidden(hidden) }
    public func accessibility(hint: Text) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { accessibilityHint(hint) }
    public func accessibility(value: Text) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { accessibilityValue(value) }
    public func accessibility(identifier: String) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { accessibilityIdentifier(identifier) }
    public func accessibility(addTraits traits: AccessibilityTraits) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { modifier(AccessibilityAttachmentModifier()) }
    public func accessibility(removeTraits traits: AccessibilityTraits) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { modifier(AccessibilityAttachmentModifier()) }
    public func accessibility(sortPriority: Double) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { modifier(AccessibilityAttachmentModifier()) }
}
extension ModifiedContent where Modifier == AccessibilityAttachmentModifier {
    public func accessibility(label: Text) -> ModifiedContent<Content, Modifier> { self }; public func accessibility(hidden: Bool) -> ModifiedContent<Content, Modifier> { self }; public func accessibility(hint: Text) -> ModifiedContent<Content, Modifier> { self }; public func accessibility(value: Text) -> ModifiedContent<Content, Modifier> { self }; public func accessibility(identifier: String) -> ModifiedContent<Content, Modifier> { self }
    public func accessibility(addTraits traits: AccessibilityTraits) -> ModifiedContent<Content, Modifier> { self }; public func accessibility(removeTraits traits: AccessibilityTraits) -> ModifiedContent<Content, Modifier> { self }; public func accessibility(sortPriority: Double) -> ModifiedContent<Content, Modifier> { self }
}
enum KLive {}
extension EnvironmentValues {
    public var _buttonBorderShape: ButtonBorderShape { get { self[Key<KBorder, ButtonBorderShape?>.self] ?? .automatic } set { self[Key<KBorder, ButtonBorderShape?>.self] = newValue } }
    public var appearsActive: Bool { get { self[Key<KLive, Bool?>.self] ?? true } set { self[Key<KLive, Bool?>.self] = newValue } }
}
extension Slider where ValueLabel == EmptyView {
    public init<V>(value: Binding<V>, in bounds: ClosedRange<V> = 0...1, onEditingChanged: @escaping (Bool) -> Void = { _ in }, @ViewBuilder label: () -> Label) where V: BinaryFloatingPoint, V.Stride: BinaryFloatingPoint { self.init(get: { Double(value.wrappedValue) }, set: { value.wrappedValue = V($0) }, lo: Double(bounds.lowerBound), hi: Double(bounds.upperBound), step: nil, label: label(), edit: onEditingChanged) }
    public init<V>(value: Binding<V>, in bounds: ClosedRange<V>, step: V.Stride = 1, onEditingChanged: @escaping (Bool) -> Void = { _ in }, @ViewBuilder label: () -> Label) where V: BinaryFloatingPoint, V.Stride: BinaryFloatingPoint { self.init(get: { Double(value.wrappedValue) }, set: { value.wrappedValue = V($0) }, lo: Double(bounds.lowerBound), hi: Double(bounds.upperBound), step: Double(step), label: label(), edit: onEditingChanged) }
}
extension Binding { public func animation(_ animation: Animation? = .default) -> Binding<Value> { self }; public func transaction(_ transaction: Transaction) -> Binding<Value> { self } }
extension TextField where Label == Text {
    public init<S, V>(_ title: S, value: Binding<V>, formatter: Formatter, onEditingChanged: @escaping (Bool) -> Void, onCommit: @escaping () -> Void = {}) where S: StringProtocol { self.init(Text(title), value, { formatter.string(for: $0) ?? "\($0)" }, { s in var o: AnyObject?; return formatter.getObjectValue(&o, for: s, errorDescription: nil) ? o as? V : nil }) }
}

// MARK: - forms and long texts in a style of the app's own

public struct FormStyleConfiguration { public struct Content: View { let m: (Cx) -> [Item]; public typealias Body = Never; public var body: Never { fatalError() }; public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { .init(items: view.value.m(inputs.cx)) } }; public let content: Content }
public protocol TextEditorStyle { associatedtype Body: View; @ViewBuilder func makeBody(configuration: Configuration) -> Body; typealias Configuration = TextEditorStyleConfiguration }
public struct TextEditorStyleConfiguration {}
public struct AutomaticTextEditorStyle: TextEditorStyle { public init() {}; public func makeBody(configuration: Configuration) -> some View { EmptyView() } }
public struct PlainTextEditorStyle: TextEditorStyle { public init() {}; public func makeBody(configuration: Configuration) -> some View { EmptyView() } }
extension TextEditorStyle where Self == AutomaticTextEditorStyle { public static var automatic: Self { .init() } }
extension TextEditorStyle where Self == PlainTextEditorStyle { public static var plain: Self { .init() } }
public struct TextSelection: Hashable { public enum Indices: Hashable { case selection(Range<String.Index>) }; public var indices: Indices; public init(range: Range<String.Index>) { indices = .selection(range) }; public init(insertionPoint: String.Index) { indices = .selection(insertionPoint..<insertionPoint) }; public var isInsertion: Bool { if case .selection(let r) = indices { return r.isEmpty }; return true } }
extension TextEditor { public init(text: Binding<String>, selection: Binding<TextSelection?>) { self.init(text: text) } }
extension View {
    public func textEditorStyle(_ style: some TextEditorStyle) -> some View { self }
    public func sensoryFeedback<T>(trigger: T, _ feedback: @escaping (_ oldValue: T, _ newValue: T) -> SensoryFeedback?) -> some View where T: Equatable { self }
    public func sensoryFeedback<T>(_ feedback: SensoryFeedback, trigger: T, condition: @escaping (_ oldValue: T, _ newValue: T) -> Bool) -> some View where T: Equatable { self }
}
extension MenuBarExtra where Label == SwiftUJ.Label<Text, Image> {
    public init(_ titleKey: LocalizedStringKey, systemImage: String, isInserted: Binding<Bool>, @ViewBuilder content: () -> Content) { self.init(isInserted: isInserted, content: content) { SwiftUJ.Label(titleKey, systemImage: systemImage) } }
    public init<S>(_ title: S, systemImage: String, isInserted: Binding<Bool>, @ViewBuilder content: () -> Content) where S: StringProtocol { self.init(isInserted: isInserted, content: content) { SwiftUJ.Label(title, systemImage: systemImage) } }
    public init(_ titleKey: LocalizedStringKey, image: String, isInserted: Binding<Bool>, @ViewBuilder content: () -> Content) { self.init(isInserted: isInserted, content: content) { SwiftUJ.Label(titleKey, image: image) } }
    public init<S>(_ title: S, image: String, isInserted: Binding<Bool>, @ViewBuilder content: () -> Content) where S: StringProtocol { self.init(isInserted: isInserted, content: content) { SwiftUJ.Label(title, image: image) } }
}

// MARK: - effects of the app's own

public protocol GeometryEffect: Animatable, ViewModifier where Body == Never { func effectValue(size: CGSize) -> ProjectionTransform; static var _affectsLayout: Bool { get } }
/// Of what an effect does to a place, moving it is what ours can show.
final class Pushed: Around { let f: (CGSize) -> CGSize; init(_ i: Item, _ f: @escaping (CGSize) -> CGSize) { self.f = f; super.init(i) }; override func put(_ r: CGRect, _ c: Sheaf) { let d = f(r.size); inner.put(r.offsetBy(dx: d.width, dy: d.height), c) } }
extension GeometryEffect {
    public static var _affectsLayout: Bool { true }
    public static func _makeView(modifier: _GraphValue<Self>, inputs: _ViewInputs, body: @escaping (_Graph, _ViewInputs) -> _ViewOutputs) -> _ViewOutputs { let m = modifier.value; return .init(items: body(_Graph(), inputs).items.map { Pushed($0) { z in let t = m.effectValue(size: z); return CGSize(width: t.m31, height: t.m32) } }) }
    public static func _makeViewList(modifier: _GraphValue<Self>, inputs: _ViewListInputs, body: @escaping (_Graph, _ViewListInputs) -> _ViewListOutputs) -> _ViewListOutputs { .init(items: _makeView(modifier: modifier, inputs: _ViewInputs(cx: inputs.cx)) { g, i in _ViewOutputs(items: body(g, _ViewListInputs(cx: i.cx)).items) }.items) }
    public static func _viewListCount(inputs: _ViewListCountInputs, body: (_ViewListCountInputs) -> Int?) -> Int? { nil }
}
extension View where Self: Animatable {
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { .init(items: whole(view.value, inputs)) }
    public static func _makeViewList(view: _GraphValue<Self>, inputs: _ViewListInputs) -> _ViewListOutputs { .init(items: whole(view.value, _ViewInputs(cx: inputs.cx))) }
    private static func whole(_ v: Self, _ i: _ViewInputs) -> [Item] { if Body.self == Never.self { return [] }; var v = v; i.cx.slot.become(Self.self); attach(&v, i.cx); return build(v.body, i.cx.down("body")) }
}
extension Angle: Animatable { public var animatableData: Double { get { radians * 128 } set { radians = newValue / 128 } } }
public struct Spring: Hashable { public var duration: Double, bounce: Double; public init(duration: Double = 0.5, bounce: Double = 0) { self.duration = duration; self.bounce = bounce }; public init(response: Double, dampingRatio: Double) { duration = response; bounce = 1 - dampingRatio }; public init(mass: Double = 1, stiffness: Double, damping: Double, allowOverDamping: Bool = false) { duration = 2 * .pi / (stiffness / mass).squareRoot(); bounce = 1 - damping / (2 * (stiffness * mass).squareRoot()) }
    public static var smooth: Spring { .init() }; public static var snappy: Spring { .init(bounce: 0.15) }; public static var bouncy: Spring { .init(bounce: 0.3) }; public var response: Double { duration }; public var dampingRatio: Double { 1 - bounce }; public var settlingDuration: Double { duration * 2 } }
extension Animation {
    public static func timingCurve(_ p1x: Double, _ p1y: Double, _ p2x: Double, _ p2y: Double, duration: Double = 0.35) -> Animation { .linear }
    public static func timingCurve(_ curve: UnitCurve, duration: Double) -> Animation { .linear }
    public static func interactiveSpring(response: Double = 0.15, dampingFraction: Double = 0.86, blendDuration: Double = 0.25) -> Animation { .linear }
    public static func interpolatingSpring(mass: Double = 1, stiffness: Double, damping: Double, initialVelocity: Double = 0) -> Animation { .linear }
    public static func spring(_ spring: Spring, blendDuration: Double = 0) -> Animation { .linear }
}
extension Gradient { public struct ColorSpace: Hashable { let k: Int; public static let device = ColorSpace(k: 0), perceptual = ColorSpace(k: 1) } }
extension Color { public func mix(with rhs: Color, by fraction: Double, in colorSpace: Gradient.ColorSpace) -> Color { mix(with: rhs, by: fraction) } }
public struct TintShapeStyle: ShapeStyle { public init() {}; public func _apply(to shape: inout _ShapeStyle_Shape) { Color.accentColor._apply(to: &shape) } }
extension ShapeStyle where Self == TintShapeStyle { public static var tint: TintShapeStyle { .init() } }
@frozen public struct _ImplicitShapeStyle: ShapeStyle { @inlinable init() {}; public func _apply(to shape: inout _ShapeStyle_Shape) { Color.primary._apply(to: &shape) } }
@frozen public struct _UnaryViewAdaptor<Content>: View where Content: View { public var content: Content; @inlinable public init(_ content: Content) { self.content = content }; public typealias Body = Never; public var body: Never { fatalError() }; public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { .init(items: [single(build(view.value.content, inputs.cx.down("one")))]) } }
extension UnevenRoundedRectangle: InsettableShape { public func inset(by amount: CGFloat) -> some InsettableShape { _Inset(base: self, amount: amount) }
    @usableFromInline struct _Inset: InsettableShape { var base: UnevenRoundedRectangle, amount: CGFloat; @usableFromInline func path(in rect: CGRect) -> Path { base.path(in: rect.insetBy(dx: amount, dy: amount)) }; @usableFromInline func inset(by more: CGFloat) -> _Inset { _Inset(base: base, amount: amount + more) }; @usableFromInline typealias AnimatableData = EmptyAnimatableData } }

// MARK: - scrolling to whole things, and room at the sides

public struct ScrollTarget { public var rect: CGRect; public var anchor: UnitPoint? }
public struct ScrollTargetBehaviorContext {}
public protocol ScrollTargetBehavior { func updateTarget(_ target: inout ScrollTarget, context: TargetContext); typealias TargetContext = ScrollTargetBehaviorContext }
public struct ViewAlignedScrollTargetBehavior: ScrollTargetBehavior { public struct LimitBehavior { public static var automatic: Self { .init() }; public static var always: Self { .init() }; public static var never: Self { .init() }; public static var alwaysByFew: Self { .init() }; public static var alwaysByOne: Self { .init() } }; public init(limitBehavior: LimitBehavior = .automatic) {}; public func updateTarget(_ target: inout ScrollTarget, context: TargetContext) {} }
public struct PagingScrollTargetBehavior: ScrollTargetBehavior { public init() {}; public func updateTarget(_ target: inout ScrollTarget, context: TargetContext) {} }
extension ScrollTargetBehavior where Self == ViewAlignedScrollTargetBehavior { public static var viewAligned: Self { .init() }; public static func viewAligned(limitBehavior: ViewAlignedScrollTargetBehavior.LimitBehavior) -> Self { .init() } }
extension ScrollTargetBehavior where Self == PagingScrollTargetBehavior { public static var paging: Self { .init() } }
extension View { public func scrollTargetBehavior(_ behavior: some ScrollTargetBehavior) -> some View { self } }
@frozen public struct SafeAreaPaddingModifier: ViewModifier { @usableFromInline var edges: Edge.Set; @usableFromInline var insets: EdgeInsets?; public init(edges: Edge.Set, insets: EdgeInsets?) { self.edges = edges; self.insets = insets }; public func body(content: Content) -> some View { content.padding(insets ?? EdgeInsets()) } }

// MARK: - a view as a picture

public final class ImageRenderer<Content>: ObservableObject where Content: View {
    public var content: Content { didSet { objectWillChange.send() } }; public var proposedSize: ProposedViewSize = .init(width: nil, height: nil); public var scale: CGFloat = 1; public var isOpaque = false; public var isObservationEnabled = false
    public let objectWillChange = PassthroughSubject<Void, Never>()
    public init(content view: Content) { content = view }
    private var drawn: NSBitmapImageRep? { let h = NSHostingView(rootView: content), z = h.host.fitting(Ask(proposedSize.width, proposedSize.height)); guard z.width > 0, z.height > 0 else { return nil }; h.setFrameSize(z); h.host.place(); h.layoutSubtreeIfNeeded()
        guard let b = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int((z.width * scale).rounded(.up)), pixelsHigh: Int((z.height * scale).rounded(.up)), bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0) else { return nil }; b.size = z; h.cacheDisplay(in: h.bounds, to: b); return b }
    public var nsImage: NSImage? { guard let b = drawn else { return nil }; let i = NSImage(size: b.size); i.addRepresentation(b); return i }
    public var cgImage: CGImage? { drawn?.cgImage }
    public func render(rasterizationScale: CGFloat = 1, renderer: (CGSize, (CGContext) -> Void) -> Void) { guard let b = drawn, let i = b.cgImage else { return }; renderer(b.size) { $0.draw(i, in: CGRect(origin: .zero, size: b.size)) } }
}
extension NSViewControllerRepresentable {
    public static func _makeViewList(view: _GraphValue<Self>, inputs: _ViewListInputs) -> _ViewListOutputs { .init(items: _makeView(view: view, inputs: _ViewInputs(cx: inputs.cx)).items) }
    public static func _layoutOptions(_ provider: NSViewControllerType) -> _PlatformViewRepresentableLayoutOptions { .init(rawValue: 0) }
    public static var _invalidatesSizeOnConstraintChanges: Bool { true }
}

// MARK: - more shapes, fills and gestures whose make-up apps know by heart

@frozen public struct _GeometryGroupEffect: ViewModifier, Equatable { @inlinable public init() {}; public typealias Body = Never }
extension _GeometryGroupEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct EllipticalGradient: ShapeStyle, View { var gradient: Gradient, center: UnitPoint, startRadiusFraction: CGFloat, endRadiusFraction: CGFloat
    public init(gradient: Gradient, center: UnitPoint = .center, startRadiusFraction: CGFloat = 0, endRadiusFraction: CGFloat = 0.5) { self.gradient = gradient; self.center = center; self.startRadiusFraction = startRadiusFraction; self.endRadiusFraction = endRadiusFraction }
    public init(colors: [Color], center: UnitPoint = .center, startRadiusFraction: CGFloat = 0, endRadiusFraction: CGFloat = 0.5) { self.init(gradient: Gradient(colors: colors), center: center, startRadiusFraction: startRadiusFraction, endRadiusFraction: endRadiusFraction) }
    public init(stops: [Gradient.Stop], center: UnitPoint = .center, startRadiusFraction: CGFloat = 0, endRadiusFraction: CGFloat = 0.5) { self.init(gradient: Gradient(stops: stops), center: center, startRadiusFraction: startRadiusFraction, endRadiusFraction: endRadiusFraction) }
    public func _apply(to shape: inout _ShapeStyle_Shape) { let s = self; shape.fill = { x, r, p in cropped(x, r, p) { guard let g = s.gradient.cg, r.width > 0, r.height > 0 else { return }; let c = s.center.at(r); x.translateBy(x: c.x, y: c.y); x.scaleBy(x: r.width, y: r.height); x.drawRadialGradient(g, startCenter: .zero, startRadius: s.startRadiusFraction, endCenter: .zero, endRadius: s.endRadiusFraction, options: [.drawsBeforeStartLocation, .drawsAfterEndLocation]) } } }
    public typealias Body = Never; public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { _ViewOutputs(items: [filling(inputs.cx, AnyShapeStyle(view.value), nil)]) } }
extension ShapeStyle where Self == EllipticalGradient {
    public static func ellipticalGradient(_ gradient: Gradient, center: UnitPoint = .center, startRadiusFraction: CGFloat = 0, endRadiusFraction: CGFloat = 0.5) -> EllipticalGradient { .init(gradient: gradient, center: center, startRadiusFraction: startRadiusFraction, endRadiusFraction: endRadiusFraction) }
    public static func ellipticalGradient(colors: [Color], center: UnitPoint = .center, startRadiusFraction: CGFloat = 0, endRadiusFraction: CGFloat = 0.5) -> EllipticalGradient { .init(colors: colors, center: center, startRadiusFraction: startRadiusFraction, endRadiusFraction: endRadiusFraction) }
}
@frozen public struct ContainerRelativeShape: InsettableShape { @inlinable public init() {}; public func path(in rect: CGRect) -> Path { Path(rect) }; public func inset(by amount: CGFloat) -> some InsettableShape { Rectangle().inset(by: amount) } }
@frozen public struct ImagePaint: ShapeStyle { public var image: Image, sourceRect: CGRect, scale: CGFloat; public init(image: Image, sourceRect: CGRect = CGRect(x: 0, y: 0, width: 1, height: 1), scale: CGFloat = 1) { self.image = image; self.sourceRect = sourceRect; self.scale = scale }; public func _apply(to shape: inout _ShapeStyle_Shape) { Color.clear._apply(to: &shape) } }
extension ShapeStyle where Self == ImagePaint { public static func image(_ image: Image, sourceRect: CGRect = CGRect(x: 0, y: 0, width: 1, height: 1), scale: CGFloat = 1) -> ImagePaint { .init(image: image, sourceRect: sourceRect, scale: scale) } }
@frozen public struct PlaceholderTextShapeStyle: ShapeStyle { public init() {}; public func _apply(to shape: inout _ShapeStyle_Shape) { Color { .placeholderTextColor }._apply(to: &shape) } }
extension ShapeStyle where Self == PlaceholderTextShapeStyle { public static var placeholder: PlaceholderTextShapeStyle { .init() } }
public struct SelectionShapeStyle: ShapeStyle { public init() {}; public func _apply(to shape: inout _ShapeStyle_Shape) { Color { .selectedContentBackgroundColor }._apply(to: &shape) } }
extension ShapeStyle where Self == SelectionShapeStyle { public static var selection: SelectionShapeStyle { .init() } }
/// Text on a Mac doesn't grow with a setting, so a scaled number is the number.
@propertyWrapper public struct ScaledMetric<Value>: DynamicProperty where Value: BinaryFloatingPoint { let v: Value; public init(wrappedValue: Value, relativeTo textStyle: Font.TextStyle) { v = wrappedValue }; public init(wrappedValue: Value) { v = wrappedValue }; public var wrappedValue: Value { v } }
@frozen public struct SequenceGesture<First, Second>: Gesture, Felt where First: Gesture, Second: Gesture { @frozen public enum Value { case first(First.Value); case second(First.Value, Second.Value?) }; public typealias Body = Never; public var first: First, second: Second; @inlinable public init(_ first: First, _ second: Second) { self.first = first; self.second = second }
    func feeler(_ c: @escaping (Value) -> Void, _ e: @escaping (Value) -> Void) -> Feeler { var got: First.Value?; let all = Feeler(); all.kids = [feels(first, { got = $0; c(.first($0)) }, { got = $0; c(.second($0, nil)) }), feels(second, { v in if let g = got { c(.second(g, v)) } }, { v in if let g = got { e(.second(g, v)); got = nil } })]; return all } }
extension SequenceGesture.Value: Equatable where First.Value: Equatable, Second.Value: Equatable {}
extension Gesture { @inlinable public func sequenced<Other>(before other: Other) -> SequenceGesture<Self, Other> where Other: Gesture { return SequenceGesture(self, other) } }

// MARK: - the sections of a view, one by one

final class Chapter: Item { let head: [Item], body: [Item], foot: [Item]; init(_ h: [Item], _ b: [Item], _ f: [Item]) { head = h; body = b; foot = f } }
enum KChapters {}
extension EnvironmentValues { var chapters: Bool { get { self[Key<KChapters, Bool?>.self] ?? false } set { self[Key<KChapters, Bool?>.self] = newValue } } }
protocol Chaptered { func read(_ cx: Cx) }
public struct Subview: View, Identifiable { let i: Item, n: Int; public struct ID: Hashable { let h: AnyHashable }; public var id: ID { ID(h: i.mark ?? i.tag ?? AnyHashable(n)) }; public typealias Body = Never; public var body: Never { fatalError() }; public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { .init(items: [view.value.i]) } }
public struct SubviewsCollection: RandomAccessCollection, View { let l: [Item]; public var startIndex: Int { 0 }; public var endIndex: Int { l.count }; public subscript(index: Int) -> Subview { Subview(i: l[index], n: index) }; public typealias Body = Never; public var body: Never { fatalError() }; public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { .init(items: view.value.l) } }
public struct SectionConfiguration: Identifiable { public struct ID: Hashable { let h: AnyHashable }; let c: Chapter, n: Int; public var id: ID { ID(h: c.mark ?? c.tag ?? AnyHashable(n)) }; public var header: SubviewsCollection { .init(l: c.head) }; public var content: SubviewsCollection { .init(l: c.body) }; public var footer: SubviewsCollection { .init(l: c.foot) } }
public struct SectionCollection: RandomAccessCollection { let l: [SectionConfiguration]; public var startIndex: Int { 0 }; public var endIndex: Int { l.count }; public subscript(index: Int) -> SectionConfiguration { l[index] } }
final class ChapterBox { var l: [SectionConfiguration] = []; let make: (Cx) -> [Item]; init(_ m: @escaping (Cx) -> [Item]) { make = m }
    func read(_ cx: Cx) { var c = cx.down("sections"); c.env.chapters = true; var out: [Chapter] = [], loose: [Item] = []; func close() { if !loose.isEmpty { out.append(Chapter([], loose, [])); loose = [] } }; for i in make(c) { if let k = (i as? Chapter) ?? (i as? Around)?.chapter { close(); out.append(k) } else { loose.append(i) } }; close(); l = out.enumerated().map { SectionConfiguration(c: $1, n: $0) } } }
extension Around { var chapter: Chapter? { (inner as? Chapter) ?? (inner as? Around)?.chapter } }
public struct ForEachSectionCollection<Content>: RandomAccessCollection, Chaptered where Content: View { let b: ChapterBox; func read(_ cx: Cx) { b.read(cx) }; public var startIndex: Int { 0 }; public var endIndex: Int { b.l.count }; public subscript(index: Int) -> SectionConfiguration { b.l[index] } }
public struct ForEachSubviewCollection<Content>: RandomAccessCollection, Chaptered where Content: View { final class Box { var l: [Item] = []; let make: (Cx) -> [Item]; init(_ m: @escaping (Cx) -> [Item]) { make = m } }; let b: Box; func read(_ cx: Cx) { b.l = b.make(cx.down("subviews")) }; public var startIndex: Int { 0 }; public var endIndex: Int { b.l.count }; public subscript(index: Int) -> Subview { Subview(i: b.l[index], n: index) } }
extension ForEach where Content: View {
    public init<V>(sections view: V, @ViewBuilder content: @escaping (SectionConfiguration) -> Content) where Data == ForEachSectionCollection<V>, ID == SectionConfiguration.ID, V: View { data = .init(b: ChapterBox { build(view, $0) }); self.content = content; id = { $0.id } }
    public init<V>(subviews view: V, @ViewBuilder content: @escaping (Subview) -> Content) where Data == ForEachSubviewCollection<V>, ID == Subview.ID, V: View { data = .init(b: .init { build(view, $0) }); self.content = content; id = { $0.id } }
}
@available(macOS 12, *) extension TextField {
    public init<F>(value: Binding<F.FormatInput>, format: F, prompt: Text? = nil, @ViewBuilder label: () -> Label) where F: ParseableFormatStyle, F.FormatOutput == String { self.init(label(), Binding<String>(get: { format.format(value.wrappedValue) }, set: { if let n = try? format.parseStrategy.parse($0) { value.wrappedValue = n } }), prompt) }
    public init<F>(value: Binding<F.FormatInput?>, format: F, prompt: Text? = nil, @ViewBuilder label: () -> Label) where F: ParseableFormatStyle, F.FormatOutput == String { self.init(label(), Binding<String>(get: { value.wrappedValue.map { format.format($0) } ?? "" }, set: { if $0.isEmpty { value.wrappedValue = nil } else if let n = try? format.parseStrategy.parse($0) { value.wrappedValue = n } }), prompt) }
}
