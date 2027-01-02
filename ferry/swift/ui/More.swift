import AppKit
import Combine

// MARK: - what views say about themselves to what holds them

public protocol _ViewTraitKey { associatedtype Value; static var defaultValue: Value { get } }
public struct TagValueTraitKey<V>: _ViewTraitKey where V: Hashable {
    @frozen public enum Value { case untagged; case tagged(V) }
    public static var defaultValue: Value { .untagged }
}
struct IsAuxiliaryContentTraitKey: _ViewTraitKey { static var defaultValue: Bool { false } }
@frozen public struct _TraitWritingModifier<Trait>: ViewModifier where Trait: _ViewTraitKey { public let value: Trait.Value; public typealias Body = Never; @inlinable public init(value: Trait.Value) { self.value = value } }
private protocol SomeTag { var tag: AnyHashable? { get } }
extension TagValueTraitKey.Value: SomeTag { var tag: AnyHashable? { if case .tagged(let v) = self { return AnyHashable(v) }; return nil } }
func tagged(_ t: AnyHashable?, _ l: [Item]) -> [Item] { guard let t = t else { return l }; return l.map { let a = Around($0); a.tag = t; return a } }
extension _TraitWritingModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] {
    let l = inner(cx); if let t = value as? SomeTag { return tagged(t.tag, l) }
    if let e = value as? EdgeInsets?, Trait.self == ListRowInsetsTraitKey.self { return l.map { let a = Around($0); a.rowInsets = e; return a } }
    if let w = value as? Double, Trait.self == LayoutPriorityTraitKey.self { return Weighted(w: w).change(cx) { _ in l } }
    let k = ObjectIdentifier(Trait.self), rows = Trait.self == OnDeleteTraitKey.self || Trait.self == OnMoveTraitKey.self, v: Any = value
    return l.enumerated().map { n, i in let a = Around(i); a.traits[k] = v; if rows { a.traits[ObjectIdentifier(RowNumber.self)] = n }; return a } } }
public struct ListRowInsetsTraitKey: _ViewTraitKey { public static var defaultValue: EdgeInsets? { nil } }
@frozen public struct _TagTraitWritingModifier<V>: ViewModifier where V: Hashable { @usableFromInline let value: V; @usableFromInline let includeOptional: Bool; public typealias Body = Never; @inlinable public init(value: V, includeOptional: Bool = true) { self.value = value; self.includeOptional = includeOptional } }
extension _TagTraitWritingModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { tagged(AnyHashable(value), inner(cx)) } }
extension View {
    public func _trait<K>(_ key: K.Type, _ value: K.Value) -> some View where K: _ViewTraitKey { modifier(_TraitWritingModifier<K>(value: value)) }
    public func tag<V>(_ tag: V) -> some View where V: Hashable { _trait(TagValueTraitKey<V>.self, .tagged(tag)) }
    public func tag<V>(_ tag: V, includeOptional: Bool = true) -> some View where V: Hashable { modifier(_TagTraitWritingModifier(value: tag, includeOptional: includeOptional)) }
    public func listRowInsets(_ insets: EdgeInsets?) -> some View { _trait(ListRowInsetsTraitKey.self, insets) }
}
@frozen public struct IDView<Content, ID>: View where Content: View, ID: Hashable {
    @usableFromInline var content: Content
    @usableFromInline var id: ID
    @inlinable public init(_ content: Content, id: ID) { self.content = content; self.id = id }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let v = view.value; let l = build(v.content, inputs.cx.down(AnyHashable(v.id))); for i in l where i.mark == nil { i.mark = AnyHashable(v.id) }; return _ViewOutputs(items: l) }
}
extension View { @inlinable public func id<ID>(_ id: ID) -> some View where ID: Hashable { return IDView(self, id: id) } }

// MARK: - moments

@frozen public struct _AppearanceActionModifier: ViewModifier { public var appear: (() -> Void)?; public var disappear: (() -> Void)?; public typealias Body = Never; @inlinable public init(appear: (() -> Void)? = nil, disappear: (() -> Void)? = nil) { self.appear = appear; self.disappear = disappear } }
extension _AppearanceActionModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let l = inner(cx); if cx.slot.kept["came"] == nil { cx.slot.kept["came"] = true; if let f = appear { cx.host.after.append { f() } } }; if let f = disappear { cx.slot.gone = [f] }; return l } }
@frozen public struct _ValueActionModifier<Value>: ViewModifier where Value: Equatable { public var value: Value; public var action: (Value) -> Void; public typealias Body = Never; @inlinable public init(value: Value, action: @escaping (Value) -> Void) { (self.value, self.action) = (value, action) } }
extension _ValueActionModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let l = inner(cx), was = cx.slot.kept["was"] as? Value, v = value, f = action; cx.slot.kept["was"] = v; if let w = was, w != v { cx.host.after.append { f(v) } }; return l } }
@frozen public struct SubscriptionView<PublisherType, Content>: View where PublisherType: Publisher, Content: View, PublisherType.Failure == Never {
    public var content: Content
    public var publisher: PublisherType
    public var action: (PublisherType.Output) -> Void
    @inlinable public init(content: Content, publisher: PublisherType, action: @escaping (PublisherType.Output) -> Void) { self.content = content; self.publisher = publisher; self.action = action }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let v = view.value; return _ViewOutputs(items: Hears(p: v.publisher, f: v.action).change(inputs.cx) { build(v.content, $0.down("in")) }) }
}
extension View {
    @inlinable public func onAppear(perform action: (() -> Void)? = nil) -> some View { return modifier(_AppearanceActionModifier(appear: action, disappear: nil)) }
    @inlinable public func onDisappear(perform action: (() -> Void)? = nil) -> some View { return modifier(_AppearanceActionModifier(appear: nil, disappear: action)) }
    @inlinable public func onReceive<P>(_ publisher: P, perform action: @escaping (P.Output) -> Void) -> some View where P: Publisher, P.Failure == Never { return SubscriptionView(content: self, publisher: publisher, action: action) }
    @inlinable public func onChange<V>(of value: V, perform action: @escaping (_ newValue: V) -> Void) -> some View where V: Equatable { return modifier(_ValueActionModifier(value: value, action: action)) }
}

// MARK: - looks

@frozen public struct _EnvironmentKeyTransformModifier<Value>: ViewModifier { public var keyPath: WritableKeyPath<EnvironmentValues, Value>; public var transform: (inout Value) -> Void; public typealias Body = Never; @inlinable public init(keyPath: WritableKeyPath<EnvironmentValues, Value>, transform: @escaping (inout Value) -> Void) { self.keyPath = keyPath; self.transform = transform } }
extension _EnvironmentKeyTransformModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { var c = cx; transform(&c.env[keyPath: keyPath]); return inner(c) } }
@frozen public struct HierarchicalShapeStyle: ShapeStyle { var id: UInt32
    public static let primary = HierarchicalShapeStyle(id: 0), secondary = HierarchicalShapeStyle(id: 1), tertiary = HierarchicalShapeStyle(id: 2), quaternary = HierarchicalShapeStyle(id: 3)
    var color: Color { let i = id; return Color { [NSColor.labelColor, .secondaryLabelColor, .tertiaryLabelColor, .quaternaryLabelColor][min(Int(i), 3)] } }
    public func _apply(to shape: inout _ShapeStyle_Shape) { color._apply(to: &shape) } }
extension ShapeStyle where Self == HierarchicalShapeStyle { public static var primary: HierarchicalShapeStyle { .primary }; public static var secondary: HierarchicalShapeStyle { .secondary }; public static var tertiary: HierarchicalShapeStyle { .tertiary }; public static var quaternary: HierarchicalShapeStyle { .quaternary } }
extension ShapeStyle where Self == Color { public static var red: Color { .red }; public static var green: Color { .green }; public static var blue: Color { .blue }; public static var orange: Color { .orange }; public static var yellow: Color { .yellow }; public static var gray: Color { .gray }; public static var black: Color { .black }; public static var white: Color { .white }; public static var clear: Color { .clear }; public static var pink: Color { .pink }; public static var purple: Color { .purple } }
@frozen public struct _OpacityShapeStyle<Style>: ShapeStyle where Style: ShapeStyle { @usableFromInline var style: Style; @usableFromInline var opacity: Float; @inlinable init(style: Style, opacity: Float) { self.style = style; self.opacity = opacity }
    public func _apply(to shape: inout _ShapeStyle_Shape) { style._apply(to: &shape); if let f = shape.fill { let o = opacity; shape.fill = { c, r, p in c.saveGState(); c.setAlpha(CGFloat(o)); f(c, r, p); c.restoreGState() } } } }
