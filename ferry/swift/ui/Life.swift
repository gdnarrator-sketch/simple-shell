import AppKit
import Combine

// MARK: - a whole program: its scenes, their windows, its menus

public struct _SceneInputs { var cx: Cx }
public struct _SceneOutputs { var l: [OneScene] }
final class OneScene {
    enum Kind { case group, single, settings, extra }
    let kind: Kind, id: String; var title: String, make: () -> AnyView, label: (() -> AnyView)?, env: EnvironmentValues
    var size: CGSize?, bar = true, resizes = true, content: [OneCommand] = [], on: Binding<Bool>?, panel = false, toolbarLook: NSWindow.ToolbarStyle = .automatic, value: ((Any) -> AnyView?)?
    init(_ k: Kind, _ id: String, _ t: String, _ e: EnvironmentValues, _ m: @escaping () -> AnyView) { kind = k; self.id = id; title = t; env = e; make = m }
}
public protocol Scene {
    associatedtype Body: Scene
    @SceneBuilder var body: Self.Body { get }
    static func _makeScene(scene: _GraphValue<Self>, inputs: _SceneInputs) -> _SceneOutputs
}
extension Scene {
    public static func _makeScene(scene: _GraphValue<Self>, inputs: _SceneInputs) -> _SceneOutputs {
        if Body.self == Never.self { return .init(l: []) }; var v = scene.value; inputs.cx.slot.become(Self.self); attach(&v, inputs.cx); return Body._makeScene(scene: _GraphValue(v.body), inputs: .init(cx: inputs.cx.down("body")))
    }
}
extension Never: Scene {}
@frozen public struct _EmptyScene: Scene { public init() {}; public var body: Never { fatalError() } }
func scenes<S: Scene>(_ s: S, _ cx: Cx) -> [OneScene] { S._makeScene(scene: _GraphValue(s), inputs: .init(cx: cx)).l }
public struct _TupleScene<T>: Scene { public var value: T; public init(_ v: T) { value = v }; public var body: Never { fatalError() }
    public static func _makeScene(scene: _GraphValue<Self>, inputs: _SceneInputs) -> _SceneOutputs { .init(l: Mirror(reflecting: scene.value.value).children.enumerated().flatMap { i, c in (c.value as? any Scene).map { scenes($0, inputs.cx.down(i)) } ?? [] }) } }
extension Optional: Scene where Wrapped: Scene { public var body: Never { fatalError() }; public static func _makeScene(scene: _GraphValue<Self>, inputs: _SceneInputs) -> _SceneOutputs { .init(l: scene.value.map { scenes($0, inputs.cx.down("some")) } ?? []) } }
@resultBuilder public struct SceneBuilder {
    public static func buildExpression<Content>(_ content: Content) -> Content where Content: Scene { content }
    public static func buildBlock<Content>(_ content: Content) -> Content where Content: Scene { content }
    public static func buildOptional(_ scene: (any Scene & _LimitedAvailabilitySceneMarker)?) -> some Scene { _EmptyScene() }
    public static func buildBlock<C0, C1>(_ c0: C0, _ c1: C1) -> some Scene where C0: Scene, C1: Scene { _TupleScene((c0, c1)) }
    public static func buildBlock<C0, C1, C2>(_ c0: C0, _ c1: C1, _ c2: C2) -> some Scene where C0: Scene, C1: Scene, C2: Scene { _TupleScene((c0, c1, c2)) }
    public static func buildBlock<C0, C1, C2, C3>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3) -> some Scene where C0: Scene, C1: Scene, C2: Scene, C3: Scene { _TupleScene((c0, c1, c2, c3)) }
    public static func buildBlock<C0, C1, C2, C3, C4>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4) -> some Scene where C0: Scene, C1: Scene, C2: Scene, C3: Scene, C4: Scene { _TupleScene((c0, c1, c2, c3, c4)) }
    public static func buildBlock<C0, C1, C2, C3, C4, C5>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4, _ c5: C5) -> some Scene where C0: Scene, C1: Scene, C2: Scene, C3: Scene, C4: Scene, C5: Scene { _TupleScene((c0, c1, c2, c3, c4, c5)) }
}
public protocol _LimitedAvailabilitySceneMarker {}

