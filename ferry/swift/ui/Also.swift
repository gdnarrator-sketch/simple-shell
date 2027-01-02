import AppKit
import Combine
import DeveloperToolsSupporz
import Symbolz

// MARK: - what more real apps asked for

public struct PopUpButtonPickerStyle: PickerStyle { public init() {}; public static func _look() -> Int { 0 } }
public struct ContextMenu<MenuItems> where MenuItems: View { let m: MenuItems; public init(@ViewBuilder menuItems: () -> MenuItems) { m = menuItems() } }
extension View {
    public func contextMenu<MenuItems>(_ contextMenu: ContextMenu<MenuItems>?) -> some View where MenuItems: View { let m = contextMenu?.m; return modifier(Choices { c in m.map { build($0, c) } ?? [] }) }
    public func focusable(_ isFocusable: Bool = true, onFocusChange: @escaping (_ isFocused: Bool) -> Void = { _ in }) -> some View { self }
    public func focusEffectDisabled(_ disabled: Bool = true) -> some View { self }
    public func alert<A, M, T>(_ titleKey: LocalizedStringKey, isPresented: Binding<Bool>, presenting data: T?, @ViewBuilder actions: (T) -> A, @ViewBuilder message: (T) -> M) -> some View where A: View, M: View { alert(titleKey.text(nil, nil), isPresented: isPresented, presenting: data, actions: actions, message: message) }
    public func alert<A, M>(_ title: Text, isPresented: Binding<Bool>, @ViewBuilder actions: () -> A, @ViewBuilder message: () -> M) -> some View where A: View, M: View { alert(title.made(nil).string, isPresented: isPresented, actions: actions, message: message) }
    public func alert<A>(_ title: Text, isPresented: Binding<Bool>, @ViewBuilder actions: () -> A) -> some View where A: View { alert(title.made(nil).string, isPresented: isPresented, actions: actions) }
}
extension WindowGroup {
    public init<D, C>(_ titleKey: LocalizedStringKey, for type: D.Type, @ViewBuilder content: @escaping (Binding<D?>) -> C) where Content == PresentedWindowContent<D, C>, D: Codable, D: Hashable, C: View { self.init(i: nil, t: Text(titleKey), takes: type) { x in PresentedWindowContent(v: x as? D, c: content) } }
    public init<D, C>(_ title: Text, for type: D.Type, @ViewBuilder content: @escaping (Binding<D?>) -> C) where Content == PresentedWindowContent<D, C>, D: Codable, D: Hashable, C: View { self.init(i: nil, t: title, takes: type) { x in PresentedWindowContent(v: x as? D, c: content) } }
    public init<S, D, C>(_ title: S, for type: D.Type, @ViewBuilder content: @escaping (Binding<D?>) -> C) where S: StringProtocol, Content == PresentedWindowContent<D, C>, D: Codable, D: Hashable, C: View { self.init(i: nil, t: Text(title), takes: type) { x in PresentedWindowContent(v: x as? D, c: content) } }
    public init<D, C>(_ titleKey: LocalizedStringKey, id: String, for type: D.Type, @ViewBuilder content: @escaping (Binding<D?>) -> C) where Content == PresentedWindowContent<D, C>, D: Codable, D: Hashable, C: View { self.init(i: id, t: Text(titleKey), takes: type) { x in PresentedWindowContent(v: x as? D, c: content) } }
}
extension Group: Scene where Content: Scene {
    public var body: Never { fatalError() }
    @inlinable public init(@SceneBuilder content: () -> Content) { self.init(_scenes: content()) }
    public init(_scenes c: Content) { self.init(_c: c) }
    public static func _makeScene(scene: _GraphValue<Self>, inputs: _SceneInputs) -> _SceneOutputs { Content._makeScene(scene: _GraphValue(scene.value.content), inputs: inputs) }
}
extension AnyTransition { public static func offset(x: CGFloat = 0, y: CGFloat = 0) -> AnyTransition { .slide }; public static func modifier<E>(active: E, identity: E) -> AnyTransition where E: ViewModifier { .opacity } }
public struct _ModifiersGesture<Content>: Gesture, Felt where Content: Gesture { public typealias Value = Content.Value; public typealias Body = Never; let g: Content, m: EventModifiers
    func feeler(_ c: @escaping (Content.Value) -> Void, _ e: @escaping (Content.Value) -> Void) -> Feeler { let want = m; func held() -> Bool { let f = NSEvent.modifierFlags; return (!want.contains(.command) || f.contains(.command)) && (!want.contains(.shift) || f.contains(.shift)) && (!want.contains(.option) || f.contains(.option)) && (!want.contains(.control) || f.contains(.control)) }; return feels(g, { if held() { c($0) } }, { if held() { e($0) } }) } }