extension ShapeStyle { @inlinable public func opacity(_ opacity: Double) -> some ShapeStyle { return _OpacityShapeStyle(style: self, opacity: Float(opacity)) } }
func asColor<S: ShapeStyle>(_ s: S) -> Color? { (s as? Color) ?? (s as? HierarchicalShapeStyle)?.color ?? (s as? AnyShapeStyle).flatMap { ($0.storage as? SomeHeld)?.color } }
protocol SomeHeld { var color: Color? { get } }
extension AnyShapeStyle.Held: SomeHeld { var color: Color? { asColor(s) } }
@frozen public struct _ForegroundStyleModifier<Style>: ViewModifier where Style: ShapeStyle { public var style: Style; public typealias Body = Never; @inlinable public init(style: Style) { self.style = style } }
extension _ForegroundStyleModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { var c = cx; if let k = asColor(style) { c.env.foregroundColor = k }; c.env.foregroundStyle_ = AnyShapeStyle(style); return inner(c) } }
enum KFore {}
extension EnvironmentValues { var foregroundStyle_: AnyShapeStyle? { get { self[Key<KFore, AnyShapeStyle?>.self] } set { self[Key<KFore, AnyShapeStyle?>.self] = newValue } } }
extension View { @inlinable public func foregroundStyle<S>(_ style: S) -> some View where S: ShapeStyle { return modifier(_ForegroundStyleModifier(style: style)) } }
@frozen public struct _StrokedShape<S>: Shape where S: Shape { public var shape: S; public var style: StrokeStyle; @inlinable public init(shape: S, style: StrokeStyle) { self.shape = shape; self.style = style }
    public func path(in rect: CGRect) -> Path { var p = shape.path(in: rect).cgPath; if !style.dash.isEmpty { p = p.copy(dashingWithPhase: style.dashPhase, lengths: style.dash) }; return Path(p.copy(strokingWithWidth: style.lineWidth, lineCap: style.lineCap, lineJoin: style.lineJoin, miterLimit: style.miterLimit)) }
    public typealias AnimatableData = EmptyAnimatableData }
extension Shape {
    @inlinable public func stroke(style: StrokeStyle) -> some Shape { return _StrokedShape(shape: self, style: style) }
    @inlinable public func stroke(lineWidth: CGFloat = 1) -> some Shape { return stroke(style: StrokeStyle(lineWidth: lineWidth)) }
    @inlinable public func stroke<S>(_ content: S, style: StrokeStyle) -> some View where S: ShapeStyle { return stroke(style: style).fill(content) }
    @inlinable public func stroke<S>(_ content: S, lineWidth: CGFloat = 1) -> some View where S: ShapeStyle { return stroke(content, style: StrokeStyle(lineWidth: lineWidth)) }
}
@frozen public struct Angle: Equatable { public var radians: Double; @inlinable public var degrees: Double { get { return radians * (180.0 / .pi) } set { radians = newValue * (.pi / 180.0) } }; @inlinable public init() { self.init(radians: 0) }; @inlinable public init(radians: Double) { self.radians = radians }; @inlinable public init(degrees: Double) { self.init(radians: degrees * (.pi / 180.0)) }; @inlinable public static func radians(_ radians: Double) -> Angle { return Angle(radians: radians) }; @inlinable public static func degrees(_ degrees: Double) -> Angle { return Angle(degrees: degrees) } }
@frozen public struct _RotationEffect: ViewModifier { public var angle: Angle; public var anchor: UnitPoint; public typealias Body = Never; @inlinable public init(angle: Angle, anchor: UnitPoint = .center) { self.angle = angle; self.anchor = anchor } }
extension _RotationEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let b = cx.slot.keep("turn") { Box() }, a = angle.degrees; return [Inside(single(inner(cx)), b) { b, _ in b.frameCenterRotation = -a }] } }
extension View {
    @inlinable public func rotationEffect(_ angle: Angle, anchor: UnitPoint = .center) -> some View { return modifier(_RotationEffect(angle: angle, anchor: anchor)) }
    public func contentShape<S>(_ shape: S, eoFill: Bool = false) -> some View where S: Shape { modifier(_ContentShapeModifier(shape: shape, eoFill: eoFill)) }
    public func navigationTitle<S>(_ title: S) -> some View where S: StringProtocol { modifier(Titled(t: String(title))) }
    public func navigationTitle(_ titleKey: LocalizedStringKey) -> some View { modifier(Titled(t: titleKey.text(nil, nil))) }
    public func navigationTitle(_ title: Text) -> some View { modifier(Titled(t: title.made(nil).string)) }
}
struct Titled: ViewModifier, PlainModifier { typealias Body = Never; let t: String; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let h = cx.host, t = t; cx.host.after.append { if let w = h.view?.window, w.contentView === h.view, w.title != t { w.title = t } }; return inner(cx) } }
@frozen public struct SafeAreaRegions: OptionSet { public let rawValue: UInt; @inlinable public init(rawValue: UInt) { self.rawValue = rawValue }; public static let container = SafeAreaRegions(rawValue: 1), keyboard = SafeAreaRegions(rawValue: 2), all = SafeAreaRegions(rawValue: .max) }
@frozen public struct _ContentShapeModifier<ContentShape>: ViewModifier where ContentShape: Shape { public var shape: ContentShape; public var eoFill: Bool; public typealias Body = Never; @inlinable public init(shape: ContentShape, eoFill: Bool = false) { self.shape = shape; self.eoFill = eoFill } }
extension _ContentShapeModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _FixedSizeLayout: ViewModifier { @usableFromInline var horizontal: Bool; @usableFromInline var vertical: Bool; public typealias Body = Never; @inlinable public init(horizontal: Bool = true, vertical: Bool = true) { self.horizontal = horizontal; self.vertical = vertical } }
extension _FixedSizeLayout: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { Fixed(h: horizontal, v: vertical).change(cx, inner) } }
@frozen public struct _AspectRatioLayout: ViewModifier { public var aspectRatio: CGFloat?; public var contentMode: ContentMode; public typealias Body = Never; @inlinable public init(aspectRatio: CGFloat?, contentMode: ContentMode) { self.aspectRatio = aspectRatio; self.contentMode = contentMode } }
extension _AspectRatioLayout: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { Shaped(r: aspectRatio, m: contentMode).change(cx, inner) } }
extension View {
    @inlinable public func fixedSize(horizontal: Bool, vertical: Bool) -> some View { return modifier(_FixedSizeLayout(horizontal: horizontal, vertical: vertical)) }
    @inlinable public func fixedSize() -> some View { return fixedSize(horizontal: true, vertical: true) }
    @inlinable public func aspectRatio(_ aspectRatio: CGFloat? = nil, contentMode: ContentMode) -> some View { return modifier(_AspectRatioLayout(aspectRatio: aspectRatio, contentMode: contentMode)) }
    @inlinable public func aspectRatio(_ aspectRatio: CGSize, contentMode: ContentMode) -> some View { return self.aspectRatio(aspectRatio.width / aspectRatio.height, contentMode: contentMode) }
}
@frozen public struct EquatableView<Content>: View where Content: Equatable, Content: View { public var content: Content; @inlinable public init(content: Content) { self.content = content }; public typealias Body = Never; public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { _ViewOutputs(items: build(view.value.content, inputs.cx.down("equal"))) } }
extension View where Self: Equatable { @inlinable public func equatable() -> EquatableView<Self> { return EquatableView(content: self) } }
@frozen public enum Visibility: Hashable, CaseIterable { case automatic, visible, hidden }
extension Image {
    public enum TemplateRenderingMode { case template, original }
    public func renderingMode(_ renderingMode: TemplateRenderingMode?) -> Image { guard let m = renderingMode else { return self }; var i = self; let f = provider.f; i.provider = Source { e in guard let n = f(e)?.copy() as? NSImage else { return nil }; n.isTemplate = m == .template; return n }; i.provider.stretch = provider.stretch; return i }
}
extension LocalizedStringKey.StringInterpolation {
    public mutating func appendInterpolation<T>(_ value: T, specifier: String) where T: _FormatSpecifiable { key += specifier; a.append(.init(v: value._arg)) }
    public mutating func appendInterpolation(_ text: Text) { key += "%@"; a.append(.init(v: text.made(nil).string as NSString)) }
}
extension CGFloat: _FormatSpecifiable { public var _arg: CGFloat { self }; public var _specifier: String { "%lf" } }
extension Float: _FormatSpecifiable { public var _arg: Float { self }; public var _specifier: String { "%f" } }
extension UInt: _FormatSpecifiable { public var _arg: UInt64 { UInt64(self) }; public var _specifier: String { "%llu" } }
extension Int32: _FormatSpecifiable { public var _arg: Int32 { self }; public var _specifier: String { "%d" } }
extension Int64: _FormatSpecifiable { public var _arg: Int64 { self }; public var _specifier: String { "%lld" } }

// MARK: - pointer over a view

final class Over: Box { var f: ((Bool) -> Void)?; override func updateTrackingAreas() { super.updateTrackingAreas(); for t in trackingAreas { removeTrackingArea(t) }; addTrackingArea(NSTrackingArea(rect: bounds, options: [.mouseEnteredAndExited, .activeInActiveApp, .inVisibleRect], owner: self, userInfo: nil)) }
    override func mouseEntered(with e: NSEvent) { f?(true) }
    override func mouseExited(with e: NSEvent) { f?(false) } }
@frozen public struct _HoverRegionModifier: ViewModifier { public let callback: (Bool) -> Void; public typealias Body = Never; @inlinable public init(_ callback: @escaping (Bool) -> Void) { self.callback = callback } }
extension _HoverRegionModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let b = cx.slot.keep("over") { Over() }; b.f = callback; return [Inside(single(inner(cx)), b) { b, _ in b.updateTrackingAreas() }] } }
extension View { @inlinable public func onHover(perform action: @escaping (Bool) -> Void) -> some View { return modifier(_HoverRegionModifier(action)) } }

// MARK: - keys go here

