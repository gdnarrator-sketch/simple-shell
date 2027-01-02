import AppKit
import Combine
import UniformTypeIdentifiers

// MARK: - surroundings that many views read

enum KTight {}; enum KShrink {}; enum KCase {}; enum KScale {}; enum KRender {}; enum KNoCorrect {}; enum KHead {}; enum KRedact {}; enum KType {}; enum KStore {}; enum KSubmitName {}; enum KBorder {}; enum KBack {}; enum KArrow {}; enum KBadge {}; enum KContent {}; enum KWin {}; enum KWinBar {}; enum KRowTall {}; enum KRowHead {}; enum KMenuOrder {}
public enum DynamicTypeSize: Hashable, Comparable, CaseIterable { case xSmall, small, medium, large, xLarge, xxLarge, xxxLarge, accessibility1, accessibility2, accessibility3, accessibility4, accessibility5; public var isAccessibilitySize: Bool { self >= .accessibility1 } }
public struct RedactionReasons: OptionSet { public let rawValue: Int; public init(rawValue: Int) { self.rawValue = rawValue }; public static let placeholder = Self(rawValue: 1), privacy = Self(rawValue: 2), invalidated = Self(rawValue: 4) }
public enum Prominence: Hashable { case standard, increased }
public struct SubmitLabel { let k: UInt8; public static var done: Self { .init(k: 0) }; public static var go: Self { .init(k: 1) }; public static var send: Self { .init(k: 2) }; public static var join: Self { .init(k: 3) }; public static var route: Self { .init(k: 4) }; public static var search: Self { .init(k: 5) }; public static var `return`: Self { .init(k: 6) }; public static var next: Self { .init(k: 7) }; public static var `continue`: Self { .init(k: 8) } }
public struct MenuOrder: Equatable, Hashable { let k: UInt8; public static let automatic = Self(k: 0), fixed = Self(k: 1), priority = Self(k: 2) }
public struct ButtonBorderShape: Equatable { let k: Int; public static let automatic = Self(k: 0), capsule = Self(k: 1), roundedRectangle = Self(k: 2), circle = Self(k: 3); public static func roundedRectangle(radius: CGFloat) -> Self { .init(k: 2) } }
public struct BadgeProminence: Hashable { let k: UInt8; public static let decreased = Self(k: 0), standard = Self(k: 1), increased = Self(k: 2) }
extension EnvironmentValues {
    public var allowsTightening: Bool { get { self[Key<KTight, Bool?>.self] ?? false } set { self[Key<KTight, Bool?>.self] = newValue } }
    public var minimumScaleFactor: CGFloat { get { self[Key<KShrink, CGFloat?>.self] ?? 1 } set { self[Key<KShrink, CGFloat?>.self] = newValue } }
    public var textCase: Text.Case? { get { self[Key<KCase, Text.Case?>.self] } set { self[Key<KCase, Text.Case?>.self] = newValue } }
    public var imageScale: Image.Scale { get { self[Key<KScale, Image.Scale?>.self] ?? .medium } set { self[Key<KScale, Image.Scale?>.self] = newValue } }
    public var symbolRenderingMode: SymbolRenderingMode? { get { self[Key<KRender, SymbolRenderingMode?>.self] } set { self[Key<KRender, SymbolRenderingMode?>.self] = newValue } }
    public var disableAutocorrection: Bool? { get { self[Key<KNoCorrect, Bool?>.self] } set { self[Key<KNoCorrect, Bool?>.self] = newValue } }
    public var autocorrectionDisabled: Bool { get { disableAutocorrection ?? false } set { disableAutocorrection = newValue } }
    public var headerProminence: Prominence { get { self[Key<KHead, Prominence?>.self] ?? .standard } set { self[Key<KHead, Prominence?>.self] = newValue } }
    public var redactionReasons: RedactionReasons { get { self[Key<KRedact, RedactionReasons?>.self] ?? [] } set { self[Key<KRedact, RedactionReasons?>.self] = newValue } }
    public var dynamicTypeSize: DynamicTypeSize { get { self[Key<KType, DynamicTypeSize?>.self] ?? .large } set { self[Key<KType, DynamicTypeSize?>.self] = newValue } }
    var defaultStore: UserDefaults { get { self[Key<KStore, UserDefaults?>.self] ?? .standard } set { self[Key<KStore, UserDefaults?>.self] = newValue } }
    var submitLabel: SubmitLabel { get { self[Key<KSubmitName, SubmitLabel?>.self] ?? .return } set { self[Key<KSubmitName, SubmitLabel?>.self] = newValue } }
    public var menuOrder: MenuOrder { get { self[Key<KMenuOrder, MenuOrder?>.self] ?? .automatic } set { self[Key<KMenuOrder, MenuOrder?>.self] = newValue } }
    public var buttonBorderShape: ButtonBorderShape { get { self[Key<KBorder, ButtonBorderShape?>.self] ?? .automatic } set { self[Key<KBorder, ButtonBorderShape?>.self] = newValue } }
    public var backgroundStyle: AnyShapeStyle? { get { self[Key<KBack, AnyShapeStyle?>.self] } set { self[Key<KBack, AnyShapeStyle?>.self] = newValue } }
    public var menuIndicatorVisibility: Visibility { get { self[Key<KArrow, Visibility?>.self] ?? .automatic } set { self[Key<KArrow, Visibility?>.self] = newValue } }
    public var badgeProminence: BadgeProminence { get { self[Key<KBadge, BadgeProminence?>.self] ?? .standard } set { self[Key<KBadge, BadgeProminence?>.self] = newValue } }
    var textContent: String? { get { self[Key<KContent, String?>.self] } set { self[Key<KContent, String?>.self] = newValue } }
    public var defaultMinListRowHeight: CGFloat { get { self[Key<KRowTall, CGFloat?>.self] ?? 24 } set { self[Key<KRowTall, CGFloat?>.self] = newValue } }
    public var defaultMinListHeaderHeight: CGFloat? { get { self[Key<KRowHead, CGFloat?>.self] } set { self[Key<KRowHead, CGFloat?>.self] = newValue } }
    public var displayScale: CGFloat { get { NSScreen.main?.backingScaleFactor ?? 1 } set {} }
    public var pixelLength: CGFloat { 1 / displayScale }
    public var locale: Locale { get { .current } set {} }
    public var calendar: Calendar { get { .current } set {} }
    public var timeZone: TimeZone { get { .current } set {} }
    public var accessibilityReduceMotion: Bool { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }
    public var accessibilityDifferentiateWithoutColor: Bool { false }
    public var accessibilityInvertColors: Bool { false }
    public var accessibilityVoiceOverEnabled: Bool { false }
    public var isFocused: Bool { false }
    public var isSearching: Bool { false }
}
extension View {
    public func allowsTightening(_ flag: Bool) -> some View { environment(\.allowsTightening, flag) }
    public func minimumScaleFactor(_ factor: CGFloat) -> some View { environment(\.minimumScaleFactor, factor) }
    public func textCase(_ textCase: Text.Case?) -> some View { environment(\.textCase, textCase) }
    public func imageScale(_ scale: Image.Scale) -> some View { environment(\.imageScale, scale) }
    public func symbolRenderingMode(_ mode: SymbolRenderingMode?) -> some View { environment(\.symbolRenderingMode, mode) }
    public func headerProminence(_ prominence: Prominence) -> some View { environment(\.headerProminence, prominence) }
    public func redacted(reason: RedactionReasons) -> some View { transformEnvironment(\.redactionReasons) { $0.formUnion(reason) } }
    public func unredacted() -> some View { environment(\.redactionReasons, []) }
    public func privacySensitive(_ sensitive: Bool = true) -> some View { self }
    public func dynamicTypeSize(_ size: DynamicTypeSize) -> some View { environment(\.dynamicTypeSize, size) }
    public func defaultAppStorage(_ store: UserDefaults) -> some View { environment(\.defaultStore, store) }
    public func submitLabel(_ submitLabel: SubmitLabel) -> some View { environment(\.submitLabel, submitLabel) }
    public func menuOrder(_ order: MenuOrder) -> some View { environment(\.menuOrder, order) }
    public func buttonBorderShape(_ shape: ButtonBorderShape) -> some View { environment(\.buttonBorderShape, shape) }
    public func backgroundStyle<S>(_ style: S) -> some View where S: ShapeStyle { modifier(_EnvironmentBackgroundStyleModifier(style: style)) }
    public func menuIndicator(_ visibility: Visibility) -> some View { environment(\.menuIndicatorVisibility, visibility) }
    public func badgeProminence(_ prominence: BadgeProminence) -> some View { environment(\.badgeProminence, prominence) }
    public func textContentType(_ contentType: NSTextContentType?) -> some View { environment(\.textContent, contentType?.rawValue) }
    public func tint<S>(_ tint: S?) -> some View where S: ShapeStyle { environment(\.tint, tint.map { AnyShapeStyle($0) }) }
}