private func places<C: View>(_ v: C, _ cx: Cx) -> () -> AnyView { { AnyView(v) } }
public struct WindowGroup<Content>: Scene where Content: View {
    let id: String?, title: Text?, make: (Any?) -> Content?, takes: Any.Type?
    init(i: String?, t: Text?, takes: Any.Type? = nil, _ m: @escaping (Any?) -> Content?) { id = i; title = t; make = m; self.takes = takes }
    public init(id: String?, title: Text?, @ViewBuilder lazyContent: @escaping () -> Content) { self.init(i: id, t: title) { _ in lazyContent() } }
    public init(id: String, @ViewBuilder content: () -> Content) { let c = content(); self.init(i: id, t: nil) { _ in c } }
    public init(@ViewBuilder content: () -> Content) { let c = content(); self.init(i: nil, t: nil) { _ in c } }
    public init(_ title: Text, id: String, @ViewBuilder content: () -> Content) { let c = content(); self.init(i: id, t: title) { _ in c } }
    public init(_ titleKey: LocalizedStringKey, id: String, @ViewBuilder content: () -> Content) { let c = content(); self.init(i: id, t: Text(titleKey)) { _ in c } }
    public init<S>(_ title: S, id: String, @ViewBuilder content: () -> Content) where S: StringProtocol { let c = content(); self.init(i: id, t: Text(title)) { _ in c } }
    public init(_ title: Text, @ViewBuilder content: () -> Content) { let c = content(); self.init(i: nil, t: title) { _ in c } }
    public init(_ titleKey: LocalizedStringKey, @ViewBuilder content: () -> Content) { let c = content(); self.init(i: nil, t: Text(titleKey)) { _ in c } }
    public init<S>(_ title: S, @ViewBuilder content: () -> Content) where S: StringProtocol { let c = content(); self.init(i: nil, t: Text(title)) { _ in c } }
    public var body: Never { fatalError() }
    public static func _makeScene(scene: _GraphValue<Self>, inputs: _SceneInputs) -> _SceneOutputs {
        let v = scene.value, s = OneScene(.group, v.id ?? "group\(ObjectIdentifier(inputs.cx.slot).hashValue)", v.title?.made(nil).string ?? "", inputs.cx.env) { v.make(nil).map { AnyView($0) } ?? AnyView(EmptyView()) }
        s.value = { x in v.make(x).map { AnyView($0) } }; return .init(l: [s]) }
}
extension WindowGroup {
    public init<D, C>(id: String, for type: D.Type, @ViewBuilder content: @escaping (Binding<D?>) -> C) where Content == PresentedWindowContent<D, C>, D: Codable, D: Hashable, C: View { self.init(i: id, t: nil, takes: type) { x in PresentedWindowContent(v: x as? D, c: content) } }
    public init<D, C>(for type: D.Type, @ViewBuilder content: @escaping (Binding<D?>) -> C) where Content == PresentedWindowContent<D, C>, D: Codable, D: Hashable, C: View { self.init(i: nil, t: nil, takes: type) { x in PresentedWindowContent(v: x as? D, c: content) } }
}
public struct PresentedWindowContent<Data, Content>: View where Data: Codable, Data: Hashable, Content: View { @State var v: Data?; let c: (Binding<Data?>) -> Content; init(v: Data?, c: @escaping (Binding<Data?>) -> Content) { _v = State(wrappedValue: v); self.c = c }; public var body: some View { c($v) } }
public struct Window<Content>: Scene where Content: View {
    let id: String, title: Text, c: Content
    public init(_ title: Text, id: String, @ViewBuilder content: () -> Content) { self.id = id; self.title = title; c = content() }
    public init(_ titleKey: LocalizedStringKey, id: String, @ViewBuilder content: () -> Content) { self.init(Text(titleKey), id: id, content: content) }
    public init<S>(_ title: S, id: String, @ViewBuilder content: () -> Content) where S: StringProtocol { self.init(Text(title), id: id, content: content) }
    public var body: Never { fatalError() }
    public static func _makeScene(scene: _GraphValue<Self>, inputs: _SceneInputs) -> _SceneOutputs { let v = scene.value; return .init(l: [OneScene(.single, v.id, v.title.made(nil).string, inputs.cx.env) { AnyView(v.c) }]) }
}
public struct Settings<Content>: Scene where Content: View { let c: Content; public init(@ViewBuilder content: () -> Content) { c = content() }; public var body: Never { fatalError() }
    public static func _makeScene(scene: _GraphValue<Self>, inputs: _SceneInputs) -> _SceneOutputs { let v = scene.value; return .init(l: [OneScene(.settings, "settings", "Settings", inputs.cx.env) { AnyView(v.c) }]) } }
public struct MenuBarExtra<Label, Content>: Scene where Label: View, Content: View {
    let label: Label, c: Content, on: Binding<Bool>?
    public init(@ViewBuilder content: () -> Content, @ViewBuilder label: () -> Label) { c = content(); self.label = label(); on = nil }
    public init(isInserted: Binding<Bool>, @ViewBuilder content: () -> Content, @ViewBuilder label: () -> Label) { c = content(); self.label = label(); on = isInserted }
    public var body: Never { fatalError() }
    public static func _makeScene(scene: _GraphValue<Self>, inputs: _SceneInputs) -> _SceneOutputs { let v = scene.value, s = OneScene(.extra, "extra\(ObjectIdentifier(inputs.cx.slot).hashValue)", "", inputs.cx.env) { AnyView(v.c) }; s.label = { AnyView(v.label) }; s.on = v.on; return .init(l: [s]) }
}
extension MenuBarExtra where Label == Text {
    public init(_ titleKey: LocalizedStringKey, @ViewBuilder content: () -> Content) { self.init(content: content) { Text(titleKey) } }
    public init<S>(_ title: S, @ViewBuilder content: () -> Content) where S: StringProtocol { self.init(content: content) { Text(title) } }
    public init(_ titleKey: LocalizedStringKey, isInserted: Binding<Bool>, @ViewBuilder content: () -> Content) { self.init(isInserted: isInserted, content: content) { Text(titleKey) } }
    public init<S>(_ title: S, isInserted: Binding<Bool>, @ViewBuilder content: () -> Content) where S: StringProtocol { self.init(isInserted: isInserted, content: content) { Text(title) } }
}
extension MenuBarExtra where Label == SwiftUJ.Label<Text, Image> {
    public init(_ titleKey: LocalizedStringKey, systemImage: String, @ViewBuilder content: () -> Content) { self.init(content: content) { SwiftUJ.Label(titleKey, systemImage: systemImage) } }
    public init<S>(_ title: S, systemImage: String, @ViewBuilder content: () -> Content) where S: StringProtocol { self.init(content: content) { SwiftUJ.Label(title, systemImage: systemImage) } }
    public init(_ titleKey: LocalizedStringKey, image: String, @ViewBuilder content: () -> Content) { self.init(content: content) { SwiftUJ.Label(titleKey, image: image) } }
    public init<S>(_ title: S, image: String, @ViewBuilder content: () -> Content) where S: StringProtocol { self.init(content: content) { SwiftUJ.Label(title, image: image) } }
}