@frozen @propertyWrapper public struct FocusState<Value>: DynamicProperty, Held where Value: Hashable {
    @frozen @propertyWrapper public struct Binding { @usableFromInline var binding: OwnBinding; public var wrappedValue: Value { get { binding.wrappedValue } nonmutating set { binding.wrappedValue = newValue } }; public var projectedValue: FocusState<Value>.Binding { self } }
    @usableFromInline typealias OwnBinding = SwiftUJ.Binding<Value>
    @usableFromInline var value: Value
    @usableFromInline var location: AnyLocation<Value>?
    @usableFromInline var resetValue: Value
    public var wrappedValue: Value { get { location?.get() ?? value } nonmutating set { location?.set(newValue) } }
    public var projectedValue: FocusState<Value>.Binding { .init(binding: location.map { .init(location: $0) } ?? .constant(value)) }
    public init() where Value == Bool { value = false; resetValue = false }
    public init<T>() where Value == T?, T: Hashable { value = nil; resetValue = nil }
    mutating func hold(_ cx: Cx, _ at: Int) { let v = value; let l = cx.slot.keep("focus\(at)") { Cell(v, cx.host) }; location = l; value = l.v }
}
struct Focuses<V: Hashable>: ViewModifier, PlainModifier { typealias Body = Never; let b: FocusState<V>.Binding, v: V
    func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let l = inner(cx); if b.wrappedValue == v, cx.slot.kept["had"] as? Bool != true, let f = l.first.flatMap({ leaf($0) }) { cx.slot.kept["had"] = true; cx.host.after.append { DispatchQueue.main.async { f.window?.makeFirstResponder(f) } } } else if b.wrappedValue != v { cx.slot.kept["had"] = false }; return l } }
func leaf(_ i: Item) -> NSView? { (i as? Leaf)?.v ?? (i as? Around).flatMap { leaf($0.inner) } ?? (i as? Stack)?.kids.lazy.compactMap { leaf($0) }.first }
extension View {
    public func focused<Value>(_ binding: FocusState<Value>.Binding, equals value: Value) -> some View where Value: Hashable { modifier(Focuses(b: binding, v: value)) }
    public func focused(_ condition: FocusState<Bool>.Binding) -> some View { modifier(Focuses(b: condition, v: true)) }
    public func focusable(_ isFocusable: Bool = true) -> some View { self }
}

// MARK: - questions and sheets

enum KDismiss {}
public struct DismissAction { let f: () -> Void; public func callAsFunction() { f() } }
public struct PresentationMode { var on: Bool; let f: () -> Void; public var isPresented: Bool { on }; public mutating func dismiss() { on = false; f() } }
extension EnvironmentValues {
    public var dismiss: DismissAction { get { self[Key<KDismiss, DismissAction?>.self] ?? DismissAction { NSApp.keyWindow?.close() } } }
    var dismiss_: DismissAction? { get { self[Key<KDismiss, DismissAction?>.self] } set { self[Key<KDismiss, DismissAction?>.self] = newValue } }
    public var presentationMode: Binding<PresentationMode> { let d = dismiss_; return .constant(PresentationMode(on: d != nil, f: { d?.f() })) }
}
/// A list of things to press, taken out of views that are never shown.
func presses(_ l: [Item]) -> [(String, ButtonRole?, () -> Void)] { l.flatMap { $0.press == nil ? $0.flat : [$0] }.compactMap { i in i.press.map { (i.title, i.role, $0) } } }
extension Item { var title: String { words?.string ?? deep.compactMap { $0 === self ? nil : $0.words?.string }.joined(separator: " ") } }
struct Asks: ViewModifier, PlainModifier { typealias Body = Never; let on: Binding<Bool>, title: String, acts: (Cx) -> [Item], more: (Cx) -> [Item]
    func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] {
        let l = inner(cx); if !on.wrappedValue { cx.slot.kept["asking"] = nil; return l }; if cx.slot.kept["asking"] != nil { return l }; cx.slot.kept["asking"] = true
        let b = presses(acts(cx.down("acts"))), m = more(cx.down("more")).map { $0.title }.joined(separator: "\n"), on = on, h = cx.host, t = title
        h.after.append { DispatchQueue.main.async { let a = NSAlert(); a.messageText = t; a.informativeText = m; let order = b.filter { $0.1 != .cancel } + b.filter { $0.1 == .cancel }; for x in order { a.addButton(withTitle: x.0) }; if order.isEmpty { a.addButton(withTitle: "OK") }
            let done: (NSApplication.ModalResponse) -> Void = { r in on.wrappedValue = false; let i = r.rawValue - 1000; if order.indices.contains(i) { order[i].2() } }
            if let w = h.view?.window { a.beginSheetModal(for: w, completionHandler: done) } else { done(a.runModal()) } } }
        return l } }
struct Sheets: ViewModifier, PlainModifier { typealias Body = Never; let on: () -> Bool, off: () -> Void, gone: (() -> Void)?, make: () -> AnyView
    func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] {
        let l = inner(cx), h = cx.host, s = cx.slot, w = s.kept["sheet"] as? NSWindow; var e = cx.env; e.dismiss_ = DismissAction(f: off); let m = make
        if on() { let root = AnyView(m().modifier(Within(env: e))); if let w = w { (w.contentViewController as? NSHostingController<AnyView>)?.rootView = root; return l }
            let c = NSHostingController(rootView: root), n = NSWindow(contentViewController: c); s.kept["sheet"] = n; h.after.append { DispatchQueue.main.async { if let p = h.view?.window { p.beginSheet(n) { _ in } } else { n.makeKeyAndOrderFront(nil) } } } }
        else if let w = w { s.kept["sheet"] = nil; let g = gone; h.after.append { DispatchQueue.main.async { if let p = w.sheetParent { p.endSheet(w) }; w.orderOut(nil); g?() } } }
        return l } }
struct Within: ViewModifier, PlainModifier { typealias Body = Never; let env: EnvironmentValues; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { var c = cx; c.env = env; return inner(c) } }
public struct Alert { let t: Text, m: Text?, b: [(Text, ButtonRole?, () -> Void)]
    public struct Button { let t: Text, r: ButtonRole?, f: () -> Void
        public static func `default`(_ label: Text, action: (() -> Void)? = {}) -> Button { .init(t: label, r: nil, f: action ?? {}) }
        public static func cancel(_ label: Text, action: (() -> Void)? = {}) -> Button { .init(t: label, r: .cancel, f: action ?? {}) }
        public static func cancel(_ action: (() -> Void)? = {}) -> Button { .init(t: Text(verbatim: "Cancel"), r: .cancel, f: action ?? {}) }
        public static func destructive(_ label: Text, action: (() -> Void)? = {}) -> Button { .init(t: label, r: .destructive, f: action ?? {}) } }
    public init(title: Text, message: Text? = nil, dismissButton: Button? = nil) { t = title; m = message; b = dismissButton.map { [($0.t, $0.r, $0.f)] } ?? [] }
    public init(title: Text, message: Text? = nil, primaryButton: Button, secondaryButton: Button) { t = title; m = message; b = [primaryButton, secondaryButton].map { ($0.t, $0.r, $0.f) } } }
extension View {
    public func alert<S, A, M>(_ title: S, isPresented: Binding<Bool>, @ViewBuilder actions: () -> A, @ViewBuilder message: () -> M) -> some View where S: StringProtocol, A: View, M: View { let a = actions(), m = message(); return modifier(Asks(on: isPresented, title: String(title), acts: { build(a, $0) }, more: { build(m, $0) })) }
    public func alert<S, A>(_ title: S, isPresented: Binding<Bool>, @ViewBuilder actions: () -> A) -> some View where S: StringProtocol, A: View { let a = actions(); return modifier(Asks(on: isPresented, title: String(title), acts: { build(a, $0) }, more: { _ in [] })) }
    public func alert<A, M>(_ titleKey: LocalizedStringKey, isPresented: Binding<Bool>, @ViewBuilder actions: () -> A, @ViewBuilder message: () -> M) -> some View where A: View, M: View { let a = actions(), m = message(); return modifier(Asks(on: isPresented, title: titleKey.text(nil, nil), acts: { build(a, $0) }, more: { build(m, $0) })) }
    public func alert<A>(_ titleKey: LocalizedStringKey, isPresented: Binding<Bool>, @ViewBuilder actions: () -> A) -> some View where A: View { let a = actions(); return modifier(Asks(on: isPresented, title: titleKey.text(nil, nil), acts: { build(a, $0) }, more: { _ in [] })) }
    public func alert<S, A, M, T>(_ title: S, isPresented: Binding<Bool>, presenting data: T?, @ViewBuilder actions: (T) -> A, @ViewBuilder message: (T) -> M) -> some View where S: StringProtocol, A: View, M: View { let a = data.map(actions), m = data.map(message); return modifier(Asks(on: isPresented, title: String(title), acts: { build(a, $0) }, more: { build(m, $0) })) }
    public func alert(isPresented: Binding<Bool>, content: () -> Alert) -> some View { let c = isPresented.wrappedValue ? content() : nil; return modifier(Asks(on: isPresented, title: c?.t.made(nil).string ?? "", acts: { cx in (c?.b ?? []).enumerated().flatMap { i, b in build(Button(role: b.1, action: b.2) { b.0 }, cx.down(i)) } }, more: { cx in c?.m.map { [one($0, cx)] } ?? [] })) }
    public func confirmationDialog<S, A, M>(_ title: S, isPresented: Binding<Bool>, titleVisibility: Visibility = .automatic, @ViewBuilder actions: () -> A, @ViewBuilder message: () -> M) -> some View where S: StringProtocol, A: View, M: View { alert(title, isPresented: isPresented, actions: actions, message: message) }
    public func confirmationDialog<A, M>(_ titleKey: LocalizedStringKey, isPresented: Binding<Bool>, titleVisibility: Visibility = .automatic, @ViewBuilder actions: () -> A, @ViewBuilder message: () -> M) -> some View where A: View, M: View { alert(titleKey, isPresented: isPresented, actions: actions, message: message) }
    public func sheet<Content>(isPresented: Binding<Bool>, onDismiss: (() -> Void)? = nil, @ViewBuilder content: @escaping () -> Content) -> some View where Content: View { modifier(Sheets(on: { isPresented.wrappedValue }, off: { isPresented.wrappedValue = false }, gone: onDismiss) { AnyView(content()) }) }
    public func sheet<Item, Content>(item: Binding<Item?>, onDismiss: (() -> Void)? = nil, @ViewBuilder content: @escaping (Item) -> Content) -> some View where Item: Identifiable, Content: View { modifier(Sheets(on: { item.wrappedValue != nil }, off: { item.wrappedValue = nil }, gone: onDismiss) { item.wrappedValue.map { AnyView(content($0)) } ?? AnyView(EmptyView()) }) }
}