extension Gesture { public func modifiers(_ modifiers: EventModifiers) -> _ModifiersGesture<Self> { .init(g: self, m: modifiers) } }
extension HorizontalAlignment { enum RowNear: AlignmentID { static func defaultValue(in d: ViewDimensions) -> CGFloat { 0 } }; enum RowFar: AlignmentID { static func defaultValue(in d: ViewDimensions) -> CGFloat { d.width } }; public static var listRowSeparatorLeading: HorizontalAlignment { .init(RowNear.self) }; public static var listRowSeparatorTrailing: HorizontalAlignment { .init(RowFar.self) } }
public struct AccessoryBarActionButtonStyle: PrimitiveButtonStyle, Looks { public init() {}; var look: ButtonLook { .bordered }; public func makeBody(configuration: Configuration) -> some View { Pressed(look: look, c: configuration) } }
public struct AccessoryBarButtonStyle: PrimitiveButtonStyle, Looks { public init() {}; var look: ButtonLook { .borderless }; public func makeBody(configuration: Configuration) -> some View { Pressed(look: look, c: configuration) } }
extension PrimitiveButtonStyle where Self == AccessoryBarActionButtonStyle { public static var accessoryBarAction: AccessoryBarActionButtonStyle { .init() } }
extension PrimitiveButtonStyle where Self == AccessoryBarButtonStyle { public static var accessoryBar: AccessoryBarButtonStyle { .init() } }
public struct SearchUnavailableContent {
    public struct Label: View { public var body: some View { VStack(spacing: 8) { Image(systemName: "magnifyingglass").font(.largeTitle).foregroundColor(.secondary); Text("No Results").bold() } } }
    public struct Description: View { let t: String?; public var body: some View { Text(t.map { "No results for “\($0)”. Check the spelling or try a new search." } ?? "Check the spelling or try a new search.") } }
    public struct Actions: View { public var body: some View { EmptyView() } } }
extension ContentUnavailableView where Label == SearchUnavailableContent.Label, Description == SearchUnavailableContent.Description, Actions == SearchUnavailableContent.Actions {
    public static var search: ContentUnavailableView { ContentUnavailableView(label: { SearchUnavailableContent.Label() }, description: { SearchUnavailableContent.Description(t: nil) }, actions: { SearchUnavailableContent.Actions() }) }
    public static func search(text: String) -> ContentUnavailableView { ContentUnavailableView(label: { SearchUnavailableContent.Label() }, description: { SearchUnavailableContent.Description(t: text.isEmpty ? nil : text) }, actions: { SearchUnavailableContent.Actions() }) } }