// MARK: - modifiers written out in every app

@frozen public struct _ForegroundStyleModifier2<S1, S2>: ViewModifier where S1: ShapeStyle, S2: ShapeStyle { public var primary: S1; public var secondary: S2; public typealias Body = Never; @inlinable public init(primary: S1, secondary: S2) { self.primary = primary; self.secondary = secondary } }
extension _ForegroundStyleModifier2: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { _ForegroundStyleModifier(style: primary).change(cx, inner) } }
@frozen public struct _ForegroundStyleModifier3<S1, S2, S3>: ViewModifier where S1: ShapeStyle, S2: ShapeStyle, S3: ShapeStyle { public var primary: S1; public var secondary: S2; public var tertiary: S3; public typealias Body = Never; @inlinable public init(primary: S1, secondary: S2, tertiary: S3) { self.primary = primary; self.secondary = secondary; self.tertiary = tertiary } }
extension _ForegroundStyleModifier3: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { _ForegroundStyleModifier(style: primary).change(cx, inner) } }
@frozen public struct _CoordinateSpaceModifier<Name>: ViewModifier where Name: Hashable { public var name: Name; public typealias Body = Never; @inlinable public init(name: Name) { self.name = name } }
extension _CoordinateSpaceModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _TransactionModifier: ViewModifier { public var transform: (inout Transaction) -> Void; public typealias Body = Never; @inlinable public init(transform: @escaping (inout Transaction) -> Void) { self.transform = transform } }
extension _TransactionModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _AnimationView<Content>: View where Content: Equatable, Content: View { public var content: Content; public var animation: Animation?; @inlinable public init(content: Content, animation: Animation?) { self.content = content; self.animation = animation }; public typealias Body = Never; public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { .init(items: build(view.value.content, inputs.cx.down("moving"))) } }
@frozen public struct _FlipForRTLEffect: ViewModifier { public var isEnabled: Bool; public typealias Body = Never; @inlinable public init(isEnabled: Bool) { self.isEnabled = isEnabled } }
extension _FlipForRTLEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _LuminanceToAlphaEffect: ViewModifier { public typealias Body = Never; @inlinable public init() {} }
extension _LuminanceToAlphaEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct ProjectionTransform: Equatable { public var m11: CGFloat = 1.0, m12: CGFloat = 0.0, m13: CGFloat = 0.0; public var m21: CGFloat = 0.0, m22: CGFloat = 1.0, m23: CGFloat = 0.0; public var m31: CGFloat = 0.0, m32: CGFloat = 0.0, m33: CGFloat = 1.0; @inlinable public init() {}; @inlinable public init(_ m: CGAffineTransform) { m11 = m.a; m12 = m.b; m21 = m.c; m22 = m.d; m31 = m.tx; m32 = m.ty } }
@frozen public struct _ProjectionEffect: ViewModifier { public var transform: ProjectionTransform; public typealias Body = Never; @inlinable public init(transform: ProjectionTransform) { self.transform = transform } }
extension _ProjectionEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx).map { Moved($0, CGSize(width: transform.m31, height: transform.m32)) } } }
@frozen public struct _TransformEffect: ViewModifier { public var transform: CGAffineTransform; public typealias Body = Never; @inlinable public init(transform: CGAffineTransform) { self.transform = transform } }
extension _TransformEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx).map { Moved($0, CGSize(width: transform.tx, height: transform.ty)) } } }
@frozen public struct _ContainerShapeModifier<Shape_>: ViewModifier where Shape_: InsettableShape { public var shape: Shape_; public typealias Body = Never; @inlinable public init(shape: Shape_) { self.shape = shape } }
extension _ContainerShapeModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _PreferenceTransformModifier<Key>: ViewModifier where Key: PreferenceKey { public var transform: (inout Key.Value) -> Void; public typealias Body = Never; @inlinable public init(key _: Key.Type = Key.self, transform: @escaping (inout Key.Value) -> Void) { self.transform = transform } }
extension _PreferenceTransformModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { var c = cx; let b = Bag(nil); c.bag = b; let l = inner(c); var v = gather(Key.self, b); transform(&v); let id = ObjectIdentifier(Key.self); for (i, x) in b.all where i != id { cx.bag.add(i, x) }; cx.bag.add(id, v); return l } }
/// Something before or behind a view that is made of what the view reports.
struct Reads<K: PreferenceKey>: PlainModifier { let f: (K.Value) -> AnyView, al: Alignment, front: Bool; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { var c = cx; c.bag = Bag(cx.bag); let i = single(inner(c)); return [Beside(i, one(f(gather(K.self, c.bag)), cx.down("read")), al, front: front)] } }
@frozen public struct _BackgroundPreferenceModifier<Key, Content_>: ViewModifier where Key: PreferenceKey, Content_: View { public var transform: (Key.Value) -> Content_; public var alignment: Alignment; public typealias Body = Never; @inlinable public init(key: Key.Type = Key.self, transform: @escaping (Key.Value) -> Content_, alignment: Alignment = .center) { self.transform = transform; self.alignment = alignment } }
extension _BackgroundPreferenceModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let t = transform; return Reads<Key>(f: { AnyView(t($0)) }, al: alignment, front: false).change(cx, inner) } }
@frozen public struct _OverlayPreferenceModifier<Key, Content_>: ViewModifier where Key: PreferenceKey, Content_: View { public var transform: (Key.Value) -> Content_; public var alignment: Alignment; public typealias Body = Never; @inlinable public init(key: Key.Type = Key.self, transform: @escaping (Key.Value) -> Content_, alignment: Alignment = .center) { self.transform = transform; self.alignment = alignment } }
extension _OverlayPreferenceModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let t = transform; return Reads<Key>(f: { AnyView(t($0)) }, al: alignment, front: true).change(cx, inner) } }
@frozen public struct _GridCellSizeModifier: ViewModifier { public var count: Int; public var axis: Axis; public typealias Body = Never; @inlinable public init(count: Int, axis: Axis) { self.count = count; self.axis = axis } }
extension _GridCellSizeModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx).map { let a = Around($0); a.traits[ObjectIdentifier(GridSpan.self)] = count; return a } } }
struct GridSpan: _ViewTraitKey { static var defaultValue: Int { 1 } }
@frozen public struct _GridAlignmentModifier: ViewModifier { public var alignment: AlignmentKey; public typealias Body = Never; @inlinable public init(alignment: AlignmentKey) { self.alignment = alignment } }
extension _GridAlignmentModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _GridAnchorModifier: ViewModifier { public var anchor: UnitPoint; public typealias Body = Never; @inlinable public init(anchor: UnitPoint) { self.anchor = anchor } }
extension _GridAnchorModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _EnvironmentBackgroundStyleModifier<S>: ViewModifier where S: ShapeStyle { public var style: S; public typealias Body = Never; @inlinable public init(style: S) { self.style = style } }
extension _EnvironmentBackgroundStyleModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { var c = cx; c.env.backgroundStyle = AnyShapeStyle(style); return inner(c) } }
@frozen public struct _PushPopTransactionModifier<Content_>: ViewModifier where Content_: ViewModifier { public var content: Content_; public var base: _TransactionModifier; public typealias Body = Never; @inlinable public init(content: Content_, transform: @escaping (inout Transaction) -> Void) { self.content = content; base = .init(transform: transform) } }
extension _PushPopTransactionModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let go = withoutActuallyEscaping(inner) { i in Content_._makeView(modifier: _GraphValue(content), inputs: _ViewInputs(cx: cx.down("inner"))) { _, v in _ViewOutputs(items: i(v.cx)) }.items }; return go } }
public struct TypeSelectEquivalentKey: _ViewTraitKey { public static var defaultValue: Text? { nil } }
extension View {
    @inlinable public func gridCellColumns(_ count: Int) -> some View { return modifier(_GridCellSizeModifier(count: count, axis: .horizontal)) }
    public func gridColumnAlignment(_ guide: HorizontalAlignment) -> some View { modifier(_GridAlignmentModifier(alignment: guide.key)) }
    @inlinable public func gridCellAnchor(_ anchor: UnitPoint) -> some View { return modifier(_GridAnchorModifier(anchor: anchor)) }
    public func typeSelectEquivalent(_ text: Text?) -> some View { _trait(TypeSelectEquivalentKey.self, text) }
    public func typeSelectEquivalent<S>(_ string: S) -> some View where S: StringProtocol { _trait(TypeSelectEquivalentKey.self, Text(string)) }
}
@frozen public struct _AnchorWritingModifier<AnchorValue, Key>: ViewModifier where Key: PreferenceKey { let a: Anchor<AnchorValue>.Source, f: (Anchor<AnchorValue>) -> Key.Value; public typealias Body = Never; public init(anchor: Anchor<AnchorValue>.Source, transform: @escaping (Anchor<AnchorValue>) -> Key.Value) { a = anchor; f = transform } }
extension _AnchorWritingModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
extension View {
    @inlinable public func foregroundStyle<S1, S2>(_ primary: S1, _ secondary: S2) -> some View where S1: ShapeStyle, S2: ShapeStyle { return modifier(_ForegroundStyleModifier2(primary: primary, secondary: secondary)) }
    @inlinable public func foregroundStyle<S1, S2, S3>(_ primary: S1, _ secondary: S2, _ tertiary: S3) -> some View where S1: ShapeStyle, S2: ShapeStyle, S3: ShapeStyle { return modifier(_ForegroundStyleModifier3(primary: primary, secondary: secondary, tertiary: tertiary)) }
    @inlinable public func coordinateSpace<T>(name: T) -> some View where T: Hashable { return modifier(_CoordinateSpaceModifier(name: name)) }
    @inlinable public func transaction(_ transform: @escaping (inout Transaction) -> Void) -> some View { return modifier(_TransactionModifier(transform: transform)) }
    public func transaction<V>(value: V, _ transform: @escaping (inout Transaction) -> Void) -> some View where V: Equatable { self }
    @inlinable public func flipsForRightToLeftLayoutDirection(_ enabled: Bool) -> some View { return modifier(_FlipForRTLEffect(isEnabled: enabled)) }
    @inlinable public func luminanceToAlpha() -> some View { return modifier(_LuminanceToAlphaEffect()) }
    @inlinable public func projectionEffect(_ transform: ProjectionTransform) -> some View { return modifier(_ProjectionEffect(transform: transform)) }
    @inlinable public func transformEffect(_ transform: CGAffineTransform) -> some View { return modifier(_TransformEffect(transform: transform)) }
    @inlinable public func containerShape<T>(_ shape: T) -> some View where T: InsettableShape { return modifier(_ContainerShapeModifier(shape: shape)) }
    @inlinable public func scaleEffect(x: CGFloat = 1.0, y: CGFloat = 1.0, anchor: UnitPoint = .center) -> some View { return scaleEffect(CGSize(width: x, height: y), anchor: anchor) }
    @inlinable public func transformPreference<K>(_ key: K.Type = K.self, _ callback: @escaping (inout K.Value) -> Void) -> some View where K: PreferenceKey { return modifier(_PreferenceTransformModifier<K>(transform: callback)) }
    public func backgroundPreferenceValue<Key, T>(_ key: Key.Type = Key.self, @ViewBuilder _ transform: @escaping (Key.Value) -> T) -> some View where Key: PreferenceKey, T: View { modifier(_BackgroundPreferenceModifier<Key, T>(transform: transform)) }
    public func overlayPreferenceValue<Key, T>(_ key: Key.Type = Key.self, @ViewBuilder _ transform: @escaping (Key.Value) -> T) -> some View where Key: PreferenceKey, T: View { modifier(_OverlayPreferenceModifier<Key, T>(transform: transform)) }
    public func anchorPreference<A, K>(key _: K.Type = K.self, value: Anchor<A>.Source, transform: @escaping (Anchor<A>) -> K.Value) -> some View where K: PreferenceKey { modifier(_AnchorWritingModifier<A, K>(anchor: value, transform: transform)) }
    @inlinable public func background<S, T>(_ style: S, in shape: T, fillStyle: FillStyle = FillStyle()) -> some View where S: ShapeStyle, T: Shape { return modifier(_BackgroundShapeModifier(style: style, shape: shape, fillStyle: fillStyle)) }
    @inlinable public func background<S>(in shape: S, fillStyle: FillStyle = FillStyle()) -> some View where S: Shape { return modifier(_BackgroundShapeModifier(style: BackgroundStyle(), shape: shape, fillStyle: fillStyle)) }
    @inlinable public func background<S>(in shape: S, fillStyle: FillStyle = FillStyle()) -> some View where S: InsettableShape { return modifier(_InsettableBackgroundShapeModifier(style: BackgroundStyle(), shape: shape, fillStyle: fillStyle)) }
    @inlinable public func background(ignoresSafeAreaEdges edges: Edge.Set = .all) -> some View { return modifier(_BackgroundStyleModifier(style: BackgroundStyle(), ignoresSafeAreaEdges: edges)) }
    public func geometryGroup() -> some View { modifier(_GeometryGroupEffect()) }
}
extension View where Self: Equatable { @inlinable public func animation(_ animation: Animation?) -> some View { return _AnimationView(content: self, animation: animation) } }
extension ViewModifier { @inlinable public func concat<T>(_ modifier: T) -> ModifiedContent<Self, T> { return .init(content: self, modifier: modifier) }
    public func animation(_ animation: Animation?) -> some ViewModifier { _PushPopTransactionModifier(content: self) { _ in } }; public func transaction(_ transform: @escaping (inout Transaction) -> Void) -> some ViewModifier { _PushPopTransactionModifier(content: self, transform: transform) } }