// MARK: - menus

/// An AppKit menu out of views.
final class MenuMaker: NSObject, NSMenuDelegate { let make: () -> [Item]; var acts: [() -> Void] = []; init(_ m: @escaping () -> [Item]) { make = m }
    func menuNeedsUpdate(_ m: NSMenu) { m.removeAllItems(); acts = []; fill(m, make()) }
    func fill(_ m: NSMenu, _ l: [Item]) { for i in l.flatMap({ $0.press == nil && $0.sub == nil && !$0.isLine ? $0.flat : [$0] }) {
        if i.isLine { m.addItem(.separator()); continue }; let n = NSMenuItem(title: i.title, action: nil, keyEquivalent: i.short?.0 ?? ""); n.keyEquivalentModifierMask = i.short?.1 ?? .command; n.state = i.on ? .on : .off; n.image = i.picture
        if let s = i.sub { let k = NSMenu(title: n.title); fill(k, s); n.submenu = k } else if let p = i.press { n.tag = acts.count; acts.append(p); n.target = self; n.action = #selector(go(_:)) } else { n.isEnabled = false }; m.addItem(n) } }
    @objc func go(_ s: NSMenuItem) { if acts.indices.contains(s.tag) { acts[s.tag]() } } }
public struct Menu<Label, Content>: View where Label: View, Content: View {
    let label: Label, content: Content; var main: (() -> Void)?
    public init(@ViewBuilder content: () -> Content, @ViewBuilder label: () -> Label) { self.content = content(); self.label = label() }
    public init(@ViewBuilder content: () -> Content, @ViewBuilder label: () -> Label, primaryAction: @escaping () -> Void) { self.content = content(); self.label = label(); main = primaryAction }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        if let m = view.value.main { let v = view.value; return _ViewOutputs(items: build(HStack(spacing: 1) { Button(action: m) { v.label }; Menu<Image, Content>(content: { v.content }, label: { Image(systemName: "chevron.down") }) }, inputs.cx.down("two"))) }
        let v = view.value, cx = inputs.cx, l = single(build(v.label, cx.down("label"))), inside = build(v.content, cx.down("menu")), maker = MenuMaker { inside }; cx.slot.kept["maker"] = maker
        let words = l.words?.string ?? { let t = l.deep.compactMap { $0.words?.string }.joined(separator: " "); return t.isEmpty ? l.title : t }(), pic = l.picture ?? l.deep.compactMap({ $0.picture }).first
        // a label of the app's own, or a button without a frame: it is shown as it is, and a press opens the menu
        if cx.env.ownButton != nil || cx.env.buttonLook == .plain || cx.env.buttonLook == .borderless || words.isEmpty && pic == nil {
            let t = cx.slot.keep("tap") { Tap() }; t.on = cx.env.isEnabled; t.hand = { [weak t] in guard let t = t else { return }; let m = NSMenu(); maker.acts = []; maker.fill(m, inside); m.popUp(positioning: nil, at: NSPoint(x: 0, y: t.bounds.height + 4), in: t) }
            var c = cx.down("shown"); c.env.ownButton = nil; let shown = single(build(v.label, c)), i = Inside(shown, t) { _, _ in }; i.sub = inside; i.words = l.words; return _ViewOutputs(items: [i])
        }
        let b = cx.slot.keep("pull") { () -> NSPopUpButton in let b = NSPopUpButton(frame: .zero, pullsDown: true); return b }; let m = NSMenu(); m.delegate = nil; let head = m.addItem(withTitle: words, action: nil, keyEquivalent: ""); head.image = pic; maker.fill(m, inside); b.menu = m; b.isEnabled = cx.env.isEnabled
        let i = Leaf(b, base: { s, _ in s.height * 0.68 }) { _ in let n = b.intrinsicContentSize; return CGSize(width: n.width.rounded(.up), height: 24) }; i.sub = inside; i.words = l.words ?? NSAttributedString(string: words); return _ViewOutputs(items: [i])
    }
}
extension Menu { public init(_ titleKey: LocalizedStringKey, @ViewBuilder content: () -> Content) where Label == Text { self.init(content: content) { Text(titleKey) } }; public init<S>(_ title: S, @ViewBuilder content: () -> Content) where Label == Text, S: StringProtocol { self.init(content: content) { Text(title) } } }
final class Right: Box { override var solid: Bool { true }; var maker: MenuMaker?; override func menu(for e: NSEvent) -> NSMenu? { guard let k = maker else { return super.menu(for: e) }; let m = NSMenu(); k.menuNeedsUpdate(m); return m }
    override func rightMouseDown(with e: NSEvent) { if let m = menu(for: e) { NSMenu.popUpContextMenu(m, with: e, for: self) } } }
struct Choices: ViewModifier, PlainModifier { typealias Body = Never; let make: (Cx) -> [Item]; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let b = cx.slot.keep("right") { Right() }, c = cx.down("menu"), m = make; b.maker = MenuMaker { m(c) }; return [Inside(single(inner(cx)), b) { _, _ in }] } }
extension View {
    public func contextMenu<MenuItems>(@ViewBuilder menuItems: () -> MenuItems) -> some View where MenuItems: View { let m = menuItems(); return modifier(Choices { build(m, $0) }) }
    public func contextMenu<I, M>(forSelectionType itemType: I.Type = I.self, @ViewBuilder menu: @escaping (Set<I>) -> M, primaryAction: ((Set<I>) -> Void)? = nil) -> some View where I: Hashable, M: View { modifier(EnvChange { e in e.rowMenu = { k, cx in build(menu(Set(k.compactMap { $0.base as? I })), cx) }; e.rowPress = { k in primaryAction?(Set(k.compactMap { $0.base as? I })) } }) }
}
enum KRow {}
enum KRowPress {}
extension EnvironmentValues { var rowMenu: (([AnyHashable], Cx) -> [Item])? { get { self[Key<KRow, (([AnyHashable], Cx) -> [Item])?>.self] } set { self[Key<KRow, (([AnyHashable], Cx) -> [Item])?>.self] = newValue } }
    var rowPress: (([AnyHashable]) -> Void)? { get { self[Key<KRowPress, (([AnyHashable]) -> Void)?>.self] } set { self[Key<KRowPress, (([AnyHashable]) -> Void)?>.self] = newValue } } }

// MARK: - things that open

public struct DisclosureGroup<Label, Content>: View where Label: View, Content: View {
    let on: Binding<Bool>?, label: Label, content: () -> Content
    @State var open = false
    public init(@ViewBuilder content: @escaping () -> Content, @ViewBuilder label: () -> Label) { on = nil; self.content = content; self.label = label() }
    public init(isExpanded: Binding<Bool>, @ViewBuilder content: @escaping () -> Content, @ViewBuilder label: () -> Label) { on = isExpanded; self.content = content; self.label = label() }
    @Environment(\.foldLook) var look
    public var body: some View { if let l = look { l.make(.init(label: .init(v: AnyView(label)), content: .init(v: AnyView(content())), isExpanded: on ?? $open)) } else { plain } }
    var plain: some View { let b = on ?? $open; return VStack(alignment: .leading, spacing: 4) { HStack(spacing: 4) { Triangle(down: b.wrappedValue).frame(width: 9, height: 9).onTapGesture { b.wrappedValue.toggle() }; label.onTapGesture { b.wrappedValue.toggle() } }; if b.wrappedValue { VStack(alignment: .leading, spacing: 4) { content() }.padding(.leading, 13) } } }
}
struct Triangle: View { let down: Bool; var body: some View { Arrow(down: down).stroke(Color.secondary, lineWidth: 1.5) } }
struct Arrow: Shape { let down: Bool; func path(in r: CGRect) -> Path { var p = Path(); let a = r.insetBy(dx: 1, dy: 1); if down { p.move(to: CGPoint(x: a.minX, y: a.minY + 2)); p.addLine(to: CGPoint(x: a.midX, y: a.maxY - 1)); p.addLine(to: CGPoint(x: a.maxX, y: a.minY + 2)) } else { p.move(to: CGPoint(x: a.minX + 2, y: a.minY)); p.addLine(to: CGPoint(x: a.maxX - 1, y: a.midY)); p.addLine(to: CGPoint(x: a.minX + 2, y: a.maxY)) }; return p }; typealias AnimatableData = EmptyAnimatableData }
extension DisclosureGroup where Label == Text { public init(_ titleKey: LocalizedStringKey, @ViewBuilder content: @escaping () -> Content) { self.init(content: content) { Text(titleKey) } }; public init<S>(_ label: S, @ViewBuilder content: @escaping () -> Content) where S: StringProtocol { self.init(content: content) { Text(label) } }; public init(_ titleKey: LocalizedStringKey, isExpanded: Binding<Bool>, @ViewBuilder content: @escaping () -> Content) { self.init(isExpanded: isExpanded, content: content) { Text(titleKey) } } }
public struct OutlineSubgroupChildren: View { let make: () -> AnyView; public var body: some View { make() } }
public struct OutlineGroup<Data, ID, Parent, Leaf, Subgroup> where Data: RandomAccessCollection, ID: Hashable { let make: () -> AnyView }
extension OutlineGroup: View where Parent: View, Leaf: View, Subgroup: View { public var body: some View { make() } }
private func outline<D: RandomAccessCollection, I: Hashable, V: View>(_ d: D, _ id: KeyPath<D.Element, I>, _ kids: KeyPath<D.Element, D?>, _ c: @escaping (D.Element) -> V) -> AnyView { AnyView(ForEach(d, id: id) { e in if let k = e[keyPath: kids] { DisclosureGroup(content: { outline(k, id, kids, c) }, label: { c(e) }) } else { c(e) } }) }
extension OutlineGroup where ID == Data.Element.ID, Parent: View, Parent == Leaf, Subgroup == DisclosureGroup<Parent, OutlineSubgroupChildren>, Data.Element: Identifiable {
    public init<DataElement>(_ data: Data, children: KeyPath<DataElement, Data?>, @ViewBuilder content: @escaping (DataElement) -> Leaf) where ID == DataElement.ID, DataElement: Identifiable, DataElement == Data.Element { make = { outline(data, \.id, children, content) } }
    public init<DataElement>(_ root: DataElement, children: KeyPath<DataElement, Data?>, @ViewBuilder content: @escaping (DataElement) -> Leaf) where ID == DataElement.ID, DataElement: Identifiable, DataElement == Data.Element { make = { root[keyPath: children].map { k in AnyView(DisclosureGroup(content: { outline(k, \.id, children, content) }, label: { content(root) })) } ?? AnyView(content(root)) } }
}

// MARK: - scrolling to a place

public struct ScrollViewProxy { let f: (AnyHashable, UnitPoint?) -> Void; public func scrollTo<ID>(_ id: ID, anchor: UnitPoint? = nil) where ID: Hashable { f(AnyHashable(id), anchor) } }
@frozen public struct ScrollViewReader<Content>: View where Content: View { public var content: (ScrollViewProxy) -> Content; @inlinable public init(@ViewBuilder content: @escaping (ScrollViewProxy) -> Content) { self.content = content }; public typealias Body = Never; public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let h = inputs.cx.host; return _ViewOutputs(items: build(view.value.content(ScrollViewProxy { [weak h] k, a in h?.scroll(k, a) }), inputs.cx.down("reader"))) } }