// MARK: - what is said about scenes

public protocol _SceneModifier { associatedtype Body: Scene; typealias SceneContent = _SceneModifier_Content<Self>; @SceneBuilder func body(content: SceneContent) -> Body; static func _makeScene(modifier: _GraphValue<Self>, inputs: _SceneInputs, body: @escaping (_Graph, _SceneInputs) -> _SceneOutputs) -> _SceneOutputs }
public struct _SceneModifier_Content<Modifier>: Scene where Modifier: _SceneModifier { public var body: Never { fatalError() } }
extension _SceneModifier where Body == Never { public func body(content: SceneContent) -> Never { fatalError() } }
extension _SceneModifier { public static func _makeScene(modifier: _GraphValue<Self>, inputs: _SceneInputs, body: @escaping (_Graph, _SceneInputs) -> _SceneOutputs) -> _SceneOutputs { body(_Graph(), inputs) } }
struct SceneChange: _SceneModifier { typealias Body = Never; var env: ((inout EnvironmentValues) -> Void)?; let f: (OneScene, Cx) -> Void
    static func _makeScene(modifier: _GraphValue<Self>, inputs: _SceneInputs, body: @escaping (_Graph, _SceneInputs) -> _SceneOutputs) -> _SceneOutputs { var c = inputs.cx.down("scene"); modifier.value.env?(&c.env); let o = body(_Graph(), .init(cx: c)); for s in o.l { modifier.value.f(s, inputs.cx) }; return o } }