@frozen public struct _SizedShape<S>: Shape where S: Shape { public var shape: S; public var size: CGSize; @inlinable init(shape: S, size: CGSize) { self.shape = shape; self.size = size }; public func path(in rect: CGRect) -> Path { shape.path(in: CGRect(origin: rect.origin, size: size)) }; public typealias AnimatableData = EmptyAnimatableData }
@frozen public struct ScaledShape<Content>: Shape where Content: Shape { public var shape: Content; public var scale: CGSize; public var anchor: UnitPoint; @inlinable public init(shape: Content, scale: CGSize, anchor: UnitPoint = .center) { self.shape = shape; self.scale = scale; self.anchor = anchor }; public func path(in r: CGRect) -> Path { let a = anchor.at(r); return shape.path(in: r).applying(CGAffineTransform(translationX: a.x, y: a.y).scaledBy(x: scale.width, y: scale.height).translatedBy(x: -a.x, y: -a.y)) }; public typealias AnimatableData = EmptyAnimatableData }
@frozen public struct TransformedShape<Content>: Shape where Content: Shape { public var shape: Content; public var transform: CGAffineTransform; @inlinable public init(shape: Content, transform: CGAffineTransform) { self.shape = shape; self.transform = transform }; public func path(in r: CGRect) -> Path { shape.path(in: r).applying(transform) }; public typealias AnimatableData = EmptyAnimatableData }
extension Shape {
    @inlinable public func size(_ size: CGSize) -> some Shape { return _SizedShape(shape: self, size: size) }
    @inlinable public func size(width: CGFloat, height: CGFloat) -> some Shape { return size(CGSize(width: width, height: height)) }
    @inlinable public func scale(x: CGFloat = 1, y: CGFloat = 1, anchor: UnitPoint = .center) -> ScaledShape<Self> { return ScaledShape(shape: self, scale: CGSize(width: x, height: y), anchor: anchor) }
    @inlinable public func scale(_ scale: CGFloat, anchor: UnitPoint = .center) -> ScaledShape<Self> { return self.scale(x: scale, y: scale, anchor: anchor) }
    @inlinable public func transform(_ transform: CGAffineTransform) -> TransformedShape<Self> { return TransformedShape(shape: self, transform: transform) }
    public func fill(style: FillStyle = FillStyle()) -> some View { _ShapeView<Self, ForegroundStyle>(shape: self, style: ForegroundStyle(), fillStyle: style) }
}
extension Path: Shape { public func path(in _: CGRect) -> Path { self }; public typealias AnimatableData = EmptyAnimatableData; public typealias Body = _ShapeView<Path, ForegroundStyle> }
extension InsettableShape { @inlinable public func strokeBorder(style: StrokeStyle, antialiased: Bool = true) -> some View { return inset(by: style.lineWidth * 0.5).stroke(style: style).fill(style: FillStyle(antialiased: antialiased)) }; @inlinable public func strokeBorder(lineWidth: CGFloat = 1, antialiased: Bool = true) -> some View { return strokeBorder(style: StrokeStyle(lineWidth: lineWidth), antialiased: antialiased) } }
@frozen public struct AnyGradient: ShapeStyle, Hashable { let c: Color; public func _apply(to shape: inout _ShapeStyle_Shape) { let k = c; LinearGradient(colors: [Color { k.ns.blended(withFraction: 0.18, of: .white) ?? k.ns }, k], startPoint: .top, endPoint: .bottom)._apply(to: &shape) } }
extension Color { public var gradient: AnyGradient { .init(c: self) } }