// MARK: - tables

public protocol TableRowContent { associatedtype TableRowValue: Identifiable = TableRowBody.TableRowValue; associatedtype TableRowBody: TableRowContent; @TableRowBuilder<Self.TableRowValue> var tableRowBody: Self.TableRowBody { get }; static func _makeRows(content: _GraphValue<Self>, inputs: _TableRowInputs) -> _TableRowOutputs; static func _tableRowCount(inputs: _TableRowInputs) -> Int?; static func _containsOutlineSymbol(inputs: _TableRowInputs) -> Bool }
public struct _TableRowInputs { var cx: Cx }
public struct _TableRowOutputs { var rows: [(AnyHashable, Any)] }
extension TableRowContent { public static func _makeRows(content: _GraphValue<Self>, inputs: _TableRowInputs) -> _TableRowOutputs { TableRowBody._makeRows(content: _GraphValue(content.value.tableRowBody), inputs: inputs) }; public static func _tableRowCount(inputs: _TableRowInputs) -> Int? { nil }; public static func _containsOutlineSymbol(inputs: _TableRowInputs) -> Bool { false } }
@resultBuilder public struct TableRowBuilder<Value> where Value: Identifiable { public static func buildExpression<Content>(_ content: Content) -> Content where Value == Content.TableRowValue, Content: TableRowContent { content }; public static func buildBlock<C>(_ content: C) -> C where Value == C.TableRowValue, C: TableRowContent { content } }
extension Never: TableRowContent { public typealias TableRowValue = Never; public typealias TableRowBody = Never; public var tableRowBody: Never { return fatalError() } }
extension Never: Identifiable { public var id: Never { fatalError() } }
public struct TableRow<Value>: TableRowContent where Value: Identifiable { let v: Value; public init(_ value: Value) { v = value }; public typealias TableRowValue = Value; public typealias TableRowBody = Never; public var tableRowBody: Never { return fatalError() }; public static func _makeRows(content: _GraphValue<Self>, inputs: _TableRowInputs) -> _TableRowOutputs { .init(rows: [(AnyHashable(content.value.v.id), content.value.v)]) } }
public struct TableForEachContent<Data>: TableRowContent where Data: RandomAccessCollection, Data.Element: Identifiable { let d: Data; public typealias TableRowValue = Data.Element; public typealias TableRowBody = Never; public var tableRowBody: Never { return fatalError() }; public static func _makeRows(content: _GraphValue<Self>, inputs: _TableRowInputs) -> _TableRowOutputs { .init(rows: content.value.d.map { (AnyHashable($0.id), $0) }) } }
public struct _TableColumnInputs { var cx: Cx }
@available(macOS 12, *) struct OneColumn { let head: (Cx) -> [Item], cell: (Any, Cx) -> [Item]; var lo: CGFloat = 40, best: CGFloat?, hi: CGFloat = .infinity; var sort: ((SortOrder) -> Any)? }
@available(macOS 12, *) public struct _TableColumnOutputs { var l: [OneColumn] }
@available(macOS 12, *) public protocol TableColumnContent { associatedtype TableRowValue: Identifiable = TableColumnBody.TableRowValue; associatedtype TableColumnSortComparator: SortComparator = TableColumnBody.TableColumnSortComparator; associatedtype TableColumnBody: TableColumnContent; @TableColumnBuilder<Self.TableRowValue, Self.TableColumnSortComparator> var tableColumnBody: Self.TableColumnBody { get }; static func _makeContent(content: _GraphValue<Self>, inputs: _TableColumnInputs) -> _TableColumnOutputs; static func _tableColumnCount(inputs: _TableColumnInputs) -> Int? }
@available(macOS 12, *) extension TableColumnContent { public static func _makeContent(content: _GraphValue<Self>, inputs: _TableColumnInputs) -> _TableColumnOutputs { TableColumnBody._makeContent(content: _GraphValue(content.value.tableColumnBody), inputs: inputs) }; public static func _tableColumnCount(inputs: _TableColumnInputs) -> Int? { nil } }
@available(macOS 12, *) extension Never: TableColumnContent { public typealias TableColumnSortComparator = Never; public typealias TableColumnBody = Never; public var tableColumnBody: Never { return fatalError() } }
@available(macOS 12, *) extension Never: SortComparator { public typealias Compared = Never; public var order: SortOrder { get { fatalError() } set {} }; public func compare(_ lhs: Never, _ rhs: Never) -> ComparisonResult {} }
@available(macOS 12, *) @resultBuilder public struct TableColumnBuilder<RowValue, Sort> where RowValue: Identifiable, Sort: SortComparator {
    public static func buildExpression<Content>(_ column: Content) -> Content where RowValue == Content.TableRowValue, Content: TableColumnContent { column }
    public static func buildBlock<Column>(_ column: Column) -> Column where RowValue == Column.TableRowValue, Column: TableColumnContent { column }
    public static func buildBlock<C0, C1>(_ c0: C0, _ c1: C1) -> TupleTableColumnContent<RowValue, Sort, (C0, C1)> where C0: TableColumnContent, C1: TableColumnContent { .init((c0, c1)) }
    public static func buildBlock<C0, C1, C2>(_ c0: C0, _ c1: C1, _ c2: C2) -> TupleTableColumnContent<RowValue, Sort, (C0, C1, C2)> where C0: TableColumnContent, C1: TableColumnContent, C2: TableColumnContent { .init((c0, c1, c2)) }
    public static func buildBlock<C0, C1, C2, C3>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3) -> TupleTableColumnContent<RowValue, Sort, (C0, C1, C2, C3)> where C0: TableColumnContent, C1: TableColumnContent, C2: TableColumnContent, C3: TableColumnContent { .init((c0, c1, c2, c3)) }
    public static func buildBlock<C0, C1, C2, C3, C4>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4) -> TupleTableColumnContent<RowValue, Sort, (C0, C1, C2, C3, C4)> where C0: TableColumnContent, C1: TableColumnContent, C2: TableColumnContent, C3: TableColumnContent, C4: TableColumnContent { .init((c0, c1, c2, c3, c4)) }
    public static func buildBlock<C0, C1, C2, C3, C4, C5>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4, _ c5: C5) -> TupleTableColumnContent<RowValue, Sort, (C0, C1, C2, C3, C4, C5)> where C0: TableColumnContent, C1: TableColumnContent, C2: TableColumnContent, C3: TableColumnContent, C4: TableColumnContent, C5: TableColumnContent { .init((c0, c1, c2, c3, c4, c5)) }
    public static func buildBlock<C0, C1, C2, C3, C4, C5, C6>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4, _ c5: C5, _ c6: C6) -> TupleTableColumnContent<RowValue, Sort, (C0, C1, C2, C3, C4, C5, C6)> where C0: TableColumnContent, C1: TableColumnContent, C2: TableColumnContent, C3: TableColumnContent, C4: TableColumnContent, C5: TableColumnContent, C6: TableColumnContent { .init((c0, c1, c2, c3, c4, c5, c6)) }
    public static func buildBlock<C0, C1, C2, C3, C4, C5, C6, C7>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4, _ c5: C5, _ c6: C6, _ c7: C7) -> TupleTableColumnContent<RowValue, Sort, (C0, C1, C2, C3, C4, C5, C6, C7)> where C0: TableColumnContent, C1: TableColumnContent, C2: TableColumnContent, C3: TableColumnContent, C4: TableColumnContent, C5: TableColumnContent, C6: TableColumnContent, C7: TableColumnContent { .init((c0, c1, c2, c3, c4, c5, c6, c7)) }
    public static func buildBlock<C0, C1, C2, C3, C4, C5, C6, C7, C8>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4, _ c5: C5, _ c6: C6, _ c7: C7, _ c8: C8) -> TupleTableColumnContent<RowValue, Sort, (C0, C1, C2, C3, C4, C5, C6, C7, C8)> where C0: TableColumnContent, C1: TableColumnContent, C2: TableColumnContent, C3: TableColumnContent, C4: TableColumnContent, C5: TableColumnContent, C6: TableColumnContent, C7: TableColumnContent, C8: TableColumnContent { .init((c0, c1, c2, c3, c4, c5, c6, c7, c8)) }
    public static func buildBlock<C0, C1, C2, C3, C4, C5, C6, C7, C8, C9>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4, _ c5: C5, _ c6: C6, _ c7: C7, _ c8: C8, _ c9: C9) -> TupleTableColumnContent<RowValue, Sort, (C0, C1, C2, C3, C4, C5, C6, C7, C8, C9)> where C0: TableColumnContent, C1: TableColumnContent, C2: TableColumnContent, C3: TableColumnContent, C4: TableColumnContent, C5: TableColumnContent, C6: TableColumnContent, C7: TableColumnContent, C8: TableColumnContent, C9: TableColumnContent { .init((c0, c1, c2, c3, c4, c5, c6, c7, c8, c9)) }
}
@available(macOS 12, *) @frozen public struct TupleTableColumnContent<RowValue, Sort, T>: TableColumnContent where RowValue: Identifiable, Sort: SortComparator { public var value: T; @inlinable init(_ value: T) { self.value = value }; public init(_ value: T, valueType: RowValue.Type, sortType: Sort.Type) { self.value = value }; public typealias TableRowValue = RowValue; public typealias TableColumnSortComparator = Sort; public typealias TableColumnBody = Never; public var tableColumnBody: Never { return fatalError() }
    public static func _makeContent(content: _GraphValue<Self>, inputs: _TableColumnInputs) -> _TableColumnOutputs { .init(l: Mirror(reflecting: content.value.value).children.enumerated().flatMap { i, c -> [OneColumn] in guard let x = c.value as? any TableColumnContent else { return [] }; return columns(x, inputs.cx.down(i)) }) } }