extension _EnvironmentKeyWritingModifier: _SceneModifier { public static func _makeScene(modifier: _GraphValue<Self>, inputs: _SceneInputs, body: @escaping (_Graph, _SceneInputs) -> _SceneOutputs) -> _SceneOutputs { var c = inputs.cx; c.env[keyPath: modifier.value.keyPath] = modifier.value.value; return body(_Graph(), .init(cx: c)) } }
extension ModifiedContent: Scene where Content: Scene, Modifier: _SceneModifier {
    public var body: Never { fatalError() }
    public static func _makeScene(scene: _GraphValue<Self>, inputs: _SceneInputs) -> _SceneOutputs { let v = scene.value; return Modifier._makeScene(modifier: _GraphValue(v.modifier), inputs: inputs) { _, i in .init(l: scenes(v.content, i.cx.down("content"))) } }
}
public protocol WindowStyle {}
public struct DefaultWindowStyle: WindowStyle { public init() {} }; public struct HiddenTitleBarWindowStyle: WindowStyle { public init() {} }; public struct TitleBarWindowStyle: WindowStyle { public init() {} }; public struct PlainWindowStyle: WindowStyle { public init() {} }
extension WindowStyle where Self == DefaultWindowStyle { public static var automatic: DefaultWindowStyle { .init() } }
extension WindowStyle where Self == HiddenTitleBarWindowStyle { public static var hiddenTitleBar: HiddenTitleBarWindowStyle { .init() } }
extension WindowStyle where Self == TitleBarWindowStyle { public static var titleBar: TitleBarWindowStyle { .init() } }
public protocol WindowToolbarStyle {}
public struct DefaultWindowToolbarStyle: WindowToolbarStyle { public init() {} }; public struct UnifiedWindowToolbarStyle: WindowToolbarStyle { public init(showsTitle: Bool) {}; public init() {} }; public struct UnifiedCompactWindowToolbarStyle: WindowToolbarStyle { public init(showsTitle: Bool) {}; public init() {} }; public struct ExpandedWindowToolbarStyle: WindowToolbarStyle { public init() {} }
extension WindowToolbarStyle where Self == DefaultWindowToolbarStyle { public static var automatic: DefaultWindowToolbarStyle { .init() } }
extension WindowToolbarStyle where Self == UnifiedWindowToolbarStyle { public static var unified: UnifiedWindowToolbarStyle { .init() }; public static func unified(showsTitle: Bool) -> UnifiedWindowToolbarStyle { .init() } }
extension WindowToolbarStyle where Self == UnifiedCompactWindowToolbarStyle { public static var unifiedCompact: UnifiedCompactWindowToolbarStyle { .init() }; public static func unifiedCompact(showsTitle: Bool) -> UnifiedCompactWindowToolbarStyle { .init() } }
extension WindowToolbarStyle where Self == ExpandedWindowToolbarStyle { public static var expanded: ExpandedWindowToolbarStyle { .init() } }
public protocol MenuBarExtraStyle {}
public struct AutomaticMenuBarExtraStyle: MenuBarExtraStyle { public init() {} }; public struct PullDownMenuBarExtraStyle: MenuBarExtraStyle { public init() {} }; public struct WindowMenuBarExtraStyle: MenuBarExtraStyle { public init() {} }
extension MenuBarExtraStyle where Self == AutomaticMenuBarExtraStyle { public static var automatic: AutomaticMenuBarExtraStyle { .init() } }
extension MenuBarExtraStyle where Self == PullDownMenuBarExtraStyle { public static var menu: PullDownMenuBarExtraStyle { .init() } }
extension MenuBarExtraStyle where Self == WindowMenuBarExtraStyle { public static var window: WindowMenuBarExtraStyle { .init() } }
public struct WindowResizability { let k: Int; public static var automatic: WindowResizability { .init(k: 0) }; public static var contentSize: WindowResizability { .init(k: 1) }; public static var contentMinSize: WindowResizability { .init(k: 2) } }
extension Scene {
    public func modifier<T>(_ modifier: T) -> ModifiedContent<Self, T> { ModifiedContent(content: self, modifier: modifier) }
    public func windowStyle<S>(_ style: S) -> some Scene where S: WindowStyle { let hide = style is HiddenTitleBarWindowStyle || style is PlainWindowStyle; return modifier(SceneChange { s, _ in if hide { s.bar = false } }) }
    public func windowToolbarStyle<S>(_ style: S) -> some Scene where S: WindowToolbarStyle { let k: NSWindow.ToolbarStyle = style is UnifiedWindowToolbarStyle ? .unified : style is UnifiedCompactWindowToolbarStyle ? .unifiedCompact : style is ExpandedWindowToolbarStyle ? .expanded : .automatic; return modifier(SceneChange { s, _ in s.toolbarLook = k }) }
    public func windowResizability(_ resizability: WindowResizability) -> some Scene { modifier(SceneChange { s, _ in s.resizes = resizability.k != 1 }) }
    public func defaultSize(_ size: CGSize) -> some Scene { modifier(SceneChange { s, _ in s.size = size }) }
    public func defaultSize(width: CGFloat, height: CGFloat) -> some Scene { defaultSize(CGSize(width: width, height: height)) }
    public func defaultPosition(_ position: UnitPoint) -> some Scene { self }
    public func handlesExternalEvents(matching conditions: Set<String>) -> some Scene { self }
    public func menuBarExtraStyle<S>(_ style: S) -> some Scene where S: MenuBarExtraStyle { let w = style is WindowMenuBarExtraStyle; return modifier(SceneChange { s, _ in s.panel = w }) }
    public func commands<Content>(@CommandsBuilder content: () -> Content) -> some Scene where Content: Commands { let c = content(); return modifier(SceneChange { s, cx in s.content += commandList(c, cx.down("commands")) }) }
    public func commandsRemoved() -> some Scene { modifier(SceneChange { s, _ in s.content = [] }) }
    public func environment<V>(_ keyPath: WritableKeyPath<EnvironmentValues, V>, _ value: V) -> some Scene { modifier(_EnvironmentKeyWritingModifier(keyPath: keyPath, value: value)) }
    public func environmentObject<T>(_ object: T) -> some Scene where T: ObservableObject { modifier(SceneChange(env: { $0.objects[ObjectIdentifier(T.self)] = object }) { _, _ in }) }
    public func onChange<V>(of value: V, perform action: @escaping (_ newValue: V) -> Void) -> some Scene where V: Equatable { modifier(SceneChange { _, cx in let was = cx.slot.kept["was"] as? V; cx.slot.kept["was"] = value; if let w = was, w != value { cx.host.after.append { action(value) } } }) }
    public func onChange<V>(of value: V, initial: Bool = false, _ action: @escaping (_ oldValue: V, _ newValue: V) -> Void) -> some Scene where V: Equatable { modifier(SceneChange { _, cx in let was = cx.slot.kept["was"] as? V; cx.slot.kept["was"] = value; if let w = was { if w != value { cx.host.after.append { action(w, value) } } } else if initial { cx.host.after.append { action(value, value) } } }) }
    public func onChange<V>(of value: V, initial: Bool = false, _ action: @escaping () -> Void) -> some Scene where V: Equatable { onChange(of: value, initial: initial) { _, _ in action() } }
}

// MARK: - menus of a program

public struct _CommandsInputs { var cx: Cx }
public struct _CommandsOutputs { var l: [OneCommand] }
public struct _ResolvedCommands { var l: [OneCommand] = [] }
struct OneCommand { enum How { case before, after, instead, menu }; let how: How, at: String, l: () -> [Item] }
public protocol Commands {
    associatedtype Body: Commands
    @CommandsBuilder var body: Self.Body { get }
    func _resolve(into resolved: inout _ResolvedCommands)
    static func _makeCommands(content: _GraphValue<Self>, inputs: _CommandsInputs) -> _CommandsOutputs
}
extension Commands {
    public func _resolve(into resolved: inout _ResolvedCommands) {}
    public static func _makeCommands(content: _GraphValue<Self>, inputs: _CommandsInputs) -> _CommandsOutputs { if Body.self == Never.self { return .init(l: []) }; var v = content.value; inputs.cx.slot.become(Self.self); attach(&v, inputs.cx); return Body._makeCommands(content: _GraphValue(v.body), inputs: .init(cx: inputs.cx.down("body"))) }
}
func commandList<C: Commands>(_ c: C, _ cx: Cx) -> [OneCommand] { C._makeCommands(content: _GraphValue(c), inputs: .init(cx: cx)).l }
extension Never: Commands {}
public struct EmptyCommands: Commands { public init() {}; public var body: Never { fatalError() } }
public struct TupleCommandContent<T>: Commands { let value: T; public init(_ v: T) { value = v }; public var body: Never { fatalError() }
    public static func _makeCommands(content: _GraphValue<Self>, inputs: _CommandsInputs) -> _CommandsOutputs { .init(l: Mirror(reflecting: content.value.value).children.enumerated().flatMap { i, c in (c.value as? any Commands).map { commandList($0, inputs.cx.down(i)) } ?? [] }) } }