// MARK: - rows

public struct ListRowBackgroundTraitKey: _ViewTraitKey { public static var defaultValue: AnyView? { nil } }
public struct IsDeleteDisabledTraitKey: _ViewTraitKey { public static var defaultValue: Bool { false } }
public struct IsMoveDisabledTraitKey: _ViewTraitKey { public static var defaultValue: Bool { false } }
extension View {
    @inlinable public func listRowBackground<V>(_ view: V?) -> some View where V: View { return _trait(ListRowBackgroundTraitKey.self, view.map { AnyView($0) }) }
    @inlinable public func deleteDisabled(_ isDisabled: Bool) -> some View { return _trait(IsDeleteDisabledTraitKey.self, isDisabled) }
    @inlinable public func moveDisabled(_ isDisabled: Bool) -> some View { return _trait(IsMoveDisabledTraitKey.self, isDisabled) }
    public func listRowSeparatorTint(_ color: Color?, edges: VerticalEdge.Set = .all) -> some View { self }
    public func listSectionSeparator(_ visibility: Visibility, edges: VerticalEdge.Set = .all) -> some View { self }
    public func listSectionSeparatorTint(_ color: Color?, edges: VerticalEdge.Set = .all) -> some View { self }
    public func alternatingRowBackgrounds(_ behavior: AlternatingRowBackgroundBehavior = .enabled) -> some View { self }
}
public struct AlternatingRowBackgroundBehavior { public static let automatic = Self(), enabled = Self(), disabled = Self() }