@available(macOS 12, *) func columns<C: TableColumnContent>(_ c: C, _ cx: Cx) -> [OneColumn] { C._makeContent(content: _GraphValue(c), inputs: .init(cx: cx)).l }
@available(macOS 12, *) public struct TableColumn<RowValue, Sort, Content, Label>: TableColumnContent where RowValue: Identifiable, Sort: SortComparator, Content: View, Label: View { var c: OneColumn; public typealias TableRowValue = RowValue; public typealias TableColumnSortComparator = Sort; public typealias TableColumnBody = Never; public var tableColumnBody: Never { return fatalError() }
    public static func _makeContent(content: _GraphValue<Self>, inputs: _TableColumnInputs) -> _TableColumnOutputs { .init(l: [content.value.c]) }
    public func width(_ width: CGFloat? = nil) -> TableColumn<RowValue, Sort, Content, Label> { var x = self; if let w = width { x.c.lo = w; x.c.hi = w; x.c.best = w }; return x }
    public func width(min: CGFloat? = nil, ideal: CGFloat? = nil, max: CGFloat? = nil) -> TableColumn<RowValue, Sort, Content, Label> { var x = self; x.c.lo = min ?? x.c.lo; x.c.best = ideal ?? x.c.best; x.c.hi = max ?? x.c.hi; return x } }
@available(macOS 12, *) private func column<R, V: View, L: View>(_ l: L, _ f: @escaping (R) -> V) -> OneColumn { OneColumn(head: { build(l, $0) }, cell: { r, cx in (r as? R).map { build(f($0), cx) } ?? [] }) }
@available(macOS 12, *) extension TableColumn where Sort == Never, Label == Text {
    public init(_ titleKey: LocalizedStringKey, @ViewBuilder content: @escaping (RowValue) -> Content) { c = column(Text(titleKey), content) }
    public init<S>(_ title: S, @ViewBuilder content: @escaping (RowValue) -> Content) where S: StringProtocol { c = column(Text(title), content) } }
@available(macOS 12, *) extension TableColumn where Sort == Never, Label == Text {
    public init(_ titleKey: LocalizedStringKey, value: KeyPath<RowValue, String>) where Content == Text { c = column(Text(titleKey)) { (r: RowValue) in Text(r[keyPath: value]) } }
    public init<S>(_ title: S, value: KeyPath<RowValue, String>) where S: StringProtocol, Content == Text { c = column(Text(title)) { (r: RowValue) in Text(r[keyPath: value]) } } }
@available(macOS 12, *) extension TableColumn where Sort == KeyPathComparator<RowValue>, Label == Text {
    public init<V>(_ titleKey: LocalizedStringKey, value: KeyPath<RowValue, V>, @ViewBuilder content: @escaping (RowValue) -> Content) where V: Comparable { c = column(Text(titleKey), content); c.sort = { KeyPathComparator(value, order: $0) } }
    public init<S, V>(_ title: S, value: KeyPath<RowValue, V>, @ViewBuilder content: @escaping (RowValue) -> Content) where S: StringProtocol, V: Comparable { c = column(Text(title), content); c.sort = { KeyPathComparator(value, order: $0) } }
    public init(_ titleKey: LocalizedStringKey, value: KeyPath<RowValue, String>, comparator: String.StandardComparator = .localizedStandard, @ViewBuilder content: @escaping (RowValue) -> Content) { c = column(Text(titleKey), content); c.sort = { KeyPathComparator(value, comparator: comparator, order: $0) } }
    public init<S>(_ title: S, value: KeyPath<RowValue, String>, comparator: String.StandardComparator = .localizedStandard, @ViewBuilder content: @escaping (RowValue) -> Content) where S: StringProtocol { c = column(Text(title), content); c.sort = { KeyPathComparator(value, comparator: comparator, order: $0) } }
    public init(_ titleKey: LocalizedStringKey, value: KeyPath<RowValue, String>, comparator: String.StandardComparator = .localizedStandard) where Content == Text { c = column(Text(titleKey)) { (r: RowValue) in Text(r[keyPath: value]) }; c.sort = { KeyPathComparator(value, comparator: comparator, order: $0) } }
    public init<S>(_ title: S, value: KeyPath<RowValue, String>, comparator: String.StandardComparator = .localizedStandard) where S: StringProtocol, Content == Text { c = column(Text(title)) { (r: RowValue) in Text(r[keyPath: value]) }; c.sort = { KeyPathComparator(value, comparator: comparator, order: $0) } } }