extension Optional: Commands where Wrapped: Commands { public var body: Never { fatalError() }; public static func _makeCommands(content: _GraphValue<Self>, inputs: _CommandsInputs) -> _CommandsOutputs { .init(l: content.value.map { commandList($0, inputs.cx.down("some")) } ?? []) } }
extension _ConditionalContent: Commands where TrueContent: Commands, FalseContent: Commands { public var body: Never { fatalError() }; public static func _makeCommands(content: _GraphValue<Self>, inputs: _CommandsInputs) -> _CommandsOutputs { switch content.value.storage { case .trueContent(let a): return .init(l: commandList(a, inputs.cx.down("yes"))); case .falseContent(let b): return .init(l: commandList(b, inputs.cx.down("no"))) } } }
extension Group: Commands where Content: Commands { public var body: Never { fatalError() }; public init(@CommandsBuilder content: () -> Content) { self.init(_c: content()) }; public static func _makeCommands(content: _GraphValue<Self>, inputs: _CommandsInputs) -> _CommandsOutputs { .init(l: commandList(content.value.content, inputs.cx.down("group"))) } }
@resultBuilder public struct CommandsBuilder {
    public static func buildExpression<Content>(_ content: Content) -> Content where Content: Commands { content }
    public static func buildBlock() -> EmptyCommands { EmptyCommands() }
    public static func buildBlock<Content>(_ content: Content) -> Content where Content: Commands { content }
    public static func buildIf<C>(_ content: C?) -> C? where C: Commands { content }
    public static func buildEither<T, F>(first: T) -> _ConditionalContent<T, F> where T: Commands, F: Commands { _ConditionalContent(storage: .trueContent(first)) }
    public static func buildEither<T, F>(second: F) -> _ConditionalContent<T, F> where T: Commands, F: Commands { _ConditionalContent(storage: .falseContent(second)) }
    public static func buildBlock<C0, C1>(_ c0: C0, _ c1: C1) -> some Commands where C0: Commands, C1: Commands { TupleCommandContent((c0, c1)) }
    public static func buildBlock<C0, C1, C2>(_ c0: C0, _ c1: C1, _ c2: C2) -> some Commands where C0: Commands, C1: Commands, C2: Commands { TupleCommandContent((c0, c1, c2)) }
    public static func buildBlock<C0, C1, C2, C3>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3) -> some Commands where C0: Commands, C1: Commands, C2: Commands, C3: Commands { TupleCommandContent((c0, c1, c2, c3)) }
    public static func buildBlock<C0, C1, C2, C3, C4>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4) -> some Commands where C0: Commands, C1: Commands, C2: Commands, C3: Commands, C4: Commands { TupleCommandContent((c0, c1, c2, c3, c4)) }
    public static func buildBlock<C0, C1, C2, C3, C4, C5>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4, _ c5: C5) -> some Commands where C0: Commands, C1: Commands, C2: Commands, C3: Commands, C4: Commands, C5: Commands { TupleCommandContent((c0, c1, c2, c3, c4, c5)) }
    public static func buildBlock<C0, C1, C2, C3, C4, C5, C6>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4, _ c5: C5, _ c6: C6) -> some Commands where C0: Commands, C1: Commands, C2: Commands, C3: Commands, C4: Commands, C5: Commands, C6: Commands { TupleCommandContent((c0, c1, c2, c3, c4, c5, c6)) }
}
public struct CommandGroupPlacement { let k: String
    public static let appInfo = Self(k: "appInfo"), appSettings = Self(k: "appSettings"), systemServices = Self(k: "systemServices"), appVisibility = Self(k: "appVisibility"), appTermination = Self(k: "appTermination"), newItem = Self(k: "newItem"), saveItem = Self(k: "saveItem"), importExport = Self(k: "importExport"), printItem = Self(k: "printItem"), undoRedo = Self(k: "undoRedo"), pasteboard = Self(k: "pasteboard"), textEditing = Self(k: "textEditing"), textFormatting = Self(k: "textFormatting"), toolbar = Self(k: "toolbar"), sidebar = Self(k: "sidebar"), windowSize = Self(k: "windowSize"), windowList = Self(k: "windowList"), singleWindowList = Self(k: "singleWindowList"), windowArrangement = Self(k: "windowArrangement"), help = Self(k: "help") }
public struct CommandGroup<Content>: Commands where Content: View { let how: OneCommand.How, at: String, c: Content
    public init(before group: CommandGroupPlacement, @ViewBuilder addition: () -> Content) { how = .before; at = group.k; c = addition() }
    public init(after group: CommandGroupPlacement, @ViewBuilder addition: () -> Content) { how = .after; at = group.k; c = addition() }
    public init(replacing group: CommandGroupPlacement, @ViewBuilder addition: () -> Content) { how = .instead; at = group.k; c = addition() }
    public var body: Never { fatalError() }
    public static func _makeCommands(content: _GraphValue<Self>, inputs: _CommandsInputs) -> _CommandsOutputs { let v = content.value, cx = inputs.cx, l = build(v.c, cx.down("items")); return .init(l: [OneCommand(how: v.how, at: v.at) { l }]) } }