// MARK: - styles

extension TextSelectability where Self == EnabledTextSelectability { public static var enabled: EnabledTextSelectability { .init() } }
extension TextSelectability where Self == DisabledTextSelectability { public static var disabled: DisabledTextSelectability { .init() } }
final class OwnStyle<C> { let make: (C) -> AnyView; init(_ m: @escaping (C) -> AnyView) { make = m } }
enum KOwn<C> {}
extension EnvironmentValues { var bunchLook: OwnStyle<ControlGroupStyleConfiguration>? { own(ControlGroupStyleConfiguration.self) }; var groupLook: OwnStyle<GroupBoxStyleConfiguration>? { own(GroupBoxStyleConfiguration.self) }; var foldLook: OwnStyle<DisclosureGroupStyleConfiguration>? { own(DisclosureGroupStyleConfiguration.self) }
    func own<C>(_ c: C.Type) -> OwnStyle<C>? { self[Key<KOwn<C>, OwnStyle<C>?>.self] }; mutating func set<C>(own s: OwnStyle<C>?) { self[Key<KOwn<C>, OwnStyle<C>?>.self] = s } }
public struct ProgressViewStyleConfiguration { public struct Label: View { let v: AnyView; public var body: some View { v } }; public struct CurrentValueLabel: View { let v: AnyView; public var body: some View { v } }; public let fractionCompleted: Double?; public var label: Label?; public var currentValueLabel: CurrentValueLabel? }
public protocol ProgressViewStyle { associatedtype Body: View; typealias Configuration = ProgressViewStyleConfiguration; @ViewBuilder func makeBody(configuration: Self.Configuration) -> Self.Body }
public struct DefaultProgressViewStyle: ProgressViewStyle { public init() {}; public func makeBody(configuration: Configuration) -> some View { Bar_(c: configuration, round: nil) } }
public struct LinearProgressViewStyle: ProgressViewStyle { public init() {}; public init(tint: Color) {}; public func makeBody(configuration: Configuration) -> some View { Bar_(c: configuration, round: false) } }
public struct CircularProgressViewStyle: ProgressViewStyle { public init() {}; public init(tint: Color) {}; public func makeBody(configuration: Configuration) -> some View { Bar_(c: configuration, round: true) } }
struct Bar_: View { let c: ProgressViewStyleConfiguration, round: Bool?; var body: some View { VStack(alignment: round ?? (c.fractionCompleted == nil) ? .center : .leading, spacing: 4) { if let l = c.label { l }; Meter(f: c.fractionCompleted, round: round ?? (c.fractionCompleted == nil)); if let l = c.currentValueLabel { l.font(.caption).foregroundColor(.secondary) } } } }
struct Meter: Plain { typealias Body = Never; var body: Never { fatalError() }; let f: Double?, round: Bool
    func make(_ cx: Cx) -> [Item] { let p = cx.slot.keep(round ? "ring" : "bar") { () -> NSProgressIndicator in let p = NSProgressIndicator(); p.style = round ? .spinning : .bar; p.minValue = 0; p.maxValue = 1; return p }; p.isIndeterminate = f == nil; p.controlSize = cx.env.controlSize == .small ? .small : cx.env.controlSize == .mini ? .mini : .regular; if let f = f { p.doubleValue = f } else { p.startAnimation(nil) }; let s: CGFloat = cx.env.controlSize == .small ? 16 : cx.env.controlSize == .mini ? 10 : 32, r = round
        return [Leaf(p) { a in r ? CGSize(width: s, height: s) : CGSize(width: max(a.w.map { $0 == .infinity ? 1e7 : $0 } ?? 100, 20), height: 6) }] }
    static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { .init(items: view.value.make(inputs.cx)) } }