@available(macOS 12, *) public struct Table<Value, Rows, Columns>: View where Value == Rows.TableRowValue, Rows: TableRowContent, Columns: TableColumnContent, Rows.TableRowValue == Columns.TableRowValue {
    let rows: Rows, cols: Columns, isOn: (AnyHashable) -> Bool, pick: (AnyHashable) -> Void; var sorted: ((((SortOrder) -> Any)) -> Void)?
    public init<Data, Sort>(_ data: Data, selection: Binding<Value.ID?>, sortOrder: Binding<[Sort]>, @TableColumnBuilder<Value, Sort> columns: () -> Columns) where Rows == TableForEachContent<Data>, Data: RandomAccessCollection, Sort: SortComparator, Columns.TableRowValue == Data.Element, Data.Element == Sort.Compared { rows = .init(d: data); cols = columns(); isOn = { selection.wrappedValue.map { AnyHashable($0) } == $0 }; pick = { selection.wrappedValue = $0.base as? Value.ID }; sorted = { turned(sortOrder, $0) } }
    public init<Data, Sort>(_ data: Data, selection: Binding<Set<Value.ID>>, sortOrder: Binding<[Sort]>, @TableColumnBuilder<Value, Sort> columns: () -> Columns) where Rows == TableForEachContent<Data>, Data: RandomAccessCollection, Sort: SortComparator, Columns.TableRowValue == Data.Element, Data.Element == Sort.Compared { rows = .init(d: data); cols = columns(); isOn = { k in (k.base as? Value.ID).map { selection.wrappedValue.contains($0) } ?? false }; pick = { if let v = $0.base as? Value.ID { selection.wrappedValue = [v] } }; sorted = { turned(sortOrder, $0) } }
    public init<Data, Sort>(_ data: Data, sortOrder: Binding<[Sort]>, @TableColumnBuilder<Value, Sort> columns: () -> Columns) where Rows == TableForEachContent<Data>, Data: RandomAccessCollection, Sort: SortComparator, Columns.TableRowValue == Data.Element, Data.Element == Sort.Compared { rows = .init(d: data); cols = columns(); isOn = { _ in false }; pick = { _ in }; sorted = { turned(sortOrder, $0) } }
    public init<Data>(_ data: Data, @TableColumnBuilder<Value, Never> columns: () -> Columns) where Rows == TableForEachContent<Data>, Data: RandomAccessCollection, Columns.TableRowValue == Data.Element { rows = .init(d: data); cols = columns(); isOn = { _ in false }; pick = { _ in } }
    public init<Data>(_ data: Data, selection: Binding<Value.ID?>, @TableColumnBuilder<Value, Never> columns: () -> Columns) where Rows == TableForEachContent<Data>, Data: RandomAccessCollection, Columns.TableRowValue == Data.Element { rows = .init(d: data); cols = columns(); isOn = { selection.wrappedValue.map { AnyHashable($0) } == $0 }; pick = { selection.wrappedValue = $0.base as? Value.ID } }
    public init<Data>(_ data: Data, selection: Binding<Set<Value.ID>>, @TableColumnBuilder<Value, Never> columns: () -> Columns) where Rows == TableForEachContent<Data>, Data: RandomAccessCollection, Columns.TableRowValue == Data.Element { rows = .init(d: data); cols = columns(); isOn = { k in (k.base as? Value.ID).map { selection.wrappedValue.contains($0) } ?? false }; pick = { if let v = $0.base as? Value.ID { selection.wrappedValue = [v] } } }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        let t = view.value, cx = inputs.cx, r = Rows._makeRows(content: _GraphValue(t.rows), inputs: .init(cx: cx)).rows, c = columns(t.cols, cx.down("columns")); var h = cx.down("heads"); h.env.font = .system(size: 11, weight: .medium)
        let heads: [Item] = c.enumerated().map { i, k in let m = single(k.head(h.down(i))); guard let f = t.sorted, let o = k.sort else { return m }; let p = cx.down("sort\(i)").slot.keep("tap") { Tap() }; p.hand = { f(o) }; return Inside(Boxed(m, .leading) { a, x in let z = x.size(a); return (CGSize(width: a.w ?? z.width, height: max(z.height, 20)), a) }, p) { _, _ in } }, lines: [[Item]] = r.map { k, v in let y = cx.down(k); return c.enumerated().map { i, k in single(k.cell(v, y.down(i))) } }
        let grid: (CGFloat) -> [CGFloat] = { w in let g = CGFloat(c.count); var left = w - g * 8, open = Array(c.indices), o = [CGFloat](repeating: 0, count: c.count); while !open.isEmpty { let e = left / CGFloat(open.count); if let i = open.first(where: { c[$0].hi < e || c[$0].lo > e }) { o[i] = min(max(e, c[i].lo), c[i].hi); left -= o[i]; open.removeAll { $0 == i } } else { for i in open { o[i] = e }; break } }; return o }
        func line(_ l: [Item], _ tall: CGFloat) -> Item { Row_(l, grid, tall) }
        let body: [Item] = lines.enumerated().map { n, l in let k = r[n].0, s = cx.down("line\(n)").slot, p = s.keep("tap") { Tap() }, on = t.isOn(k); p.wantsLayer = true; p.hand = { t.pick(k) }
            return Inside(line(l, 24), p) { b, _ in b.layer?.backgroundColor = on ? NSColor.selectedContentBackgroundColor.cgColor : n % 2 == 1 ? NSColor.labelColor.withAlphaComponent(0.04).cgColor : nil; whiten(b, on) } }
        let s = scrolling(cx, .vertical, true, Stack(true, .leading, 0, body), back: true)
        return _ViewOutputs(items: [Boxed(Stack(true, .leading, 0, [line(heads, 26), s]), .topLeading) { a, _ in let z = CGSize(width: all(a.w ?? 300), height: all(a.h ?? 200)); return (z, Ask(z)) }])
    }
}
/// The same column again turns the order round; another one comes first.
@available(macOS 12, *) func turned<S: SortComparator>(_ b: Binding<[S]>, _ f: (SortOrder) -> Any) { guard let up = f(.forward) as? S, let down = f(.reverse) as? S else { return }; var l = b.wrappedValue; let first = l.first; l.removeAll { $0 == up || $0 == down }; l.insert(first == up ? down : up, at: 0); b.wrappedValue = l }
final class Cell_: Around { init(_ i: Item, _ n: Int) { super.init(i) } }
final class Row_: Item { let l: [Item], g: (CGFloat) -> [CGFloat], tall: CGFloat; init(_ l: [Item], _ g: @escaping (CGFloat) -> [CGFloat], _ t: CGFloat) { self.l = l; self.g = g; tall = t }
    override func measure(_ a: Ask) -> CGSize { let w = all(a.w ?? 300), c = g(w); return CGSize(width: w, height: max(tall, zip(l, c).map { $0.size(Ask($1, nil)).height + 6 }.max() ?? 0)) }
    override func put(_ r: CGRect, _ c: Sheaf) { var x = r.minX + 4; for (i, w) in zip(l, g(r.width)) { let s = i.size(Ask(w, r.height)); i.put(CGRect(x: x, y: r.minY + (r.height - s.height) / 2, width: min(s.width, w), height: s.height), c); x += w + 8 } } }

// MARK: - older ways to make the same things

extension ForEach {
    public static func create(_ data: Data, id: KeyPath<Data.Element, ID>, content: @escaping (Data.Element) -> Content) -> ForEach<Data, ID, Content> { ForEach(data: data, content: content, id: { $0[keyPath: id] }) }
    @_silgen_name("$s7SwiftUJ7ForEachVAAE6create_2id7contentACyxq_q0_Gx_s7KeyPathCy7ElementQzq_Gq0_AKctFZ") public static func _create(_ data: Data, id: KeyPath<Data.Element, ID>, content: @escaping (Data.Element) -> Content) -> ForEach<Data, ID, Content> { ForEach(data: data, content: content, id: { $0[keyPath: id] }) }
    /// For the other libraries of ours: each element's name and what it became.
    public func _all() -> [(AnyHashable, Content)] { data.map { (AnyHashable(id($0)), content($0)) } }
}
extension ForEach where ID == Data.Element.ID, Data.Element: Identifiable { public static func create(_ data: Data, content: @escaping (Data.Element) -> Content) -> ForEach<Data, ID, Content> { ForEach(data: data, content: content, id: { $0.id }) } }
extension Section { public static func create(isExpanded: Binding<Bool>?, content: Content, header: Parent, footer: Footer) -> Section<Parent, Content, Footer> { Section(header: header, content: content, footer: footer) } }
extension FormStyle where Self == GroupedFormStyle { public static var grouped: GroupedFormStyle { .init() } }
extension FormStyle where Self == ColumnsFormStyle { public static var columns: ColumnsFormStyle { .init() } }
extension PickerStyle where Self == SegmentedPickerStyle { public static var segmented: SegmentedPickerStyle { .init() } }
extension PickerStyle where Self == MenuPickerStyle { public static var menu: MenuPickerStyle { .init() } }
extension PickerStyle where Self == RadioGroupPickerStyle { public static var radioGroup: RadioGroupPickerStyle { .init() } }
extension PrimitiveButtonStyle where Self == PlainButtonStyle { public static var plain: PlainButtonStyle { .init() } }
extension PrimitiveButtonStyle where Self == BorderedButtonStyle { public static var bordered: BorderedButtonStyle { .init() } }
extension PrimitiveButtonStyle where Self == BorderedProminentButtonStyle { public static var borderedProminent: BorderedProminentButtonStyle { .init() } }
extension PrimitiveButtonStyle where Self == BorderlessButtonStyle { public static var borderless: BorderlessButtonStyle { .init() } }
extension PrimitiveButtonStyle where Self == LinkButtonStyle { public static var link: LinkButtonStyle { .init() } }
@available(macOS 12, *) extension Text { public init(_ attributedContent: AttributedString) { self.init(Ready(NSAttributedString(attributedContent))) } }

// MARK: - a few more controls