public struct CommandMenu<Content>: Commands where Content: View { let name: Text, c: Content
    public init(_ nameKey: LocalizedStringKey, @ViewBuilder content: () -> Content) { name = Text(nameKey); c = content() }
    public init(_ name: Text, @ViewBuilder content: () -> Content) { self.name = name; c = content() }
    public init<S>(_ name: S, @ViewBuilder content: () -> Content) where S: StringProtocol { self.name = Text(name); c = content() }
    public var body: Never { fatalError() }
    public static func _makeCommands(content: _GraphValue<Self>, inputs: _CommandsInputs) -> _CommandsOutputs { let v = content.value, l = build(v.c, inputs.cx.down("items")); return .init(l: [OneCommand(how: .menu, at: v.name.made(nil).string) { l }]) } }
public struct SidebarCommands: Commands { public init() {}; public var body: some Commands { CommandGroup(before: .toolbar) { Button("Toggle Sidebar") { NSApp.sendAction(Selector(("toggleSidebar:")), to: nil, from: nil) }.keyboardShortcut("s", modifiers: [.control, .command]) } } }
public struct ToolbarCommands: Commands { public init() {}; public var body: some Commands { EmptyCommands() } }
public struct TextEditingCommands: Commands { public init() {}; public var body: some Commands { EmptyCommands() } }
public struct TextFormattingCommands: Commands { public init() {}; public var body: some Commands { EmptyCommands() } }
public struct InspectorCommands: Commands { public init() {}; public var body: some Commands { EmptyCommands() } }
public struct ImportFromDevicesCommands: Commands { public init() {}; public var body: some Commands { EmptyCommands() } }

// MARK: - App

public protocol App { associatedtype Body: Scene; @SceneBuilder var body: Self.Body { get }; init() }
struct Running<A: App>: View { let app: A; typealias Body = Never; var body: Never { fatalError() }
    static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { var v = view.value.app; let cx = inputs.cx; cx.slot.become(Self.self); attach(&v, cx); Runner.one.take(scenes(v.body, cx.down("scenes"))); return .init(items: []) } }
extension App { public static func main() { let app = Self(); let n = NSApplication.shared; n.setActivationPolicy((Bundle.main.object(forInfoDictionaryKey: "LSUIElement") as? NSNumber)?.boolValue == true ? .accessory : .regular); Runner.one.begin(Host { AnyView(Running(app: app)) }); n.run() } }
var theDelegate: NSObject?
@propertyWrapper public struct NSApplicationDelegateAdaptor<DelegateType>: DynamicProperty where DelegateType: NSObject, DelegateType: NSApplicationDelegate {
    let d: DelegateType
    init(d: DelegateType) { self.d = d }
    public init(_ delegateType: DelegateType.Type = DelegateType.self) { d = (theDelegate as? DelegateType) ?? DelegateType(); theDelegate = d }
    public var wrappedValue: DelegateType { d }
}
extension NSApplicationDelegateAdaptor: Held where DelegateType: ObservableObject { func hold(_ cx: Cx, _ at: Int) { watch(d, cx, at) }; public var projectedValue: ObservedObject<DelegateType>.Wrapper { ObservedObject(wrappedValue: d).projectedValue } }