extension ProgressViewStyle where Self == DefaultProgressViewStyle { public static var automatic: DefaultProgressViewStyle { .init() } }
extension ProgressViewStyle where Self == LinearProgressViewStyle { public static var linear: LinearProgressViewStyle { .init() } }
extension ProgressViewStyle where Self == CircularProgressViewStyle { public static var circular: CircularProgressViewStyle { .init() } }
public struct GroupBoxStyleConfiguration { public struct Label: View { let v: AnyView; public var body: some View { v } }; public struct Content: View { let v: AnyView; public var body: some View { v } }; public let label: Label; public let content: Content }
public protocol GroupBoxStyle { associatedtype Body: View; typealias Configuration = GroupBoxStyleConfiguration; @ViewBuilder func makeBody(configuration: Self.Configuration) -> Self.Body }
public struct DefaultGroupBoxStyle: GroupBoxStyle { public init() {}; public func makeBody(configuration c: Configuration) -> some View { VStack(alignment: .leading, spacing: 1) { c.label; c.content.padding(.horizontal, 4).padding(.vertical, 5).background(RoundedRectangle(cornerRadius: 6).fill(Color { .quaternaryLabelColor }.opacity(0.4))) } } }
extension GroupBoxStyle where Self == DefaultGroupBoxStyle { public static var automatic: DefaultGroupBoxStyle { .init() } }
public struct DisclosureGroupStyleConfiguration { public struct Label: View { let v: AnyView; public var body: some View { v } }; public struct Content: View { let v: AnyView; public var body: some View { v } }; public let label: Label; public let content: Content; @Binding public var isExpanded: Bool }
public protocol DisclosureGroupStyle { associatedtype Body: View; typealias Configuration = DisclosureGroupStyleConfiguration; @ViewBuilder func makeBody(configuration: Self.Configuration) -> Self.Body }
public struct AutomaticDisclosureGroupStyle: DisclosureGroupStyle { public init() {}; public func makeBody(configuration c: Configuration) -> some View { VStack(alignment: .leading) { c.label; if c.isExpanded { c.content } } } }
extension DisclosureGroupStyle where Self == AutomaticDisclosureGroupStyle { public static var automatic: AutomaticDisclosureGroupStyle { .init() } }
public protocol DatePickerStyle { static func _look() -> Int }
public struct DefaultDatePickerStyle: DatePickerStyle { public init() {}; public static func _look() -> Int { 0 } }; public struct FieldDatePickerStyle: DatePickerStyle { public init() {}; public static func _look() -> Int { 1 } }; public struct StepperFieldDatePickerStyle: DatePickerStyle { public init() {}; public static func _look() -> Int { 0 } }; public struct GraphicalDatePickerStyle: DatePickerStyle { public init() {}; public static func _look() -> Int { 2 } }; public struct CompactDatePickerStyle: DatePickerStyle { public init() {}; public static func _look() -> Int { 1 } }
extension DatePickerStyle where Self == DefaultDatePickerStyle { public static var automatic: DefaultDatePickerStyle { .init() } }
extension DatePickerStyle where Self == FieldDatePickerStyle { public static var field: FieldDatePickerStyle { .init() } }
extension DatePickerStyle where Self == StepperFieldDatePickerStyle { public static var stepperField: StepperFieldDatePickerStyle { .init() } }
extension DatePickerStyle where Self == GraphicalDatePickerStyle { public static var graphical: GraphicalDatePickerStyle { .init() } }
extension DatePickerStyle where Self == CompactDatePickerStyle { public static var compact: CompactDatePickerStyle { .init() } }
enum KDateLook {}
extension EnvironmentValues { var dateLook: Int { get { self[Key<KDateLook, Int?>.self] ?? 0 } set { self[Key<KDateLook, Int?>.self] = newValue } } }
public protocol TableStyle {}
public struct AutomaticTableStyle: TableStyle { public init() {} }; public struct InsetTableStyle: TableStyle { public init() {}; public init(alternatesRowBackgrounds: Bool) {} }; public struct BorderedTableStyle: TableStyle { public init() {}; public init(alternatesRowBackgrounds: Bool) {} }
extension TableStyle where Self == AutomaticTableStyle { public static var automatic: AutomaticTableStyle { .init() } }
extension TableStyle where Self == InsetTableStyle { public static var inset: InsetTableStyle { .init() }; public static func inset(alternatesRowBackgrounds: Bool) -> InsetTableStyle { .init() } }
extension TableStyle where Self == BorderedTableStyle { public static var bordered: BorderedTableStyle { .init() }; public static func bordered(alternatesRowBackgrounds: Bool) -> BorderedTableStyle { .init() } }
public protocol ControlGroupStyle { associatedtype Body: View; @ViewBuilder func makeBody(configuration: Configuration) -> Body; typealias Configuration = ControlGroupStyleConfiguration }
public struct ControlGroupStyleConfiguration { public struct Content: View { let v: AnyView; public var body: some View { v } }; public struct Label: View { let v: AnyView; public var body: some View { v } }; public let content: Content; public let label: Label }
protocol PlainGroup {}
public struct AutomaticControlGroupStyle: ControlGroupStyle, PlainGroup { public init() {}; public func makeBody(configuration: Configuration) -> some View { HStack(spacing: 2) { configuration.content } } }; public struct NavigationControlGroupStyle: ControlGroupStyle, PlainGroup { public init() {}; public func makeBody(configuration: Configuration) -> some View { HStack(spacing: 2) { configuration.content } } }; public struct MenuControlGroupStyle: ControlGroupStyle, PlainGroup { public init() {}; public func makeBody(configuration: Configuration) -> some View { HStack(spacing: 2) { configuration.content } } }; public struct CompactMenuControlGroupStyle: ControlGroupStyle, PlainGroup { public init() {}; public func makeBody(configuration: Configuration) -> some View { HStack(spacing: 2) { configuration.content } } }; public struct PaletteControlGroupStyle: ControlGroupStyle, PlainGroup { public init() {}; public func makeBody(configuration: Configuration) -> some View { HStack(spacing: 2) { configuration.content } } }
extension ControlGroupStyle where Self == AutomaticControlGroupStyle { public static var automatic: AutomaticControlGroupStyle { .init() } }
extension ControlGroupStyle where Self == NavigationControlGroupStyle { public static var navigation: NavigationControlGroupStyle { .init() } }
extension ControlGroupStyle where Self == MenuControlGroupStyle { public static var menu: MenuControlGroupStyle { .init() } }
extension ControlGroupStyle where Self == PaletteControlGroupStyle { public static var palette: PaletteControlGroupStyle { .init() } }
extension View {
    public func progressViewStyle<S>(_ style: S) -> some View where S: ProgressViewStyle { modifier(EnvChange { $0.set(own: OwnStyle<ProgressViewStyleConfiguration> { AnyView(style.makeBody(configuration: $0)) }) }) }
    public func groupBoxStyle<S>(_ style: S) -> some View where S: GroupBoxStyle { modifier(EnvChange { $0.set(own: OwnStyle<GroupBoxStyleConfiguration> { AnyView(style.makeBody(configuration: $0)) }) }) }
    public func disclosureGroupStyle<S>(_ style: S) -> some View where S: DisclosureGroupStyle { modifier(EnvChange { $0.set(own: style is AutomaticDisclosureGroupStyle ? nil : OwnStyle<DisclosureGroupStyleConfiguration> { AnyView(style.makeBody(configuration: $0)) }) }) }
    public func datePickerStyle<S>(_ style: S) -> some View where S: DatePickerStyle { modifier(EnvChange { $0.dateLook = S._look() }) }
    public func tableStyle<S>(_ style: S) -> some View where S: TableStyle { self }
    public func controlGroupStyle<S>(_ style: S) -> some View where S: ControlGroupStyle { modifier(EnvChange { $0.set(own: style is PlainGroup ? nil : OwnStyle<ControlGroupStyleConfiguration> { AnyView(style.makeBody(configuration: $0)) }) }) }
    public func presentedWindowStyle<S>(_ style: S) -> some View where S: WindowStyle { self }
    public func presentedWindowToolbarStyle<S>(_ style: S) -> some View where S: WindowToolbarStyle { self }
}