extension NSApplicationDelegateAdaptor where DelegateType: ObservableObject { public init(_ delegateType: DelegateType.Type = DelegateType.self) { let d = (theDelegate as? DelegateType) ?? DelegateType(); theDelegate = d; self.init(d: d) } }
@frozen public struct _IndefiniteSymbolEffectModifier: ViewModifier { var config: Symbolz.SymbolEffectConfiguration, options: Symbolz.SymbolEffectOptions, isActive: Bool; public func body(content: Content) -> some View { content } }
@frozen public struct _DiscreteSymbolEffectModifier<T>: ViewModifier where T: Equatable { var config: Symbolz.SymbolEffectConfiguration, options: Symbolz.SymbolEffectOptions, value: T; public func body(content: Content) -> some View { content } }
extension Menu {
    public init(_ titleKey: LocalizedStringKey, @ViewBuilder content: () -> Content, primaryAction: @escaping () -> Void) where Label == Text { self.init(content: content, label: { Text(titleKey) }, primaryAction: primaryAction) }
    public init<S>(_ title: S, @ViewBuilder content: () -> Content, primaryAction: @escaping () -> Void) where Label == Text, S: StringProtocol { self.init(content: content, label: { Text(title) }, primaryAction: primaryAction) }
}
extension Text { public func accessibilityLabel(_ label: LocalizedStringKey) -> Text { self }; public func accessibilityLabel(_ label: Text) -> Text { self }; public func accessibilityLabel<S>(_ label: S) -> Text where S: StringProtocol { self }; public func accessibilityHeading(_ level: AccessibilityHeadingLevel) -> Text { self } }
@frozen public enum AccessibilityHeadingLevel: UInt { case unspecified, h1, h2, h3, h4, h5, h6 }
extension Image { public enum Interpolation: Hashable { case none, low, medium, high }; public func interpolation(_ interpolation: Interpolation) -> Image { self }; public func antialiased(_ isAntialiased: Bool) -> Image { self } }
extension Label where Title == Text, Icon == Image {
    public init(_ titleKey: LocalizedStringKey, image resource: DeveloperToolsSupporz.ImageResource) { self.init { Text(titleKey) } icon: { Image(resource) } }
    public init<S>(_ title: S, image resource: DeveloperToolsSupporz.ImageResource) where S: StringProtocol { self.init { Text(title) } icon: { Image(resource) } }
}
extension Section where Parent == EmptyView, Content: View, Footer: View { public init(footer: Footer, @ViewBuilder content: () -> Content) { self.init(header: EmptyView(), footer: footer, content: content) }; public init(@ViewBuilder content: () -> Content, @ViewBuilder footer: () -> Footer) { self.init(header: EmptyView(), footer: footer(), content: content) } }
@available(macOS 12, *) extension Stepper where Label == Text {
    public init<F>(_ titleKey: LocalizedStringKey, value: Binding<F.FormatInput>, in bounds: ClosedRange<F.FormatInput>, step: F.FormatInput.Stride = 1, format: F, onEditingChanged: @escaping (Bool) -> Void = { _ in }) where F: ParseableFormatStyle, F.FormatInput: BinaryFloatingPoint, F.FormatOutput == String { self.init(value: value, in: bounds, step: step, onEditingChanged: onEditingChanged) { Text(titleKey) + Text(verbatim: " " + format.format(value.wrappedValue)) } }
    public init<F>(_ titleKey: LocalizedStringKey, value: Binding<F.FormatInput>, step: F.FormatInput.Stride = 1, format: F, onEditingChanged: @escaping (Bool) -> Void = { _ in }) where F: ParseableFormatStyle, F.FormatInput: BinaryFloatingPoint, F.FormatOutput == String { self.init(value: value, step: step, onEditingChanged: onEditingChanged) { Text(titleKey) + Text(verbatim: " " + format.format(value.wrappedValue)) } }
}
extension TextField where Label == Text {
    public init(_ titleKey: LocalizedStringKey, text: Binding<String>, axis: Axis) { self.init(titleKey, text: text) }
    public init<S>(_ title: S, text: Binding<String>, axis: Axis) where S: StringProtocol { self.init(title, text: text) }
    public init(_ titleKey: LocalizedStringKey, text: Binding<String>, prompt: Text?, axis: Axis) { self.init(titleKey, text: text, prompt: prompt) }
    public init<S>(_ title: S, text: Binding<String>, prompt: Text?, axis: Axis) where S: StringProtocol { self.init(title, text: text, prompt: prompt) }
}
extension FocusedValues { subscript<T>(o: ObjectOf<T>) -> T? { get { all[ObjectIdentifier(T.self)] as? T } set { all[ObjectIdentifier(T.self)] = newValue } } }
extension ObservableObject { public static var focusedValueKey: WritableKeyPath<FocusedValues, Self?> { \FocusedValues[ObjectOf<Self>()] } }