/// Opens and keeps the windows, builds the menus.
final class Runner: NSObject, NSWindowDelegate, NSMenuDelegate {
    static let one = Runner()
    var host: Host!, now: [OneScene] = [], open: [(NSWindow, String, Any?)] = [], bars: [String: (NSStatusItem, MenuMaker?, NSPanel?)] = [:], started = false, makers: [MenuMaker] = []
    func begin(_ h: Host) {
        host = h; h.rebuild(); if let d = theDelegate as? NSApplicationDelegate { NSApp.delegate = d }
        let c = NotificationCenter.default; c.addObserver(self, selector: #selector(ready), name: NSApplication.willFinishLaunchingNotification, object: nil); c.addObserver(self, selector: #selector(again), name: Notification.Name("NSApplicationShouldHandleReopen"), object: nil)
        let l = h.after; h.after = []; DispatchQueue.main.async { for f in l { f() } }
    }
    @objc func ready() { if started { return }; started = true; menus(); extras(); if let s = now.first(where: { $0.kind == .group || $0.kind == .single }), now.first(where: { $0.kind != .settings })?.kind != .extra { show(s, nil) } }
    @objc func again() { if open.isEmpty, let s = now.first(where: { $0.kind == .group || $0.kind == .single }) { show(s, nil) } }
    func take(_ l: [OneScene]) {
        now = l; let after = host?.after ?? []; if host != nil { DispatchQueue.main.async { for f in after { f() } } }; if !started { return }
        for (w, id, v) in open { if let s = l.first(where: { $0.id == id }), let c = w.contentViewController as? NSHostingController<AnyView> { c.rootView = root(s, v, w) } }; menus(); extras()
    }
    private func root(_ s: OneScene, _ v: Any?, _ w: NSWindow) -> AnyView { var e = s.env; e.closes = { [weak w] in w?.close() }; return AnyView(((v.flatMap { s.value?($0) }) ?? s.make()).modifier(Within(env: e))) }
    @discardableResult func show(_ s: OneScene, _ v: Any?) -> NSWindow {
        if let o = open.first(where: { $0.1 == s.id && (s.kind != .group || (v != nil && ($0.2 as? AnyHashable) == (v as? AnyHashable))) }) { o.0.makeKeyAndOrderFront(nil); return o.0 }
        let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 400, height: 300), styleMask: s.kind == .settings ? [.titled, .closable, .miniaturizable] : s.resizes ? [.titled, .closable, .miniaturizable, .resizable] : [.titled, .closable, .miniaturizable], backing: .buffered, defer: false)
        let name = (Bundle.main.object(forInfoDictionaryKey: "CFBundleDisplayName") ?? Bundle.main.object(forInfoDictionaryKey: "CFBundleName")) as? String ?? ProcessInfo.processInfo.processName
        w.title = s.kind == .settings ? "\(name) Settings" : s.title.isEmpty ? name : s.title; w.isReleasedWhenClosed = false; w.delegate = self; w.toolbarStyle = s.toolbarLook
        if !s.bar { w.styleMask.insert(.fullSizeContentView); w.titlebarAppearsTransparent = true; w.titleVisibility = .hidden }
        let c = NSHostingController(rootView: root(s, v, w)); let fit = c.sizeThatFits(in: CGSize(width: CGFloat.nan, height: .nan)); w.contentViewController = c
        let z = s.size ?? CGSize(width: fit.width < 20 || fit.width > 4000 ? 900 : fit.width, height: fit.height < 20 || fit.height > 3000 ? 600 : fit.height); let room = (NSScreen.main ?? NSScreen.screens.first)?.visibleFrame.size ?? CGSize(width: 1280, height: 720); w.setContentSize(CGSize(width: min(z.width, room.width - 20), height: min(z.height, room.height - 60))); w.center()
        let n = open.filter { $0.1 == s.id }.count; if n > 0 { w.setFrameOrigin(NSPoint(x: w.frame.minX + CGFloat(n * 22), y: w.frame.minY - CGFloat(n * 22))) }
        open.append((w, s.id, v)); w.makeKeyAndOrderFront(nil); return w
    }
    func windowWillClose(_ n: Notification) { guard let w = n.object as? NSWindow else { return }; open.removeAll { $0.0 === w } }
    func named(_ id: String?, _ v: Any?) { if let s = now.first(where: { id == nil ? $0.kind == .group : $0.id == id }) { show(s, v) } }
    @objc func settings(_ x: Any?) { if let s = now.first(where: { $0.kind == .settings }) { show(s, nil); NSApp.activate(ignoringOtherApps: true) } }
    @objc func another(_ x: Any?) { if let s = now.first(where: { $0.kind == .group }) { show(s, nil) } }
    private func extras() {
        for s in now where s.kind == .extra {
            if s.on?.wrappedValue == false { if let b = bars.removeValue(forKey: s.id) { NSStatusBar.system.removeStatusItem(b.0) }; continue }
            let b = bars[s.id] ?? (NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength), nil, nil); let h = Host { AnyView(s.label!().modifier(Within(env: s.env))) }; h.rebuild(); let i = h.item
            b.0.button?.title = i.picture == nil ? i.title : ""; b.0.button?.image = i.picture ?? i.deep.compactMap { $0.picture }.first
            if s.panel { let c = NSHostingController(rootView: AnyView(s.make().modifier(Within(env: s.env)))); let p = b.2 ?? NSPanel(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true); p.contentViewController = c; p.level = .popUpMenu; b.0.button?.target = self; b.0.button?.action = #selector(drop(_:)); bars[s.id] = (b.0, nil, p) }
            else { let inner = Host { AnyView(s.make().modifier(Within(env: s.env))) }; let m = MenuMaker { inner.rebuild(); return [inner.item] }; let menu = NSMenu(); menu.delegate = m; m.menuNeedsUpdate(menu); b.0.menu = menu; bars[s.id] = (b.0, m, nil) }
        }
    }
    @objc func drop(_ b: NSButton) { guard let (i, _, p) = bars.values.first(where: { $0.0.button === b }), let p = p else { return }; if p.isVisible { p.orderOut(nil); return }; if let f = i.button?.window?.frame { let s = p.frame.size; p.setFrameOrigin(NSPoint(x: f.midX - s.width / 2, y: f.minY - s.height - 4)) }; p.makeKeyAndOrderFront(nil) }
    private func menus() {
        makers = []; let all = now.flatMap { $0.content }; let name = (Bundle.main.object(forInfoDictionaryKey: "CFBundleName") as? String) ?? ProcessInfo.processInfo.processName; let top = NSMenu()
        func item(_ t: String, _ a: Selector?, _ k: String = "", _ m: NSEvent.ModifierFlags = .command, _ to: AnyObject? = nil) -> NSMenuItem { let i = NSMenuItem(title: t, action: a, keyEquivalent: k); i.keyEquivalentModifierMask = m; i.target = to; return i }
        func menu(_ t: String, _ parts: [(String, [NSMenuItem])]) {
            let m = NSMenu(title: t); var first = true
            for (k, l) in parts { func put(_ h: OneCommand.How) { for c in all where c.how == h && c.at == k { let x = NSMenu(), mk = MenuMaker(c.l); makers.append(mk); mk.fill(x, c.l()); let its = x.items; if its.isEmpty { continue }; if !first { m.addItem(.separator()) }; first = false; for i in its { x.removeItem(i); m.addItem(i) } } }
                put(.before); if all.contains(where: { $0.how == .instead && $0.at == k }) { put(.instead) } else if !l.isEmpty { if !first { m.addItem(.separator()) }; first = false; for i in l { m.addItem(i) } }; put(.after) }
            if m.items.isEmpty { return }; let i = NSMenuItem(title: t, action: nil, keyEquivalent: ""); i.submenu = m; top.addItem(i); if t == "Window" { NSApp.windowsMenu = m } }
        let set = now.contains { $0.kind == .settings }, many = now.contains { $0.kind == .group }
        menu(name, [("appInfo", [item("About \(name)", #selector(NSApplication.orderFrontStandardAboutPanel(_:)))]), ("appSettings", set ? [item("Settings…", #selector(settings(_:)), ",", .command, self)] : []), ("systemServices", []), ("appVisibility", [item("Hide \(name)", #selector(NSApplication.hide(_:)), "h"), item("Hide Others", #selector(NSApplication.hideOtherApplications(_:)), "h", [.command, .option]), item("Show All", #selector(NSApplication.unhideAllApplications(_:)))]), ("appTermination", [item("Quit \(name)", #selector(NSApplication.terminate(_:)), "q")])])
        menu("File", [("newItem", many ? [item("New Window", #selector(another(_:)), "n", .command, self)] : []), ("saveItem", [item("Close", #selector(NSWindow.performClose(_:)), "w")]), ("importExport", []), ("printItem", [])])
        menu("Edit", [("undoRedo", [item("Undo", Selector(("undo:")), "z"), item("Redo", Selector(("redo:")), "z", [.command, .shift])]), ("pasteboard", [item("Cut", #selector(NSText.cut(_:)), "x"), item("Copy", #selector(NSText.copy(_:)), "c"), item("Paste", #selector(NSText.paste(_:)), "v"), item("Delete", #selector(NSText.delete(_:))), item("Select All", #selector(NSText.selectAll(_:)), "a")]), ("textEditing", [])])
        menu("Format", [("textFormatting", [])]); menu("View", [("toolbar", []), ("sidebar", []), ("windowSize", [])])
        for c in all where c.how == .menu { let m = NSMenu(title: c.at), mk = MenuMaker(c.l); makers.append(mk); mk.fill(m, c.l()); let i = NSMenuItem(title: c.at, action: nil, keyEquivalent: ""); i.submenu = m; top.addItem(i) }
        menu("Window", [("windowList", [item("Minimize", #selector(NSWindow.performMiniaturize(_:)), "m"), item("Zoom", #selector(NSWindow.performZoom(_:)))]), ("singleWindowList", now.filter { $0.kind == .single }.map { s in let i = item(s.title, #selector(pick(_:)), "", .command, self); i.representedObject = s.id; return i }), ("windowArrangement", [item("Bring All to Front", #selector(NSApplication.arrangeInFront(_:)))])])
        menu("Help", [("help", [item("\(name) Help", #selector(NSApplication.showHelp(_:)), "?")])]); NSApp.mainMenu = top
    }
    @objc func pick(_ i: NSMenuItem) { if let id = i.representedObject as? String { named(id, nil) } }
}

// MARK: - what can be done to windows and pages from inside a view

enum KCloses {}; enum KOpens {}
extension EnvironmentValues {
    var closes: (() -> Void)? { get { self[Key<KCloses, (() -> Void)?>.self] } set { self[Key<KCloses, (() -> Void)?>.self] = newValue } }
    public var openWindow: OpenWindowAction { OpenWindowAction() }
    public var dismissWindow: DismissWindowAction { DismissWindowAction(f: closes) }
    public var openSettings: OpenSettingsAction { OpenSettingsAction() }
    public var openURL: OpenURLAction { get { self[Key<KOpens, OpenURLAction?>.self] ?? OpenURLAction { _ in .systemAction } } set { self[Key<KOpens, OpenURLAction?>.self] = newValue } }
}
public struct OpenWindowAction { public func callAsFunction(id: String) { Runner.one.named(id, nil) }; public func callAsFunction<D>(value: D) where D: Codable, D: Hashable { Runner.one.named(nil, value) }; public func callAsFunction<D>(id: String, value: D) where D: Codable, D: Hashable { Runner.one.named(id, value) } }
public struct DismissWindowAction { let f: (() -> Void)?; public func callAsFunction() { f?() }; public func callAsFunction(id: String) { for o in Runner.one.open where o.1 == id { o.0.close() } } }
public struct OpenSettingsAction { public func callAsFunction() { Runner.one.settings(nil) } }
public struct OpenURLAction { let h: (URL) -> Result
    public struct Result { let k: Int, u: URL?; public static let handled = Result(k: 0, u: nil), discarded = Result(k: 1, u: nil), systemAction = Result(k: 2, u: nil); public static func systemAction(_ url: URL) -> Result { Result(k: 2, u: url) } }
    public init(handler: @escaping (URL) -> Result) { h = handler }
    public func callAsFunction(_ url: URL) { let r = h(url); if r.k == 2 { NSWorkspace.shared.open(r.u ?? url) } }
    public func callAsFunction(_ url: URL, completion: @escaping (Bool) -> Void) { callAsFunction(url); completion(true) } }
public struct SettingsLink<Label>: View where Label: View { let l: Label; public init(@ViewBuilder label: () -> Label) { l = label() }; public var body: some View { Button { Runner.one.settings(nil) } label: { l } } }
extension SettingsLink where Label == DefaultSettingsLinkLabel { public init() { self.init { DefaultSettingsLinkLabel() } } }
public struct DefaultSettingsLinkLabel: View { public var body: some View { Text(verbatim: "Settings…") } }
extension Label where Title == Text, Icon == Image { public init(_ titleKey: LocalizedStringKey, image name: String) { self.init { Text(titleKey) } icon: { Image(name) } }; public init<S>(_ title: S, image name: String) where S: StringProtocol { self.init { Text(title) } icon: { Image(name) } } }