// MARK: - the rest

/// Addresses given to the program, and who wants to hear of them.
enum Opened { static let all = PassthroughSubject<URL, Never>() }
public struct SensoryFeedback: Equatable { let k: Int; public static let success = Self(k: 0), warning = Self(k: 1), error = Self(k: 2), selection = Self(k: 3), increase = Self(k: 4), decrease = Self(k: 5), start = Self(k: 6), stop = Self(k: 7), alignment = Self(k: 8), levelChange = Self(k: 9), impact = Self(k: 10); public static func impact(weight: SensoryFeedback.Weight = .medium, intensity: Double = 1) -> Self { .impact }; public struct Weight: Equatable { public static let light = Self(), medium = Self(), heavy = Self() } }
public protocol SymbolEffect {}
extension GaugeStyle where Self == AccessoryCircularGaugeStyle { public static var accessoryCircular: AccessoryCircularGaugeStyle { .init() } }
public struct DefaultGaugeStyle: GaugeStyle { public init() {}; public func makeBody(configuration: GaugeStyleConfiguration) -> some View { EmptyView() } }
extension GaugeStyle where Self == DefaultGaugeStyle { public static var automatic: DefaultGaugeStyle { .init() } }
public struct PhaseAnimator<Phase, Content>: View where Phase: Equatable, Content: View { let p: [Phase], c: (Phase) -> Content; @State var n = 0
    public init<S>(_ phases: S, @ViewBuilder content: @escaping (Phase) -> Content, animation: @escaping (Phase) -> Animation? = { _ in .default }) where Phase == S.Element, S: Sequence { p = Array(phases); c = content }
    public init<S>(_ phases: S, trigger: some Equatable, @ViewBuilder content: @escaping (Phase) -> Content, animation: @escaping (Phase) -> Animation? = { _ in .default }) where Phase == S.Element, S: Sequence { p = Array(phases); c = content }
    public var body: some View { c(p[min(n, p.count - 1)]) } }
extension View {
    public func onOpenURL(perform action: @escaping (URL) -> Void) -> some View { onReceive(Opened.all, perform: action) }
    public func handlesExternalEvents(preferring: Set<String>, allowing: Set<String>) -> some View { self }
    public func onCopyCommand(perform payloadAction: (() -> [NSItemProvider])?) -> some View { self }
    public func onCutCommand(perform payloadAction: (() -> [NSItemProvider])?) -> some View { self }
    public func onPasteCommand(of supportedContentTypes: [UTType], perform payloadAction: @escaping ([NSItemProvider]) -> Void) -> some View { self }
    public func touchBar<Content>(@ViewBuilder content: () -> Content) -> some View where Content: View { self }
    public func focusedObject<T>(_ object: T) -> some View where T: ObservableObject { modifier(SaysObject<T>(o: object)) }
    public func focusedObject<T>(_ object: T?) -> some View where T: ObservableObject { modifier(SaysObject<T>(o: object)) }
    public func focusedSceneObject<T>(_ object: T) -> some View where T: ObservableObject { modifier(SaysObject<T>(o: object)) }
    public func focusedSceneObject<T>(_ object: T?) -> some View where T: ObservableObject { modifier(SaysObject<T>(o: object)) }
    public func safeAreaPadding(_ insets: EdgeInsets) -> some View { padding(insets) }
    public func safeAreaPadding(_ edges: Edge.Set = .all, _ length: CGFloat? = nil) -> some View { padding(edges, length) }
    public func safeAreaPadding(_ length: CGFloat) -> some View { padding(length) }
    public func containerRelativeFrame(_ axes: Axis.Set, alignment: Alignment = .center) -> some View { frame(maxWidth: axes.contains(.horizontal) ? .infinity : nil, maxHeight: axes.contains(.vertical) ? .infinity : nil, alignment: alignment) }
    public func sensoryFeedback<T>(_ feedback: SensoryFeedback, trigger: T) -> some View where T: Equatable { self }
    public func scrollPosition(id: Binding<(some Hashable)?>, anchor: UnitPoint? = nil) -> some View { self }
    public func scrollTargetLayout(isEnabled: Bool = true) -> some View { self }
    public func scrollClipDisabled(_ disabled: Bool = true) -> some View { self }
    public func defaultScrollAnchor(_ anchor: UnitPoint?) -> some View { self }
    public func phaseAnimator<Phase>(_ phases: some Sequence<Phase>, @ViewBuilder content: @escaping (PlaceholderContentView<Self>, Phase) -> some View, animation: @escaping (Phase) -> Animation? = { _ in .default }) -> some View where Phase: Equatable { let me = PlaceholderContentView<Self>(v: AnyView(self)); return PhaseAnimator(phases, content: { content(me, $0) }, animation: animation) }
    public func alert<Item>(item: Binding<Item?>, content: (Item) -> Alert) -> some View where Item: Identifiable { let a = item.wrappedValue.map(content); return alert(isPresented: Binding(get: { item.wrappedValue != nil }, set: { if !$0 { item.wrappedValue = nil } })) { a ?? Alert(title: Text(verbatim: "")) } }
    public func fileMover(isPresented: Binding<Bool>, file: URL?, onCompletion: @escaping (_ result: Result<URL, Error>) -> Void) -> some View { modifier(Picks(on: isPresented) { w in guard let u = file else { isPresented.wrappedValue = false; return }; let p = NSOpenPanel(); p.canChooseDirectories = true; p.canChooseFiles = false; let end: (NSApplication.ModalResponse) -> Void = { r in isPresented.wrappedValue = false; if r == .OK, let d = p.url { let to = d.appendingPathComponent(u.lastPathComponent); do { try FileManager.default.moveItem(at: u, to: to); onCompletion(.success(to)) } catch { onCompletion(.failure(error)) } } }; if let w = w { p.beginSheetModal(for: w, completionHandler: end) } else { end(p.runModal()) } }) }
}