final class StepHand: NSObject { var f: (Int) -> Void = { _ in }; @objc func go(_ s: NSStepper) { let d = s.doubleValue; s.doubleValue = 0; f(d > 0 ? 1 : -1) } }
public struct Stepper<Label>: View where Label: View {
    let label: Label, up: (() -> Void)?, down: (() -> Void)?
    public init(onIncrement: (() -> Void)?, onDecrement: (() -> Void)?, onEditingChanged: @escaping (Bool) -> Void = { _ in }, @ViewBuilder label: () -> Label) { self.label = label(); up = onIncrement; down = onDecrement }
    public init<V>(value: Binding<V>, step: V.Stride = 1, onEditingChanged: @escaping (Bool) -> Void = { _ in }, @ViewBuilder label: () -> Label) where V: Strideable { self.label = label(); up = { value.wrappedValue = value.wrappedValue.advanced(by: step) }; down = { value.wrappedValue = value.wrappedValue.advanced(by: 0 - step) } }
    public init<V>(value: Binding<V>, in bounds: ClosedRange<V>, step: V.Stride = 1, onEditingChanged: @escaping (Bool) -> Void = { _ in }, @ViewBuilder label: () -> Label) where V: Strideable { self.label = label(); let v = value.wrappedValue; up = v < bounds.upperBound ? { value.wrappedValue = min(bounds.upperBound, value.wrappedValue.advanced(by: step)) } : nil; down = v > bounds.lowerBound ? { value.wrappedValue = max(bounds.lowerBound, value.wrappedValue.advanced(by: 0 - step)) } : nil }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        let v = view.value, cx = inputs.cx, h = cx.slot.keep("hand") { StepHand() }, b = cx.slot.keep("stepper") { () -> NSStepper in let b = NSStepper(); b.minValue = -1; b.maxValue = 1; b.valueWraps = false; b.target = h; b.action = #selector(StepHand.go(_:)); return b }
        h.f = { $0 > 0 ? v.up?() : v.down?() }; b.isEnabled = cx.env.isEnabled; let i = Leaf(b) { _ in b.intrinsicContentSize }
        return _ViewOutputs(items: [named(v.label, i, cx, after: true)]) }
}
extension Stepper where Label == Text {
    public init<V>(_ titleKey: LocalizedStringKey, value: Binding<V>, in bounds: ClosedRange<V>, step: V.Stride = 1, onEditingChanged: @escaping (Bool) -> Void = { _ in }) where V: Strideable { self.init(value: value, in: bounds, step: step, onEditingChanged: onEditingChanged) { Text(titleKey) } }
    public init<S, V>(_ title: S, value: Binding<V>, in bounds: ClosedRange<V>, step: V.Stride = 1, onEditingChanged: @escaping (Bool) -> Void = { _ in }) where S: StringProtocol, V: Strideable { self.init(value: value, in: bounds, step: step, onEditingChanged: onEditingChanged) { Text(title) } }
    public init<V>(_ titleKey: LocalizedStringKey, value: Binding<V>, step: V.Stride = 1, onEditingChanged: @escaping (Bool) -> Void = { _ in }) where V: Strideable { self.init(value: value, step: step, onEditingChanged: onEditingChanged) { Text(titleKey) } }
}
final class Ears: NSObject, NSTextViewDelegate { var f: (String) -> Void = { _ in }; func textDidChange(_ n: Notification) { if let t = n.object as? NSTextView { f(t.string) } } }
public struct TextEditor: View { let text: Binding<String>; public init(text: Binding<String>) { self.text = text }; public typealias Body = Never; public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        let v = view.value, cx = inputs.cx, e = cx.slot.keep("ears") { Ears() }, s = cx.slot.keep("scroll") { () -> NSScrollView in let s = NSTextView.scrollableTextView(); s.drawsBackground = true; return s }; e.f = { if v.text.wrappedValue != $0 { v.text.wrappedValue = $0 } }
        if let t = s.documentView as? NSTextView { t.delegate = e; t.isRichText = false; t.font = (cx.env.font ?? .body).ns; t.isEditable = cx.env.isEnabled; if t.string != v.text.wrappedValue { t.string = v.text.wrappedValue } }
        return _ViewOutputs(items: [Leaf(s) { CGSize(width: all($0.w), height: all($0.h)) }]) } }
final class DayHand: NSObject { var f: (Date) -> Void = { _ in }; @objc func go(_ s: NSDatePicker) { f(s.dateValue) } }
public struct DatePickerComponents: OptionSet { public let rawValue: UInt; public init(rawValue: UInt) { self.rawValue = rawValue }; public static let hourAndMinute = DatePickerComponents(rawValue: 1), date = DatePickerComponents(rawValue: 2) }
public struct DatePicker<Label>: View where Label: View { let on: Binding<Date>, parts: DatePickerComponents, label: Label
    public typealias Components = DatePickerComponents
    public init(selection: Binding<Date>, displayedComponents: DatePicker<Label>.Components = [.hourAndMinute, .date], @ViewBuilder label: () -> Label) { on = selection; parts = displayedComponents; self.label = label() }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let v = view.value, cx = inputs.cx, h = cx.slot.keep("hand") { DayHand() }, b = cx.slot.keep("date") { () -> NSDatePicker in let b = NSDatePicker(); b.target = h; b.action = #selector(DayHand.go(_:)); return b }; b.datePickerStyle = [.textFieldAndStepper, .textField, .clockAndCalendar][cx.env.dateLook]; var e: NSDatePicker.ElementFlags = []; if v.parts.contains(.date) { e.insert(.yearMonthDay) }; if v.parts.contains(.hourAndMinute) { e.insert(.hourMinute) }; b.datePickerElements = e; h.f = { v.on.wrappedValue = $0 }; if b.dateValue != v.on.wrappedValue { b.dateValue = v.on.wrappedValue }; return _ViewOutputs(items: [named(v.label, Leaf(b) { _ in b.intrinsicContentSize }, cx)]) } }
extension DatePicker where Label == Text { public init(_ titleKey: LocalizedStringKey, selection: Binding<Date>, displayedComponents: DatePicker<Label>.Components = [.hourAndMinute, .date]) { self.init(selection: selection, displayedComponents: displayedComponents) { Text(titleKey) } } }
final class InkHand: NSObject { var f: (NSColor) -> Void = { _ in }; @objc func go(_ s: NSColorWell) { f(s.color) } }
public struct ColorPicker<Label>: View where Label: View { let on: Binding<Color>, label: Label
    public init(selection: Binding<Color>, supportsOpacity: Bool = true, @ViewBuilder label: () -> Label) { on = selection; self.label = label() }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let v = view.value, cx = inputs.cx, h = cx.slot.keep("hand") { InkHand() }, b = cx.slot.keep("well") { () -> NSColorWell in let b = NSColorWell(); b.target = h; b.action = #selector(InkHand.go(_:)); return b }; h.f = { v.on.wrappedValue = Color($0) }; let c = v.on.wrappedValue.ns; if b.color != c { b.color = c }; return _ViewOutputs(items: [named(v.label, Leaf(b) { _ in CGSize(width: 44, height: 23) }, cx)]) } }
extension ColorPicker where Label == Text { public init(_ titleKey: LocalizedStringKey, selection: Binding<Color>, supportsOpacity: Bool = true) { self.init(selection: selection, supportsOpacity: supportsOpacity) { Text(titleKey) } } }
extension Gauge { public init<V>(value: V, in bounds: ClosedRange<V> = 0...1, @ViewBuilder label: () -> Label) where CurrentValueLabel == EmptyView, BoundsLabel == EmptyView, MarkedValueLabels == EmptyView, V: BinaryFloatingPoint { self.init(value: value, in: bounds, label: label, currentValueLabel: { EmptyView() }) } }
extension GroupBox { public init(label: Label, @ViewBuilder content: () -> Content) { self.init(content: content, label: { label }) } }
extension SecureField where Label == Text { public init(_ titleKey: LocalizedStringKey, text: Binding<String>, onCommit: @escaping () -> Void) { self.init(titleKey, text: text) }; public init<S>(_ title: S, text: Binding<String>, onCommit: @escaping () -> Void) where S: StringProtocol { self.init(title, text: text) } }
extension View { @inlinable public func transformEnvironment<V>(_ keyPath: WritableKeyPath<EnvironmentValues, V>, transform: @escaping (inout V) -> Void) -> some View { return modifier(_EnvironmentKeyTransformModifier(keyPath: keyPath, transform: transform)) } }

extension LabelStyle where Self == IconOnlyLabelStyle { public static var iconOnly: IconOnlyLabelStyle { .init() } }
extension LabelStyle where Self == TitleOnlyLabelStyle { public static var titleOnly: TitleOnlyLabelStyle { .init() } }
extension LabelStyle where Self == TitleAndIconLabelStyle { public static var titleAndIcon: TitleAndIconLabelStyle { .init() } }
extension LabelStyle where Self == DefaultLabelStyle { public static var automatic: DefaultLabelStyle { .init() } }
public struct BorderedListStyle: ListStyle { public init() {} }
extension ListStyle where Self == SidebarListStyle { public static var sidebar: SidebarListStyle { .init() } }
extension ListStyle where Self == InsetListStyle { public static var inset: InsetListStyle { .init() } }
extension ListStyle where Self == PlainListStyle { public static var plain: PlainListStyle { .init() } }
extension ListStyle where Self == DefaultListStyle { public static var automatic: DefaultListStyle { .init() } }
extension ListStyle where Self == BorderedListStyle { public static var bordered: BorderedListStyle { .init() } }
extension TextFieldStyle where Self == DefaultTextFieldStyle { public static var automatic: DefaultTextFieldStyle { .init() } }
extension TextFieldStyle where Self == PlainTextFieldStyle { public static var plain: PlainTextFieldStyle { .init() } }
extension TextFieldStyle where Self == RoundedBorderTextFieldStyle { public static var roundedBorder: RoundedBorderTextFieldStyle { .init() } }
extension PickerStyle where Self == DefaultPickerStyle { public static var automatic: DefaultPickerStyle { .init() } }
public struct InlinePickerStyle: PickerStyle { public init() {}; public static func _look() -> Int { 2 } }
extension PickerStyle where Self == InlinePickerStyle { public static var inline: InlinePickerStyle { .init() } }
extension FormStyle where Self == AutomaticFormStyle { public static var automatic: AutomaticFormStyle { .init() } }