// MARK: - what the front window says about itself

public protocol FocusedValueKey { associatedtype Value }
public struct FocusedValues { var all: [ObjectIdentifier: Any] = [:]; public subscript<Key>(key: Key.Type) -> Key.Value? where Key: FocusedValueKey { get { all[ObjectIdentifier(key)] as? Key.Value } set { all[ObjectIdentifier(key)] = newValue } } }
enum Front { static var things: [ObjectIdentifier: AnyObject] = [:]; static var now = FocusedValues(); static let changed = PassthroughSubject<Void, Never>() }
@propertyWrapper public struct FocusedValue<Value>: DynamicProperty, Held { let path: KeyPath<FocusedValues, Value?>; public init(_ keyPath: KeyPath<FocusedValues, Value?>) { path = keyPath }; public var wrappedValue: Value? { Front.now[keyPath: path] }
    mutating func hold(_ cx: Cx, _ at: Int) { let h = cx.host; _ = cx.slot.keep("front\(at)") { Front.changed.sink { [weak h] in h?.invalidate("focused value") } } } }
@propertyWrapper public struct FocusedBinding<Value>: DynamicProperty, Held { let path: KeyPath<FocusedValues, Binding<Value>?>; public init(_ keyPath: KeyPath<FocusedValues, Binding<Value>?>) { path = keyPath }; public var wrappedValue: Value? { get { Front.now[keyPath: path]?.wrappedValue } nonmutating set { if let v = newValue { Front.now[keyPath: path]?.wrappedValue = v } } }; public var projectedValue: Binding<Value?> { let p = path; return Binding(get: { Front.now[keyPath: p]?.wrappedValue }, set: { if let v = $0 { Front.now[keyPath: p]?.wrappedValue = v } }) }
    mutating func hold(_ cx: Cx, _ at: Int) { let h = cx.host; _ = cx.slot.keep("front\(at)") { Front.changed.sink { [weak h] in h?.invalidate("focused value") } } } }
@propertyWrapper @frozen public struct FocusedObject<ObjectType>: DynamicProperty, Held where ObjectType: ObservableObject { @usableFromInline var _store: ObjectType?; @usableFromInline var _seed: Int = 0; public init() {}; public var wrappedValue: ObjectType? { _store }
    @dynamicMemberLookup @frozen public struct Wrapper { @usableFromInline let root: ObjectType; public subscript<T>(dynamicMember keyPath: ReferenceWritableKeyPath<ObjectType, T>) -> Binding<T> { let r = root; return Binding(get: { r[keyPath: keyPath] }, set: { r[keyPath: keyPath] = $0 }) } }
    public var projectedValue: FocusedObject<ObjectType>.Wrapper? { _store.map { .init(root: $0) } }
    mutating func hold(_ cx: Cx, _ at: Int) { _store = Front.things[ObjectIdentifier(ObjectType.self)] as? ObjectType; let h = cx.host; _ = cx.slot.keep("front\(at)") { Front.changed.sink { [weak h] in h?.invalidate("focused value") } }; if let s = _store { watch(s, cx, at + 1000) } } }
struct SaysObject<O: ObservableObject>: ViewModifier, PlainModifier { typealias Body = Never; let o: O?; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let k = ObjectIdentifier(O.self), was = Front.things[k]; Front.things[k] = o; if was !== o { DispatchQueue.main.async { Front.changed.send() } }; return inner(cx) } }
struct Says<V>: ViewModifier, PlainModifier { typealias Body = Never; let p: WritableKeyPath<FocusedValues, V?>, v: V?; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let was = Front.now[keyPath: p]; Front.now[keyPath: p] = v; if (was == nil) != (v == nil) || (was as? AnyHashable) != (v as? AnyHashable) { DispatchQueue.main.async { Front.changed.send() } }; return inner(cx) } }
extension View {
    public func focusedValue<Value>(_ keyPath: WritableKeyPath<FocusedValues, Value?>, _ value: Value) -> some View { modifier(Says(p: keyPath, v: value)) }
    public func focusedValue<Value>(_ keyPath: WritableKeyPath<FocusedValues, Value?>, _ value: Value?) -> some View { modifier(Says(p: keyPath, v: value)) }
    public func focusedSceneValue<T>(_ keyPath: WritableKeyPath<FocusedValues, T?>, _ value: T) -> some View { modifier(Says(p: keyPath, v: value)) }
    public func focusedSceneValue<T>(_ keyPath: WritableKeyPath<FocusedValues, T?>, _ value: T?) -> some View { modifier(Says(p: keyPath, v: value)) }
}
