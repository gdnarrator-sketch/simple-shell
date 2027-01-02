import AppKit
import Combine
import Observation
import UniformTypeIdentifiers

// MARK: - tools in the strip under a window's title

public struct _ToolbarInputs { var cx: Cx }
public struct _ToolbarOutputs { var l: [OneTool] }
public struct _ToolbarItemList { var l: [OneTool] = [] }
struct OneTool { let at: ToolbarItemPlacement, id: String, v: AnyView; var gap = false }
public struct ToolbarItemPlacement { let k: String
    public static let automatic = Self(k: "automatic"), principal = Self(k: "principal"), navigation = Self(k: "navigation"), primaryAction = Self(k: "primaryAction"), secondaryAction = Self(k: "secondaryAction"), status = Self(k: "status"), confirmationAction = Self(k: "confirm"), cancellationAction = Self(k: "cancel"), destructiveAction = Self(k: "destroy"), keyboard = Self(k: "keyboard")
    public static func accessoryBar<ID>(id: ID) -> ToolbarItemPlacement where ID: Hashable { Self(k: "accessory") } }
public protocol ToolbarContent {
    associatedtype Body: ToolbarContent
    @ToolbarContentBuilder var body: Self.Body { get }
    static func _makeToolbar(content: _GraphValue<Self>, inputs: _ToolbarInputs) -> _ToolbarOutputs
    static func _makeContent(content: _GraphValue<Self>, inputs: _GraphInputs, resolved: inout _ToolbarItemList)
}
extension ToolbarContent {
    public static func _makeToolbar(content: _GraphValue<Self>, inputs: _ToolbarInputs) -> _ToolbarOutputs { if Body.self == Never.self { return .init(l: []) }; var v = content.value; inputs.cx.slot.become(Self.self); attach(&v, inputs.cx); return Body._makeToolbar(content: _GraphValue(v.body), inputs: .init(cx: inputs.cx.down("body"))) }
    public static func _makeContent(content: _GraphValue<Self>, inputs: _GraphInputs, resolved: inout _ToolbarItemList) { resolved.l += _makeToolbar(content: content, inputs: .init(cx: inputs.cx)).l }
}
func toolList<C: ToolbarContent>(_ c: C, _ cx: Cx) -> [OneTool] { C._makeToolbar(content: _GraphValue(c), inputs: .init(cx: cx)).l }
public protocol CustomizableToolbarContent: ToolbarContent where Body: CustomizableToolbarContent {}
extension Never: ToolbarContent {}
extension Never: CustomizableToolbarContent {}
public struct TupleToolbarContent<T>: ToolbarContent { public var value: T; public init(_ value: T) { self.value = value }; public typealias Body = Never; public var body: Never { return fatalError() }
    public static func _makeToolbar(content: _GraphValue<Self>, inputs: _ToolbarInputs) -> _ToolbarOutputs { .init(l: Mirror(reflecting: content.value.value).children.enumerated().flatMap { i, c in (c.value as? any ToolbarContent).map { toolList($0, inputs.cx.down(i)) } ?? [] }) } }
extension Optional: ToolbarContent where Wrapped: ToolbarContent { public var body: Never { return fatalError() }; public static func _makeToolbar(content: _GraphValue<Self>, inputs: _ToolbarInputs) -> _ToolbarOutputs { .init(l: content.value.map { toolList($0, inputs.cx.down("some")) } ?? []) } }
extension _ConditionalContent: ToolbarContent where TrueContent: ToolbarContent, FalseContent: ToolbarContent { public var body: Never { return fatalError() }; public static func _makeToolbar(content: _GraphValue<Self>, inputs: _ToolbarInputs) -> _ToolbarOutputs { switch content.value.storage { case .trueContent(let a): return .init(l: toolList(a, inputs.cx.down("yes"))); case .falseContent(let b): return .init(l: toolList(b, inputs.cx.down("no"))) } } }
extension Group: ToolbarContent where Content: ToolbarContent { public var body: Never { return fatalError() }; public init(@ToolbarContentBuilder content: () -> Content) { self.init(_c: content()) }; public static func _makeToolbar(content: _GraphValue<Self>, inputs: _ToolbarInputs) -> _ToolbarOutputs { .init(l: toolList(content.value.content, inputs.cx.down("group"))) } }
@resultBuilder public struct ToolbarContentBuilder {
    public static func buildExpression<Content>(_ content: Content) -> Content where Content: ToolbarContent { content }
    public static func buildBlock<Content>(_ content: Content) -> some ToolbarContent where Content: ToolbarContent { content }
    public static func buildIf<Content>(_ content: Content?) -> Content? where Content: ToolbarContent { content }
    public static func buildEither<A, B>(first: A) -> _ConditionalContent<A, B> where A: ToolbarContent, B: ToolbarContent { _ConditionalContent(storage: .trueContent(first)) }
    public static func buildEither<A, B>(second: B) -> _ConditionalContent<A, B> where A: ToolbarContent, B: ToolbarContent { _ConditionalContent(storage: .falseContent(second)) }
    public static func buildBlock<C0, C1>(_ c0: C0, _ c1: C1) -> some ToolbarContent where C0: ToolbarContent, C1: ToolbarContent { TupleToolbarContent((c0, c1)) }
    public static func buildBlock<C0, C1, C2>(_ c0: C0, _ c1: C1, _ c2: C2) -> some ToolbarContent where C0: ToolbarContent, C1: ToolbarContent, C2: ToolbarContent { TupleToolbarContent((c0, c1, c2)) }
    public static func buildBlock<C0, C1, C2, C3>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3) -> some ToolbarContent where C0: ToolbarContent, C1: ToolbarContent, C2: ToolbarContent, C3: ToolbarContent { TupleToolbarContent((c0, c1, c2, c3)) }
    public static func buildBlock<C0, C1, C2, C3, C4>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4) -> some ToolbarContent where C0: ToolbarContent, C1: ToolbarContent, C2: ToolbarContent, C3: ToolbarContent, C4: ToolbarContent { TupleToolbarContent((c0, c1, c2, c3, c4)) }
    public static func buildBlock<C0, C1, C2, C3, C4, C5>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4, _ c5: C5) -> some ToolbarContent where C0: ToolbarContent, C1: ToolbarContent, C2: ToolbarContent, C3: ToolbarContent, C4: ToolbarContent, C5: ToolbarContent { TupleToolbarContent((c0, c1, c2, c3, c4, c5)) }
    public static func buildBlock<C0, C1, C2, C3, C4, C5, C6>(_ c0: C0, _ c1: C1, _ c2: C2, _ c3: C3, _ c4: C4, _ c5: C5, _ c6: C6) -> some ToolbarContent where C0: ToolbarContent, C1: ToolbarContent, C2: ToolbarContent, C3: ToolbarContent, C4: ToolbarContent, C5: ToolbarContent, C6: ToolbarContent { TupleToolbarContent((c0, c1, c2, c3, c4, c5, c6)) }
}
public struct ToolbarItem<ID, Content>: ToolbarContent where Content: View { public typealias Body = Never; public var body: Never { return fatalError() }; let p: ToolbarItemPlacement, i: ID, c: Content
    public static func _makeToolbar(content: _GraphValue<Self>, inputs: _ToolbarInputs) -> _ToolbarOutputs { let v = content.value, e = inputs.cx.env; return .init(l: [OneTool(at: v.p, id: (v.i as? String) ?? "tool\(ObjectIdentifier(inputs.cx.slot).hashValue)", v: AnyView(v.c.modifier(Within(env: e))))]) } }
extension ToolbarItem where ID == () { public init(placement: ToolbarItemPlacement = .automatic, @ViewBuilder content: () -> Content) { p = placement; i = (); c = content() } }
extension ToolbarItem: CustomizableToolbarContent where ID == String { public init(id: String, placement: ToolbarItemPlacement = .automatic, @ViewBuilder content: () -> Content) { p = placement; i = id; c = content() }; public init(id: String, placement: ToolbarItemPlacement = .automatic, showsByDefault: Bool, @ViewBuilder content: () -> Content) { p = placement; i = id; c = content() } }
extension ToolbarItem: Identifiable where ID: Hashable { public var id: ID { i } }
public struct ToolbarItemGroup<Content>: ToolbarContent where Content: View { public typealias Body = Never; public var body: Never { return fatalError() }; let p: ToolbarItemPlacement, c: Content
    public init(placement: ToolbarItemPlacement = .automatic, @ViewBuilder content: () -> Content) { p = placement; c = content() }
    public static func _makeToolbar(content: _GraphValue<Self>, inputs: _ToolbarInputs) -> _ToolbarOutputs { let v = content.value, e = inputs.cx.env; return .init(l: [OneTool(at: v.p, id: "tools\(ObjectIdentifier(inputs.cx.slot).hashValue)", v: AnyView(HStack(spacing: 6) { v.c }.modifier(Within(env: e))))]) } }
public struct SpacerSizing { let k: Int; public static let flexible = SpacerSizing(k: 0), fixed = SpacerSizing(k: 1) }
public struct ToolbarSpacer: ToolbarContent { public typealias Body = Never; public var body: Never { return fatalError() }; let p: ToolbarItemPlacement, s: SpacerSizing; public init(_ sizing: SpacerSizing = .flexible, placement: ToolbarItemPlacement = .automatic) { s = sizing; p = placement }
    public static func _makeToolbar(content: _GraphValue<Self>, inputs: _ToolbarInputs) -> _ToolbarOutputs { .init(l: [OneTool(at: content.value.p, id: content.value.s.k == 0 ? "flex" : "space", v: AnyView(EmptyView()), gap: true)]) } }
public struct ToolbarDefaultItemKind { public static let sidebarToggle = ToolbarDefaultItemKind(), title = ToolbarDefaultItemKind(), search = ToolbarDefaultItemKind() }
public struct ToolbarRole { public static var automatic: ToolbarRole { .init() }; public static var editor: ToolbarRole { .init() } }
public struct ToolbarPlacement { public static var automatic: ToolbarPlacement { .init() }; public static var windowToolbar: ToolbarPlacement { .init() } }
final class ToolHand: NSObject, NSToolbarDelegate {
    var l: [(String, OneTool?)] = [], views: [String: NSHostingView<AnyView>] = [:]
    func toolbarDefaultItemIdentifiers(_ t: NSToolbar) -> [NSToolbarItem.Identifier] { l.map { $0.1 == nil || $0.1!.gap ? ($0.0.hasPrefix("space") ? .space : .flexibleSpace) : NSToolbarItem.Identifier($0.0) } }
    func toolbarAllowedItemIdentifiers(_ t: NSToolbar) -> [NSToolbarItem.Identifier] { toolbarDefaultItemIdentifiers(t) }
    func toolbar(_ t: NSToolbar, itemForItemIdentifier i: NSToolbarItem.Identifier, willBeInsertedIntoToolbar f: Bool) -> NSToolbarItem? {
        guard let o = l.first(where: { $0.0 == i.rawValue })?.1 else { return nil }; let n = NSToolbarItem(itemIdentifier: i), v = NSHostingView(rootView: o.v); views[i.rawValue] = v; v.setFrameSize(v.fittingSize); n.view = v; n.minSize = v.frame.size; n.maxSize = v.frame.size; return n }
    func set(_ n: [OneTool], _ w: NSWindow) {
        let at = ["navigation"], mid = ["principal", "status"]; var seen: [String: Int] = [:]; let own = n.map { o -> (String, OneTool?) in let k = seen[o.id, default: 0]; seen[o.id] = k + 1; return (k == 0 ? o.id : "\(o.id).\(k)", o) }
        let a = own.filter { at.contains($0.1!.at.k) }, m = own.filter { mid.contains($0.1!.at.k) }, r = own.filter { !at.contains($0.1!.at.k) && !mid.contains($0.1!.at.k) }
        let all = a + [("flex1", nil)] + m + (m.isEmpty ? [] : [("flex2", nil)]) + r, same = all.map { $0.0 } == l.map { $0.0 }; l = all
        if same && w.toolbar?.delegate === self { for (k, o) in all { if let o = o, let v = views[k] { v.rootView = o.v } } } else { views = [:]; let t = NSToolbar(identifier: "swiftui\(all.count)"); t.delegate = self; t.displayMode = .iconOnly; w.toolbar = t; if w.toolbarStyle == .automatic { w.toolbarStyle = .unified } }
    }
}
struct Tooled: ViewModifier, PlainModifier { typealias Body = Never; let make: (Cx) -> [OneTool]
    func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] {
        let l = make(cx.down("tools"))
        // in a sheet they stand below
        if cx.env.dismiss_ != nil { let low = l.filter { ["confirm", "cancel", "destroy"].contains($0.at.k) }; if !low.isEmpty { let order = low.filter { $0.at.k == "destroy" }.map { $0.v } + [AnyView(Spacer())] + low.filter { $0.at.k == "cancel" }.map { $0.v } + low.filter { $0.at.k == "confirm" }.map { $0.v }
            let row = one(HStack(spacing: 8) { ForEach(0..<order.count, id: \.self) { order[$0] } }.padding(EdgeInsets(top: 8, leading: 20, bottom: 16, trailing: 20)), cx.down("row")); return [Stack(true, .center, 0, inner(cx) + [row])] } }
        let h = cx.host; if h.tools.isEmpty { h.after.append { [weak h] in guard let h = h, let w = h.view?.window, w.contentView === h.view || w.contentView?.subviews.contains(where: { $0 === h.view }) == true else { return }; let t = h.toolHand ?? ToolHand(); h.toolHand = t; t.set(h.tools, w) } }
        h.tools += l; return inner(cx) } }
extension View {
    public func toolbar<Content>(@ToolbarContentBuilder content: () -> Content) -> some View where Content: ToolbarContent { let c = content(); return modifier(Tooled { toolList(c, $0) }) }
    public func toolbar<Content>(@ViewBuilder content: () -> Content) -> some View where Content: View { let c = content(); return modifier(Tooled { cx in [OneTool(at: .automatic, id: "view\(ObjectIdentifier(cx.slot).hashValue)", v: AnyView(HStack(spacing: 6) { c }.modifier(Within(env: cx.env))))] }) }
    public func toolbar<Content>(id: String, @ToolbarContentBuilder content: () -> Content) -> some View where Content: CustomizableToolbarContent { let c = content(); return modifier(Tooled { toolList(c, $0) }) }
    public func toolbar(removing defaultItemKind: ToolbarDefaultItemKind?) -> some View { self }
    public func toolbar(_ visibility: Visibility, for bars: ToolbarPlacement...) -> some View { self }
    public func toolbarRole(_ role: ToolbarRole) -> some View { self }
    public func toolbarBackground(_ visibility: Visibility, for bars: ToolbarPlacement...) -> some View { self }
    public func toolbarBackground<S>(_ style: S, for bars: ToolbarPlacement...) -> some View where S: ShapeStyle { self }
    public func navigationSubtitle<S>(_ subtitle: S) -> some View where S: StringProtocol { modifier(Under(t: String(subtitle))) }
    public func navigationSubtitle(_ subtitleKey: LocalizedStringKey) -> some View { modifier(Under(t: subtitleKey.text(nil, nil))) }
    public func navigationSubtitle(_ subtitle: Text) -> some View { modifier(Under(t: subtitle.made(nil).string)) }
}
struct Under: ViewModifier, PlainModifier { typealias Body = Never; let t: String; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let h = cx.host, t = t; h.after.append { h.view?.window?.subtitle = t }; return inner(cx) } }

// MARK: - pages and columns

final class Navigator: ObservableObject { @Published var pages: [AnyView] = []; var makers: [ObjectIdentifier: (Any) -> AnyView] = [:], path: (push: (AnyHashable) -> Void, pop: () -> Void)?, aside: ((AnyView) -> Void)?
    func open(_ v: AnyView) { if let a = aside { a(v) } else { pages.append(v) } }
    func open(value x: AnyHashable) { if let p = path { p.push(x) } else { shown(x).map(open) } }
    func shown(_ x: AnyHashable) -> AnyView? { makers[ObjectIdentifier(type(of: x.base))]?(x.base) } }
enum KNav {}
extension EnvironmentValues { var nav: Navigator? { get { self[Key<KNav, Navigator?>.self] } set { self[Key<KNav, Navigator?>.self] = newValue } } }
public struct NavigationPath { var l: [AnyHashable] = []; public init() {}; public init<S>(_ elements: S) where S: Sequence, S.Element: Hashable { l = elements.map { AnyHashable($0) } }; public var count: Int { l.count }; public var isEmpty: Bool { l.isEmpty }; public mutating func append<V>(_ value: V) where V: Hashable { l.append(AnyHashable(value)) }; public mutating func removeLast(_ k: Int = 1) { l.removeLast(k) } }
public struct NavigationStack<Data, Root>: View where Root: View {
    let root: Root, read: (() -> [AnyHashable])?, write: (([AnyHashable]) -> Void)?
    @StateObject var nav = Navigator()
    init(r: Root, _ a: (() -> [AnyHashable])?, _ b: (([AnyHashable]) -> Void)?) { root = r; read = a; write = b }
    public var body: some View {
        if let r = read, let w = write { nav.path = ({ w(r() + [$0]) }, { var l = r(); if !l.isEmpty { l.removeLast() }; w(l) }) }; let l = read?() ?? [], n = nav, top: AnyView? = l.last.flatMap { n.shown($0) } ?? n.pages.last
        return VStack(spacing: 0) {
            ZStack(alignment: .topLeading) { root.opacity(top == nil ? 1 : 0).allowsHitTesting(top == nil).frame(maxWidth: .infinity, maxHeight: .infinity); if let t = top { t.frame(maxWidth: .infinity, maxHeight: .infinity) } }
        }.toolbar { ToolbarItem(placement: .navigation) { if top != nil { Button { if let p = n.path, !l.isEmpty { p.pop() } else { _ = n.pages.popLast() } } label: { Image(systemName: "chevron.left") } } } }.modifier(EnvChange { $0.nav = n })
    }
}
extension NavigationStack {
    public init(@ViewBuilder root: () -> Root) where Data == NavigationPath { self.init(r: root(), nil, nil) }
    public init(path: Binding<NavigationPath>, @ViewBuilder root: () -> Root) where Data == NavigationPath { self.init(r: root(), { path.wrappedValue.l }, { path.wrappedValue.l = $0 }) }
}
extension NavigationStack { public init(path: Binding<Data>, @ViewBuilder root: () -> Root) where Data: MutableCollection, Data: RandomAccessCollection, Data: RangeReplaceableCollection, Data.Element: Hashable { self.init(r: root(), { path.wrappedValue.map { AnyHashable($0) } }, { l in path.wrappedValue = Data(l.compactMap { $0.base as? Data.Element }) }) } }
public struct NavigationLink<Label, Destination>: View where Label: View, Destination: View {
    let label: Label, go: () -> AnyView?, value: AnyHashable?, on: Binding<Bool>?
    @Environment(\.nav) var nav
    public init(@ViewBuilder destination: @escaping () -> Destination, @ViewBuilder label: () -> Label) { self.label = label(); go = { AnyView(destination()) }; value = nil; on = nil }
    public init(destination: Destination, @ViewBuilder label: () -> Label) { self.label = label(); go = { AnyView(destination) }; value = nil; on = nil }
    public init(isActive: Binding<Bool>, @ViewBuilder destination: @escaping () -> Destination, @ViewBuilder label: () -> Label) { self.label = label(); go = { AnyView(destination()) }; value = nil; on = isActive }
    public var body: some View { let n = nav; return Button { on?.wrappedValue = true; if let v = value { n?.open(value: v) } else if let v = go() { n?.open(v) } } label: { HStack(spacing: 4) { label; if n?.aside == nil && n != nil { Spacer(minLength: 4); Image(systemName: "chevron.right").foregroundColor(.secondary) } } }.buttonStyle(.plain).modifier(Tagged(t: value)) }
}
struct Tagged: ViewModifier, PlainModifier { typealias Body = Never; let t: AnyHashable?; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { tagged(t, inner(cx)) } }
extension NavigationLink where Destination == Never {
    public init<P>(value: P?, @ViewBuilder label: () -> Label) where P: Hashable, P: Codable { self.init(any: value.map { AnyHashable($0) }, label()) }
    public init<P>(_ titleKey: LocalizedStringKey, value: P?) where Label == Text, P: Hashable, P: Codable { self.init(any: value.map { AnyHashable($0) }, Text(titleKey)) }
    public init<S, P>(_ title: S, value: P?) where Label == Text, S: StringProtocol, P: Hashable, P: Codable { self.init(any: value.map { AnyHashable($0) }, Text(title)) }
    init(any v: AnyHashable?, _ l: Label) { label = l; go = { nil }; value = v; on = nil }
    public init<P>(value: P?, @ViewBuilder label: () -> Label) where P: Hashable { self.label = label(); go = { nil }; self.value = value.map { AnyHashable($0) }; on = nil }
    public init<P>(_ titleKey: LocalizedStringKey, value: P?) where Label == Text, P: Hashable { self.init(value: value) { Text(titleKey) } }
    public init<S, P>(_ title: S, value: P?) where Label == Text, S: StringProtocol, P: Hashable { self.init(value: value) { Text(title) } }
}
extension NavigationLink where Label == Text {
    public init(_ titleKey: LocalizedStringKey, @ViewBuilder destination: @escaping () -> Destination) { self.init(destination: destination) { Text(titleKey) } }
    public init<S>(_ title: S, @ViewBuilder destination: @escaping () -> Destination) where S: StringProtocol { self.init(destination: destination) { Text(title) } }
    public init(_ titleKey: LocalizedStringKey, destination: Destination) { self.init(destination: destination) { Text(titleKey) } }
    public init<S>(_ title: S, destination: Destination) where S: StringProtocol { self.init(destination: destination) { Text(title) } }
}
struct Leads<D: Hashable>: ViewModifier, PlainModifier { typealias Body = Never; let f: (D) -> AnyView; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let f = f; cx.env.nav?.makers[ObjectIdentifier(D.self)] = { ($0 as? D).map(f) ?? AnyView(EmptyView()) }; return inner(cx) } }
struct LeadsOn: ViewModifier, PlainModifier { typealias Body = Never; let on: Binding<Bool>, v: () -> AnyView; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let s = cx.slot, n = cx.env.nav; if on.wrappedValue && s.kept["open"] == nil { s.kept["open"] = true; let v = v(); cx.host.after.append { n?.open(v) } } else if !on.wrappedValue { s.kept["open"] = nil }; return inner(cx) } }
extension View {
    public func navigationDestination<D, C>(for data: D.Type, @ViewBuilder destination: @escaping (D) -> C) -> some View where D: Hashable, C: View { modifier(Leads<D> { AnyView(destination($0)) }) }
    public func navigationDestination<V>(isPresented: Binding<Bool>, @ViewBuilder destination: () -> V) -> some View where V: View { let d = destination(); return modifier(LeadsOn(on: isPresented) { AnyView(d) }) }
    public func navigationSplitViewColumnWidth(_ width: CGFloat) -> some View { frame(width: width) }
    public func navigationSplitViewColumnWidth(min: CGFloat? = nil, ideal: CGFloat, max: CGFloat? = nil) -> some View { frame(minWidth: min, idealWidth: ideal, maxWidth: max).modifier(Ideal(w: ideal)) }
    public func navigationSplitViewStyle<S>(_ style: S) -> some View where S: NavigationSplitViewStyle { self }
    public func navigationViewStyle<S>(_ style: S) -> some View where S: NavigationViewStyle { self }
}
struct Ideal: ViewModifier, PlainModifier { typealias Body = Never; let w: CGFloat; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { cx.env.width?(w); return inner(cx) } }
enum KWidth {}
extension EnvironmentValues { var width: ((CGFloat) -> Void)? { get { self[Key<KWidth, ((CGFloat) -> Void)?>.self] } set { self[Key<KWidth, ((CGFloat) -> Void)?>.self] = newValue } } }
public struct NavigationSplitViewVisibility: Equatable, Codable { let k: Int; public static var detailOnly: Self { .init(k: 1) }; public static var doubleColumn: Self { .init(k: 2) }; public static var all: Self { .init(k: 3) }; public static var automatic: Self { .init(k: 0) } }
public struct NavigationSplitViewColumn: Hashable { let k: Int; public static var sidebar: Self { .init(k: 0) }; public static var content: Self { .init(k: 1) }; public static var detail: Self { .init(k: 2) } }
public protocol NavigationSplitViewStyle {}
public struct AutomaticNavigationSplitViewStyle: NavigationSplitViewStyle { public init() {} }; public struct BalancedNavigationSplitViewStyle: NavigationSplitViewStyle { public init() {} }; public struct ProminentDetailNavigationSplitViewStyle: NavigationSplitViewStyle { public init() {} }
extension NavigationSplitViewStyle where Self == AutomaticNavigationSplitViewStyle { public static var automatic: AutomaticNavigationSplitViewStyle { .init() } }
extension NavigationSplitViewStyle where Self == BalancedNavigationSplitViewStyle { public static var balanced: BalancedNavigationSplitViewStyle { .init() } }
extension NavigationSplitViewStyle where Self == ProminentDetailNavigationSplitViewStyle { public static var prominentDetail: ProminentDetailNavigationSplitViewStyle { .init() } }
public protocol NavigationViewStyle {}
public struct DefaultNavigationViewStyle: NavigationViewStyle { public init() {} }; public struct ColumnNavigationViewStyle: NavigationViewStyle {}
extension NavigationViewStyle where Self == DefaultNavigationViewStyle { public static var automatic: DefaultNavigationViewStyle { .init() } }
extension NavigationViewStyle where Self == ColumnNavigationViewStyle { public static var columns: ColumnNavigationViewStyle { .init() } }
struct Pane: View { var body: some View { Rectangle().fill(Color { .windowBackgroundColor }) } }
/// The line between two columns, which can be moved.
final class Edge2: NSView { var f: ((CGFloat) -> Void)?, from: CGFloat = 0; override func draw(_ r: NSRect) { NSColor.separatorColor.setFill(); NSRect(x: bounds.midX - 0.5, y: 0, width: 1, height: bounds.height).fill() }
    override func resetCursorRects() { addCursorRect(bounds, cursor: .resizeLeftRight) }
    override func mouseDown(with e: NSEvent) { from = e.locationInWindow.x }
    override func mouseDragged(with e: NSEvent) { f?(e.locationInWindow.x - from); from = e.locationInWindow.x } }
struct Mover: View, Plain { typealias Body = Never; var body: Never { fatalError() }; let f: (CGFloat) -> Void; func make(_ cx: Cx) -> [Item] { let v = cx.slot.keep("edge") { Edge2() }; v.f = f; return [Leaf(v) { a in CGSize(width: 7, height: a.h.map { $0 == .infinity ? 1e7 : $0 } ?? 10) }] }
    static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { .init(items: view.value.make(inputs.cx)) } }
public struct NavigationSplitView<Sidebar, Content, Detail>: View where Sidebar: View, Content: View, Detail: View {
    let a: Sidebar, b: Content?, c: Detail, see: Binding<NavigationSplitViewVisibility>?
    @State var w: CGFloat = 0
    @State var m: CGFloat = 240
    @State var hidden = false
    @State var picked: AnyView?
    @StateObject var nav = Navigator()
    init(_ a: Sidebar, _ b: Content?, _ c: Detail, _ s: Binding<NavigationSplitViewVisibility>?) { self.a = a; self.b = b; self.c = c; see = s }
    public var body: some View {
        let out = see.map { $0.wrappedValue.k == 1 } ?? hidden, n = nav, p = $picked, real = w > 0 ? w : 220, set = $w, first = w == 0; n.aside = { p.wrappedValue = $0 }
        return HStack(spacing: 0) {
            if !out { a.listStyle(.sidebar).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top).frame(width: real).background(Pane()).modifier(EnvChange { $0.nav = n; $0.width = { i in if first && i > 0 && i < 1000 { DispatchQueue.main.async { if set.wrappedValue == 0 { set.wrappedValue = i } } } } }); Mover { set.wrappedValue = min(max(real + $0, 120), 600) } }
            if let b = b { b.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top).frame(width: m).modifier(EnvChange { $0.nav = n }); Mover { m = min(max(m + $0, 120), 900) } }
            ZStack { if let v = picked { v } else { c } }.frame(maxWidth: .infinity, maxHeight: .infinity)
        }.toolbar { ToolbarItem(placement: .navigation) { Button { if let s = see { s.wrappedValue = out ? .all : .detailOnly } else { hidden.toggle() } } label: { Image(systemName: "sidebar.left") } } }
    }
}
extension NavigationSplitView {
    public init(@ViewBuilder sidebar: () -> Sidebar, @ViewBuilder content: () -> Content, @ViewBuilder detail: () -> Detail) { self.init(sidebar(), content(), detail(), nil) }
    public init(columnVisibility: Binding<NavigationSplitViewVisibility>, @ViewBuilder sidebar: () -> Sidebar, @ViewBuilder content: () -> Content, @ViewBuilder detail: () -> Detail) { self.init(sidebar(), content(), detail(), columnVisibility) }
    public init(@ViewBuilder sidebar: () -> Sidebar, @ViewBuilder detail: () -> Detail) where Content == EmptyView { self.init(sidebar(), nil, detail(), nil) }
    public init(columnVisibility: Binding<NavigationSplitViewVisibility>, @ViewBuilder sidebar: () -> Sidebar, @ViewBuilder detail: () -> Detail) where Content == EmptyView { self.init(sidebar(), nil, detail(), columnVisibility) }
}
public struct NavigationView<Content>: View where Content: View { let c: Content; public init(@ViewBuilder content: () -> Content) { c = content() }
    @State var picked: AnyView?
    @StateObject var nav = Navigator()
    public var body: some View { let p = $picked, n = nav; n.aside = { p.wrappedValue = $0 }; return Columns(c: c, picked: picked).modifier(EnvChange { $0.nav = n }) } }
struct Columns<C: View>: View, Plain { typealias Body = Never; var body: Never { fatalError() }; let c: C, picked: AnyView?
    func make(_ cx: Cx) -> [Item] { let l = build(c, cx.down("parts")); guard l.count > 1 || picked != nil else { return l }; let right = picked.map { one($0.frame(maxWidth: .infinity, maxHeight: .infinity), cx.down("picked")) } ?? l.last!; return [Stack(false, .center, 0, [Sized(l[0], 220)] + [one(Mover { _ in }, cx.down("edge"))] + (l.count > 2 && picked == nil ? [Sized(l[1], 240)] : []) + [Wide_(right)])] }
    static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { .init(items: view.value.make(inputs.cx)) } }
final class Sized: Around { let w: CGFloat; init(_ i: Item, _ w: CGFloat) { self.w = w; super.init(i) }; override func measure(_ a: Ask) -> CGSize { CGSize(width: w, height: a.h.map { $0 == .infinity ? 1e7 : $0 } ?? inner.size(Ask(w, a.h)).height) }; override func put(_ r: CGRect, _ c: Sheaf) { inner.put(r, c) } }
final class Wide_: Around { override func measure(_ a: Ask) -> CGSize { let s = inner.size(a); return CGSize(width: a.w.map { $0 == .infinity ? 1e7 : $0 } ?? s.width, height: a.h.map { $0 == .infinity ? 1e7 : $0 } ?? s.height) }; override func put(_ r: CGRect, _ c: Sheaf) { let s = inner.size(Ask(r.width, r.height)); inner.put(CGRect(x: r.midX - s.width / 2, y: r.midY - s.height / 2, width: s.width, height: s.height), c) } }
public struct VSplitView<Content>: View where Content: View { let content: Content; public init(@ViewBuilder content: () -> Content) { self.content = content() }; public var body: some View { VStack(spacing: 1) { content } } }

// MARK: - tabs

enum KTab {}
struct TabNamed: ViewModifier, PlainModifier { typealias Body = Never; let v: (Cx) -> Item; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let a = Around(single(inner(cx))); a.tabName = v(cx.down("tab")); return [a] } }
extension View { public func tabItem<V>(@ViewBuilder _ label: () -> V) -> some View where V: View { let l = label(); return modifier(TabNamed { one(l, $0) }) } }
public protocol TabViewStyle {}
public struct DefaultTabViewStyle: TabViewStyle { public init() {} }; public struct GroupedTabViewStyle: TabViewStyle { public init() {} }; public struct SidebarAdaptableTabViewStyle: TabViewStyle { public init() {} }
extension TabViewStyle where Self == DefaultTabViewStyle { public static var automatic: DefaultTabViewStyle { .init() } }
extension TabViewStyle where Self == GroupedTabViewStyle { public static var grouped: GroupedTabViewStyle { .init() } }
extension TabViewStyle where Self == SidebarAdaptableTabViewStyle { public static var sidebarAdaptable: SidebarAdaptableTabViewStyle { .init() } }
extension View { public func tabViewStyle<S>(_ style: S) -> some View where S: TabViewStyle { self } }
private func find(_ i: Item) -> Item? { if let t = i.tabName { return t }; if let a = i as? Around { return find(a.inner) }; return nil }
private func mark(_ i: Item) -> AnyHashable? { if let t = i.tag { return t }; if let a = i as? Around { return mark(a.inner) }; return nil }
public struct TabView<SelectionValue, Content>: View where SelectionValue: Hashable, Content: View {
    let sel: Binding<SelectionValue>?, c: Content
    @State var own = 0
    public init(selection: Binding<SelectionValue>?, @ViewBuilder content: () -> Content) { sel = selection; c = content() }
    public var body: some View { Tabs(sel: sel, own: $own, c: c) }
}
extension TabView where SelectionValue == Int { public init(@ViewBuilder content: () -> Content) { sel = nil; c = content() } }
struct Tabs<S: Hashable, C: View>: View, Plain { typealias Body = Never; var body: Never { fatalError() }; let sel: Binding<S>?, own: Binding<Int>, c: C
    static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { .init(items: view.value.make(inputs.cx)) }
    func make(_ cx: Cx) -> [Item] {
        let l = build(c, cx.down("pages")); if l.isEmpty { return [] }; let names = l.map { find($0) }; var at = own.wrappedValue; if let s = sel { at = l.firstIndex { mark($0) == AnyHashable(s.wrappedValue) } ?? 0 }; at = min(max(at, 0), l.count - 1)
        let b = cx.slot.keep("bar") { NSSegmentedControl() }, h = cx.slot.keep("hand") { Hand() }; b.segmentCount = l.count; for (i, n) in names.enumerated() { b.setLabel(n?.title ?? "", forSegment: i) }; b.selectedSegment = at; b.target = h; b.action = #selector(Hand.act(_:))
        let sel = sel, own = own; h.go = { s in guard let i = (s as? NSSegmentedControl)?.selectedSegment, l.indices.contains(i) else { return }; if let s = sel, let v = mark(l[i])?.base as? S { s.wrappedValue = v } else { own.wrappedValue = i } }
        let bar = Leaf(b) { _ in let n = b.intrinsicContentSize; return CGSize(width: n.width.rounded(.up), height: 24) }; let back = cx.slot.keep("page") { Fill() }; back.paint = { c, r in c.setFillColor(NSColor.labelColor.withAlphaComponent(0.035).cgColor); c.addPath(CGPath(roundedRect: r.insetBy(dx: 0.5, dy: 0.5), cornerWidth: 7, cornerHeight: 7, transform: nil)); c.fillPath() }
        return [Stack(true, .center, 0, [Padded(bar, EdgeInsets(top: 6, leading: 0, bottom: 4, trailing: 0)), Padded(Beside(Wide_(l[at]), Leaf(back) { CGSize(width: all($0.w), height: all($0.h)) }, .center, front: false), EdgeInsets(top: 0, leading: 8, bottom: 8, trailing: 8))])]
    }
}

// MARK: - grids

public struct GridItem { public enum Size { case fixed(CGFloat); case flexible(minimum: CGFloat = 10, maximum: CGFloat = .infinity); case adaptive(minimum: CGFloat, maximum: CGFloat = .infinity) }; public var size: Size, spacing: CGFloat?, alignment: Alignment?
    public init(_ size: Size = .flexible(), spacing: CGFloat? = nil, alignment: Alignment? = nil) { self.size = size; self.spacing = spacing; self.alignment = alignment } }
final class Cells: Item { let tracks: [GridItem], gap: CGFloat?, kids: [Item], down: Bool, al: CGFloat
    init(_ t: [GridItem], _ g: CGFloat?, _ k: [Item], _ d: Bool, _ a: CGFloat) { tracks = t; gap = g; kids = k; down = d; al = a }
    func widths(_ whole: CGFloat) -> [(CGFloat, CGFloat, CGFloat)] { var left = whole, flex = 0; for (i, t) in tracks.enumerated() { if i < tracks.count - 1 { left -= t.spacing ?? 8 }; if case .fixed(let w) = t.size { left -= w } else { flex += 1 } }; var x: CGFloat = 0, o: [(CGFloat, CGFloat, CGFloat)] = []
        for t in tracks { let g = t.spacing ?? 8; switch t.size { case .fixed(let w): o.append((x, w, 0)); x += w + g
            case .flexible(let a, let b): let w = min(max(left / CGFloat(max(flex, 1)), a), b); left -= w; flex -= 1; o.append((x, w, 0)); x += w + g
            case .adaptive(let a, let b): let room = max(left / CGFloat(max(flex, 1)), a), n = max(1, Int((room + g) / (a + g))), w = min((room - g * CGFloat(n - 1)) / CGFloat(n), b); left -= room; flex -= 1; for _ in 0..<n { o.append((x, w, 0)); x += w + g } } }; return o }
    func lay(_ a: Ask) -> ([CGRect], CGSize) { let whole = (down ? a.w : a.h).map { $0 == .infinity ? 2000 : $0 } ?? 400, c = widths(whole); if c.isEmpty { return ([], .zero) }; var l: [CGRect] = [], y: CGFloat = 0, i = 0
        while i < kids.count { let row = kids[i..<min(i + c.count, kids.count)], s = row.enumerated().map { n, k in k.size(down ? Ask(c[n].1, nil) : Ask(nil, c[n].1)) }, h = s.map { down ? $0.height : $0.width }.max() ?? 0
            for (n, z) in s.enumerated() { let x = c[n].0 + (c[n].1 - (down ? z.width : z.height)) * al, d = (h - (down ? z.height : z.width)) / 2; l.append(down ? CGRect(x: x, y: y + d, width: z.width, height: z.height) : CGRect(x: y + d, y: x, width: z.width, height: z.height)) }; y += h + (gap ?? 8); i += c.count }
        y = max(0, y - (gap ?? 8)); let w = c.last.map { $0.0 + $0.1 } ?? 0; return (l, down ? CGSize(width: w, height: y) : CGSize(width: y, height: w)) }
    override func measure(_ a: Ask) -> CGSize { lay(a).1 }
    override func put(_ r: CGRect, _ c: Sheaf) { for (k, q) in zip(kids, lay(Ask(r.width, r.height)).0) { k.put(q.offsetBy(dx: r.minX, dy: r.minY), c) } }
    override var flat: [Item] { kids.flatMap { $0.flat } }; override var deep: [Item] { kids.flatMap { $0.deep } } }
public struct LazyVGrid<Content>: View where Content: View { let t: [GridItem], a: HorizontalAlignment, g: CGFloat?, c: Content; public typealias Body = Never; public var body: Never { fatalError() }
    public init(columns: [GridItem], alignment: HorizontalAlignment = .center, spacing: CGFloat? = nil, pinnedViews: PinnedScrollableViews = .init(), @ViewBuilder content: () -> Content) { t = columns; a = alignment; g = spacing; c = content() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let v = view.value; return .init(items: [Cells(v.t, v.g, build(v.c, inputs.cx.down("cells")), true, v.a == .leading ? 0 : v.a == .trailing ? 1 : 0.5)]) } }
public struct LazyHGrid<Content>: View where Content: View { let t: [GridItem], g: CGFloat?, c: Content; public typealias Body = Never; public var body: Never { fatalError() }
    public init(rows: [GridItem], alignment: VerticalAlignment = .center, spacing: CGFloat? = nil, pinnedViews: PinnedScrollableViews = .init(), @ViewBuilder content: () -> Content) { t = rows; g = spacing; c = content() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let v = view.value; return .init(items: [Cells(v.t, v.g, build(v.c, inputs.cx.down("cells")), false, 0.5)]) } }
public struct LazyHStack<Content>: View where Content: View { let a: VerticalAlignment, g: CGFloat?, c: Content; public init(alignment: VerticalAlignment = .center, spacing: CGFloat? = nil, pinnedViews: PinnedScrollableViews = .init(), @ViewBuilder content: () -> Content) { a = alignment; g = spacing; c = content() }; public var body: some View { HStack(alignment: a, spacing: g) { c } } }
final class RowItem: Around { let cells: [Item]; init(_ l: [Item], _ i: Item) { cells = l; super.init(i) } }
@frozen public struct GridRow<Content>: View where Content: View { @usableFromInline var al: VerticalAlignment?; @usableFromInline var c: Content; public init(alignment: VerticalAlignment? = nil, @ViewBuilder content: () -> Content) { al = alignment; c = content() }; public typealias Body = Never; public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let l = build(view.value.c, inputs.cx.down("row")); return .init(items: [RowItem(l, Stack(false, .center, nil, l))]) } }
final class Sheet_: Item { let rows: [[Item]], lone: [Bool], al: Alignment, gx: CGFloat, gy: CGFloat; init(_ l: [Item], _ a: Alignment, _ x: CGFloat?, _ y: CGFloat?) { rows = l.map { ($0 as? RowItem)?.cells ?? [$0] }; lone = l.map { !($0 is RowItem) }; al = a; gx = x ?? 8; gy = y ?? 8 }
    func lay(_ a: Ask) -> ([[CGRect]], CGSize) { let n = zip(rows, lone).filter { !$0.1 }.map { $0.0.count }.max() ?? 0; var w = [CGFloat](repeating: 0, count: n), greedy = [Bool](repeating: false, count: n); for (r, o) in zip(rows, lone) where !o { for (i, k) in r.enumerated() { let s = k.size(Ask(nil, nil)).width; w[i] = max(w[i], min(s, 1e4)); if k.size(Ask(.infinity, nil)).width > 1e6 { greedy[i] = true } } }
        if let whole = a.w, whole < 1e6 { let used = w.reduce(0, +) + gx * CGFloat(max(n - 1, 0)), g = greedy.filter { $0 }.count; if used < whole && g > 0 { for i in 0..<n where greedy[i] { w[i] += (whole - used) / CGFloat(g) } } else if used > whole, let i = w.indices.max(by: { w[$0] < w[$1] }) { w[i] = max(20, w[i] - used + whole) } }
        let full = max(w.reduce(0, +) + gx * CGFloat(max(n - 1, 0)), 0); var y: CGFloat = 0, out: [[CGRect]] = []; let h = al.horizontal == .leading ? 0 : al.horizontal == .trailing ? 1 : 0.5
        for (r, o) in zip(rows, lone) { let s = r.enumerated().map { i, k in k.size(Ask(o ? full : w[i], nil)) }, tall = s.map { min($0.height, 1e5) }.max() ?? 0; var x: CGFloat = 0, l: [CGRect] = []; for (i, z) in s.enumerated() { let c = o ? full : w[i], zw = min(z.width, c); l.append(CGRect(x: x + (c - zw) * h, y: y + (tall - min(z.height, tall)) / 2, width: zw, height: min(z.height, tall))); x += c + gx }; out.append(l); y += tall + gy }
        return (out, CGSize(width: full, height: max(0, y - gy))) }
    override func measure(_ a: Ask) -> CGSize { lay(a).1 }
    override func put(_ r: CGRect, _ c: Sheaf) { for (k, q) in zip(rows, lay(Ask(r.width, nil)).0) { for (i, b) in zip(k, q) { i.put(b.offsetBy(dx: r.minX, dy: r.minY), c) } } }
    override var flat: [Item] { rows.flatMap { $0.flatMap { $0.flat } } } }
@frozen public struct GridLayout { public var alignment: Alignment; public var horizontalSpacing: CGFloat?; public var verticalSpacing: CGFloat?; public init(alignment: Alignment = .center, horizontalSpacing: CGFloat? = nil, verticalSpacing: CGFloat? = nil) { self.alignment = alignment; self.horizontalSpacing = horizontalSpacing; self.verticalSpacing = verticalSpacing } }
extension GridLayout: _VariadicView_Root {}
@frozen public struct Grid<Content>: View where Content: View {
    @usableFromInline var _tree: _VariadicView.Tree<GridLayout, Content>
    @inlinable public init(alignment: Alignment = .center, horizontalSpacing: CGFloat? = nil, verticalSpacing: CGFloat? = nil, @ViewBuilder content: () -> Content) { _tree = .init(root: GridLayout(alignment: alignment, horizontalSpacing: horizontalSpacing, verticalSpacing: verticalSpacing), content: content()) }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let t = view.value._tree; return .init(items: [Sheet_(build(t.content, inputs.cx.down("grid")), t.root.alignment, t.root.horizontalSpacing, t.root.verticalSpacing)]) }
}
@frozen public struct _GridUnsizedAxesModifier: ViewModifier { public var axes: Axis.Set; public typealias Body = Never; @inlinable public init(_ axes: Axis.Set) { self.axes = axes } }
extension _GridUnsizedAxesModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
extension View {
    @inlinable public func gridCellUnsizedAxes(_ axes: Axis.Set) -> some View { return modifier(_GridUnsizedAxesModifier(axes)) }
}

// MARK: - what is remembered between two starts

public class UserDefaultLocation<Value> { let key: String, store: UserDefaults, no: Value, from: (Any) -> Value?, to: (Value) -> Any?; init(_ k: String, _ s: UserDefaults?, _ n: Value, _ f: @escaping (Any) -> Value?, _ t: @escaping (Value) -> Any?) { key = k; store = s ?? .standard; no = n; from = f; to = t }
    var value: Value { get { store.object(forKey: key).flatMap(from) ?? no } set { if let v = to(newValue) { store.set(v, forKey: key) } else { store.removeObject(forKey: key) } } } }
@frozen @propertyWrapper public struct AppStorage<Value>: DynamicProperty, Held {
    @usableFromInline var location: UserDefaultLocation<Value>
    public var wrappedValue: Value { get { location.value } nonmutating set { location.value = newValue } }
    public var projectedValue: Binding<Value> { let l = location; return Binding(get: { l.value }, set: { l.value = $0 }) }
    init(l: UserDefaultLocation<Value>) { location = l }
    func hold(_ cx: Cx, _ at: Int) { let k = "defaults\(at)"; if cx.slot.kept[k] != nil { return }; let h = cx.host, store = location.store, key = location.key; var was = store.object(forKey: key) as? NSObject
        // only what was written under this name counts, not every other thing that the app remembers
        cx.slot.kept[k] = NotificationCenter.default.publisher(for: UserDefaults.didChangeNotification, object: store).sink { [weak h] _ in let look = { let n = store.object(forKey: key) as? NSObject; if n == was { return }; was = n; h?.invalidate("remembered \(key)") }; if Thread.isMainThread { look() } else { DispatchQueue.main.async(execute: look) } } }
}
extension AppStorage {
    public init(wrappedValue: Value, _ key: String, store: UserDefaults? = nil) where Value == Bool { self.init(l: .init(key, store, wrappedValue, { ($0 as? NSNumber)?.boolValue ?? ($0 as? NSString)?.boolValue }, { $0 })) }
    public init(wrappedValue: Value, _ key: String, store: UserDefaults? = nil) where Value == Int { self.init(l: .init(key, store, wrappedValue, { ($0 as? NSNumber)?.intValue ?? ($0 as? NSString)?.integerValue }, { $0 })) }
    public init(wrappedValue: Value, _ key: String, store: UserDefaults? = nil) where Value == Double { self.init(l: .init(key, store, wrappedValue, { ($0 as? NSNumber)?.doubleValue ?? ($0 as? NSString)?.doubleValue }, { $0 })) }
    public init(wrappedValue: Value, _ key: String, store: UserDefaults? = nil) where Value == String { self.init(l: .init(key, store, wrappedValue, { $0 as? String }, { $0 })) }
    public init(wrappedValue: Value, _ key: String, store: UserDefaults? = nil) where Value == URL { self.init(l: .init(key, store, wrappedValue, { ($0 as? String).flatMap { URL(string: $0) } }, { $0.absoluteString })) }
    public init(wrappedValue: Value, _ key: String, store: UserDefaults? = nil) where Value == Data { self.init(l: .init(key, store, wrappedValue, { $0 as? Data }, { $0 })) }
    public init(wrappedValue: Value, _ key: String, store: UserDefaults? = nil) where Value: RawRepresentable, Value.RawValue == Int { self.init(l: .init(key, store, wrappedValue, { ($0 as? NSNumber).flatMap { Value(rawValue: $0.intValue) } }, { $0.rawValue })) }
    public init(wrappedValue: Value, _ key: String, store: UserDefaults? = nil) where Value: RawRepresentable, Value.RawValue == String { self.init(l: .init(key, store, wrappedValue, { ($0 as? String).flatMap { Value(rawValue: $0) } }, { $0.rawValue })) }
}
extension AppStorage where Value: ExpressibleByNilLiteral {
    public init(_ key: String, store: UserDefaults? = nil) where Value == Bool? { self.init(l: .init(key, store, nil, { ($0 as? NSNumber)?.boolValue }, { $0 })) }
    public init(_ key: String, store: UserDefaults? = nil) where Value == Int? { self.init(l: .init(key, store, nil, { ($0 as? NSNumber)?.intValue }, { $0 })) }
    public init(_ key: String, store: UserDefaults? = nil) where Value == Double? { self.init(l: .init(key, store, nil, { ($0 as? NSNumber)?.doubleValue }, { $0 })) }
    public init(_ key: String, store: UserDefaults? = nil) where Value == String? { self.init(l: .init(key, store, nil, { $0 as? String }, { $0 })) }
    public init(_ key: String, store: UserDefaults? = nil) where Value == URL? { self.init(l: .init(key, store, nil, { ($0 as? String).flatMap { URL(string: $0) } }, { $0?.absoluteString })) }
    public init(_ key: String, store: UserDefaults? = nil) where Value == Data? { self.init(l: .init(key, store, nil, { $0 as? Data }, { $0 })) }
}
@frozen @propertyWrapper public struct SceneStorage<Value>: DynamicProperty, Held {
    @usableFromInline var _key: String
    @usableFromInline var _domain: String?
    @usableFromInline var _value: Value
    @usableFromInline var _location: AnyLocation<Value>?
    @usableFromInline var _box: UserDefaultLocation<Value>
    init(l: UserDefaultLocation<Value>) { _key = l.key; _value = l.value; _box = l }
    public var wrappedValue: Value { get { _box.value } nonmutating set { _box.value = newValue } }
    public var projectedValue: Binding<Value> { let l = _box; return Binding(get: { l.value }, set: { l.value = $0 }) }
    func hold(_ cx: Cx, _ at: Int) { AppStorage(l: _box).hold(cx, at) } }
extension SceneStorage {
    public init(wrappedValue: Value, _ key: String) where Value == Bool { self.init(l: .init("SwiftUI.scene.\(key)", nil, wrappedValue, { ($0 as? NSNumber)?.boolValue }, { $0 })) }
    public init(wrappedValue: Value, _ key: String) where Value == Int { self.init(l: .init("SwiftUI.scene.\(key)", nil, wrappedValue, { ($0 as? NSNumber)?.intValue }, { $0 })) }
    public init(wrappedValue: Value, _ key: String) where Value == Double { self.init(l: .init("SwiftUI.scene.\(key)", nil, wrappedValue, { ($0 as? NSNumber)?.doubleValue }, { $0 })) }
    public init(wrappedValue: Value, _ key: String) where Value == String { self.init(l: .init("SwiftUI.scene.\(key)", nil, wrappedValue, { $0 as? String }, { $0 })) }
    public init(wrappedValue: Value, _ key: String) where Value: RawRepresentable, Value.RawValue == String { self.init(l: .init("SwiftUI.scene.\(key)", nil, wrappedValue, { ($0 as? String).flatMap { Value(rawValue: $0) } }, { $0.rawValue })) }
}
@frozen @propertyWrapper public struct Namespace: DynamicProperty, Held { @frozen public struct ID: Hashable { @usableFromInline var id: Int }; @usableFromInline var id: Int = 0; @inlinable public init() {}; public var wrappedValue: Namespace.ID { .init(id: id) }; mutating func hold(_ cx: Cx, _ at: Int) { id = ObjectIdentifier(cx.slot).hashValue &+ at } }
@available(macOS 14, *) @dynamicMemberLookup @propertyWrapper public struct Bindable<Value> { public var wrappedValue: Value; init(_v: Value) { wrappedValue = _v }; public var projectedValue: Bindable<Value> { self } }
@available(macOS 14, *) extension Bindable where Value: AnyObject { public subscript<Subject>(dynamicMember keyPath: ReferenceWritableKeyPath<Value, Subject>) -> Binding<Subject> { let o = wrappedValue; return Binding(get: { o[keyPath: keyPath] }, set: { o[keyPath: keyPath] = $0 }) } }
@available(macOS 14, *) extension Bindable where Value: AnyObject, Value: Observation.Observable { public init(wrappedValue: Value) { self.init(_v: wrappedValue) }; public init(_ wrappedValue: Value) { self.init(_v: wrappedValue) }; public init(projectedValue: Bindable<Value>) { self = projectedValue } }
/// What is read while a page is made of an object that can be watched brings the page back when it changes.
func watching<T>(_ cx: Cx, _ f: () -> T) -> T { if #available(macOS 14, *) { let h = cx.host; return withObservationTracking(f) { [weak h] in DispatchQueue.main.async { h?.invalidate("observed") } } }; return f() }
@available(macOS 14, *) extension View { public func environment<T>(_ object: T?) -> some View where T: AnyObject, T: Observation.Observable { modifier(_EnvironmentKeyWritingModifier<T?>(keyPath: \EnvironmentValues[ObjectOf<T>()], value: object)) } }

// MARK: - movements

public struct _GestureInputs {}
public struct _GestureOutputs<Value> { let feel: Feeler }
/// What a movement does with the mouse. True when it has been recognised.
final class Feeler { var down: (CGPoint, Int, Date) -> Void = { _, _, _ in }, move: (CGPoint) -> Void = { _ in }, up: (CGPoint) -> Void = { _ in }; var kids: [Feeler] = [] ; init() {}
    init(_ l: [Feeler]) { kids = l; down = { a, b, c in l.forEach { $0.down(a, b, c) } }; move = { a in l.forEach { $0.move(a) } }; up = { a in l.forEach { $0.up(a) } } } }
public protocol Gesture<Value> { associatedtype Value; associatedtype Body: Gesture; var body: Self.Body { get }; static func _makeGesture(gesture: _GraphValue<Self>, inputs: _GestureInputs) -> _GestureOutputs<Self.Value> }
protocol Felt { associatedtype V; func feeler(_ changed: @escaping (V) -> Void, _ ended: @escaping (V) -> Void) -> Feeler }
func feels<G: Gesture>(_ g: G, _ c: @escaping (G.Value) -> Void, _ e: @escaping (G.Value) -> Void) -> Feeler { func open<F: Felt>(_ f: F) -> Feeler { f.feeler({ ($0 as? G.Value).map(c) }, { ($0 as? G.Value).map(e) }) }; if let f = g as? any Felt { return open(f) }; if G.Body.self == Never.self { return Feeler() }; return feels(g.body, { ($0 as? G.Value).map(c) }, { ($0 as? G.Value).map(e) }) }
extension Gesture { public static func _makeGesture(gesture: _GraphValue<Self>, inputs: _GestureInputs) -> _GestureOutputs<Self.Value> { .init(feel: feels(gesture.value, { _ in }, { _ in })) } }
extension Never: Gesture { public typealias Value = Never }
extension Gesture where Body == Never { public var body: Never { fatalError() } }
public struct TapGesture: Gesture, Felt { public typealias Value = Void; public typealias Body = Never; public var count: Int; public init(count: Int = 1) { self.count = count }
    func feeler(_ c: @escaping (Void) -> Void, _ e: @escaping (Void) -> Void) -> Feeler { let f = Feeler(); var n = 0, at = CGPoint.zero; f.down = { p, k, _ in n = k; at = p }; f.up = { p in if n == self.count && hypot(p.x - at.x, p.y - at.y) < 8 { e(()) } }; return f } }
public struct SpatialTapGesture: Gesture, Felt { public struct Value: Equatable { public var location: CGPoint }; public typealias Body = Never; public var count: Int; @_disfavoredOverload public init(count: Int = 1, coordinateSpace: CoordinateSpace = .local) { self.count = count }
    func feeler(_ c: @escaping (Value) -> Void, _ e: @escaping (Value) -> Void) -> Feeler { let f = Feeler(); var n = 0, at = CGPoint.zero; f.down = { p, k, _ in n = k; at = p }; f.up = { p in if n == self.count && hypot(p.x - at.x, p.y - at.y) < 8 { e(Value(location: p)) } }; return f } }
public enum CoordinateSpace: Equatable, Hashable { case global; case local; case named(AnyHashable) }
public protocol CoordinateSpaceProtocol { var coordinateSpace: CoordinateSpace { get } }
public struct LocalCoordinateSpace: CoordinateSpaceProtocol { public init() {}; public var coordinateSpace: CoordinateSpace { .local } }
public struct GlobalCoordinateSpace: CoordinateSpaceProtocol { public init() {}; public var coordinateSpace: CoordinateSpace { .global } }
public struct NamedCoordinateSpace: CoordinateSpaceProtocol, Equatable { let n: AnyHashable; public var coordinateSpace: CoordinateSpace { .named(n) } }
extension CoordinateSpaceProtocol where Self == LocalCoordinateSpace { public static var local: LocalCoordinateSpace { .init() } }
extension CoordinateSpaceProtocol where Self == GlobalCoordinateSpace { public static var global: GlobalCoordinateSpace { .init() } }
extension CoordinateSpaceProtocol where Self == NamedCoordinateSpace { public static func named(_ name: some Hashable) -> NamedCoordinateSpace { .init(n: AnyHashable(name)) } }
extension View { public func coordinateSpace(_ name: NamedCoordinateSpace) -> some View { modifier(_CoordinateSpaceModifier(name: name.n)) } }
extension DragGesture { public init(minimumDistance: CGFloat = 10, coordinateSpace: some CoordinateSpaceProtocol = .local) { self.init(minimumDistance: minimumDistance, coordinateSpace: coordinateSpace.coordinateSpace) } }
extension SpatialTapGesture { public init(count: Int = 1, coordinateSpace: some CoordinateSpaceProtocol = .local) { self.init(count: count, coordinateSpace: coordinateSpace.coordinateSpace) } }
public struct DragGesture: Gesture, Felt {
    public struct Value: Equatable { public var time: Date, location: CGPoint, startLocation: CGPoint; public var translation: CGSize { CGSize(width: location.x - startLocation.x, height: location.y - startLocation.y) }; public var predictedEndLocation: CGPoint { location }; public var predictedEndTranslation: CGSize { translation }; public var velocity: CGSize { .zero } }
    public var minimumDistance: CGFloat, coordinateSpace: CoordinateSpace; public typealias Body = Never
    @_disfavoredOverload public init(minimumDistance: CGFloat = 10, coordinateSpace: CoordinateSpace = .local) { self.minimumDistance = minimumDistance; self.coordinateSpace = coordinateSpace }
    func feeler(_ c: @escaping (Value) -> Void, _ e: @escaping (Value) -> Void) -> Feeler { let f = Feeler(); var at = CGPoint.zero, on = false; let v = { (p: CGPoint) in Value(time: Date(), location: p, startLocation: at) }; f.down = { p, _, _ in at = p; on = self.minimumDistance <= 0; if on { c(v(p)) } }; f.move = { p in if !on && hypot(p.x - at.x, p.y - at.y) >= self.minimumDistance { on = true }; if on { c(v(p)) } }; f.up = { p in if on { e(v(p)) }; on = false }; return f } }
public struct LongPressGesture: Gesture, Felt { public typealias Value = Bool; public typealias Body = Never; public var minimumDuration: Double, maximumDistance: CGFloat; public init(minimumDuration: Double = 0.5, maximumDistance: CGFloat = 10) { self.minimumDuration = minimumDuration; self.maximumDistance = maximumDistance }
    func feeler(_ c: @escaping (Bool) -> Void, _ e: @escaping (Bool) -> Void) -> Feeler { let f = Feeler(); var n = 0, at = CGPoint.zero; f.down = { p, _, _ in n += 1; at = p; let k = n; c(true); DispatchQueue.main.asyncAfter(deadline: .now() + self.minimumDuration) { if k == n { n += 1; e(true) } } }; f.move = { p in if hypot(p.x - at.x, p.y - at.y) > self.maximumDistance { n += 1 } }; f.up = { _ in n += 1 }; return f } }
public struct MagnificationGesture: Gesture, Felt { public typealias Value = CGFloat; public typealias Body = Never; public var minimumScaleDelta: CGFloat; public init(minimumScaleDelta: CGFloat = 0.01) { self.minimumScaleDelta = minimumScaleDelta }; func feeler(_ c: @escaping (CGFloat) -> Void, _ e: @escaping (CGFloat) -> Void) -> Feeler { Feeler() } }
public struct RotationGesture: Gesture, Felt { public typealias Value = Angle; public typealias Body = Never; public var minimumAngleDelta: Angle; public init(minimumAngleDelta: Angle = .degrees(1)) { self.minimumAngleDelta = minimumAngleDelta }; func feeler(_ c: @escaping (Angle) -> Void, _ e: @escaping (Angle) -> Void) -> Feeler { Feeler() } }
public struct _EndedGesture<Content>: Gesture, Felt where Content: Gesture { public typealias Value = Content.Value; public typealias Body = Never; let g: Content, f: (Content.Value) -> Void; func feeler(_ c: @escaping (Content.Value) -> Void, _ e: @escaping (Content.Value) -> Void) -> Feeler { let f = f; return feels(g, c) { f($0); e($0) } } }
public struct _ChangedGesture<Content>: Gesture, Felt where Content: Gesture, Content.Value: Equatable { public typealias Value = Content.Value; public typealias Body = Never; let g: Content, f: (Content.Value) -> Void; func feeler(_ c: @escaping (Content.Value) -> Void, _ e: @escaping (Content.Value) -> Void) -> Feeler { let f = f; return feels(g, { f($0); c($0) }, e) } }
@propertyWrapper @frozen public struct GestureState<Value>: DynamicProperty { @usableFromInline var state: State<Value>; @usableFromInline let reset: (Value, inout Transaction) -> Void; public init(wrappedValue: Value) { state = State(wrappedValue: wrappedValue); reset = { _, _ in } }; public init(initialValue: Value) { self.init(wrappedValue: initialValue) }; public var wrappedValue: Value { state.wrappedValue }; public var projectedValue: GestureState<Value> { self } }
@frozen public struct GestureStateGesture<Base, State>: Gesture, Felt where Base: Gesture { public typealias Value = Base.Value; public typealias Body = Never; public var base: Base; public var state: GestureState<State>; public var _body: (Base.Value, inout State, inout Transaction) -> Void
    func feeler(_ c: @escaping (Base.Value) -> Void, _ e: @escaping (Base.Value) -> Void) -> Feeler { let b = state.state.projectedValue, first = b.wrappedValue, f = _body; return feels(base, { v in var s = b.wrappedValue, t = Transaction(); f(v, &s, &t); b.wrappedValue = s; c(v) }, { v in b.wrappedValue = first; e(v) }) } }
@frozen public struct SimultaneousGesture<First, Second>: Gesture, Felt where First: Gesture, Second: Gesture { @frozen public struct Value { public var first: First.Value?; public var second: Second.Value? }; public typealias Body = Never; public var first: First, second: Second; public init(_ first: First, _ second: Second) { self.first = first; self.second = second }; func feeler(_ c: @escaping (Value) -> Void, _ e: @escaping (Value) -> Void) -> Feeler { Feeler([feels(first, { c(.init(first: $0, second: nil)) }, { e(.init(first: $0, second: nil)) }), feels(second, { c(.init(first: nil, second: $0)) }, { e(.init(first: nil, second: $0)) })]) } }
@frozen public struct ExclusiveGesture<First, Second>: Gesture, Felt where First: Gesture, Second: Gesture { @frozen public enum Value { case first(First.Value); case second(Second.Value) }; public typealias Body = Never; public var first: First, second: Second; public init(_ first: First, _ second: Second) { self.first = first; self.second = second }; func feeler(_ c: @escaping (Value) -> Void, _ e: @escaping (Value) -> Void) -> Feeler { Feeler([feels(first, { c(.first($0)) }, { e(.first($0)) }), feels(second, { c(.second($0)) }, { e(.second($0)) })]) } }
@usableFromInline final class AnyGestureBox<Value> { let f: (@escaping (Value) -> Void, @escaping (Value) -> Void) -> Feeler; init(_ f: @escaping (@escaping (Value) -> Void, @escaping (Value) -> Void) -> Feeler) { self.f = f } }
@frozen public struct AnyGesture<Value>: Gesture, Felt { public typealias Body = Never; @usableFromInline var storage: AnyGestureBox<Value>; var f: (@escaping (Value) -> Void, @escaping (Value) -> Void) -> Feeler { storage.f }; public init<T>(_ gesture: T) where Value == T.Value, T: Gesture { storage = AnyGestureBox { feels(gesture, $0, $1) } }; func feeler(_ c: @escaping (Value) -> Void, _ e: @escaping (Value) -> Void) -> Feeler { f(c, e) } }
extension Gesture {
    public func onEnded(_ action: @escaping (Self.Value) -> Void) -> _EndedGesture<Self> { .init(g: self, f: action) }
    public func updating<State>(_ state: GestureState<State>, body: @escaping (Self.Value, inout State, inout Transaction) -> Void) -> GestureStateGesture<Self, State> { .init(base: self, state: state, _body: body) }
    public func simultaneously<Other>(with other: Other) -> SimultaneousGesture<Self, Other> where Other: Gesture { .init(self, other) }
    public func exclusively<Other>(before other: Other) -> ExclusiveGesture<Self, Other> where Other: Gesture { .init(self, other) }
}
extension Gesture where Value: Equatable { public func onChanged(_ action: @escaping (Self.Value) -> Void) -> _ChangedGesture<Self> { .init(g: self, f: action) } }
@frozen public struct GestureMask: OptionSet { public let rawValue: UInt32; public init(rawValue: UInt32) { self.rawValue = rawValue }; public static let none = GestureMask([]), gesture = GestureMask(rawValue: 1), subviews = GestureMask(rawValue: 2), all = GestureMask(rawValue: 3) }
final class Touch: Box { override var solid: Bool { true }; var f: Feeler?, pass = true; private func at(_ e: NSEvent) -> CGPoint { convert(e.locationInWindow, from: nil) }
    override func mouseDown(with e: NSEvent) { f?.down(at(e), e.clickCount, Date()); if pass { super.mouseDown(with: e) } }
    override func mouseDragged(with e: NSEvent) { f?.move(at(e)) }
    override func mouseUp(with e: NSEvent) { f?.up(at(e)) } }
struct Touches: ViewModifier, PlainModifier { typealias Body = Never; let f: () -> Feeler; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let b = cx.slot.keep("touch") { Touch() }; if b.f == nil { b.f = f() } else { let n = f(), old = b.f!; old.kids = [n]; b.next = n }; return [Inside(single(inner(cx)), b) { _, _ in }] } }
extension Touch { var next: Feeler? { get { nil } set { if let n = newValue, NSEvent.pressedMouseButtons == 0 { f = n } } } }
extension View {
    public func gesture<T>(_ gesture: T, including mask: GestureMask = .all) -> some View where T: Gesture { modifier(Touches { feels(gesture, { _ in }, { _ in }) }) }
    public func highPriorityGesture<T>(_ gesture: T, including mask: GestureMask = .all) -> some View where T: Gesture { modifier(Touches { feels(gesture, { _ in }, { _ in }) }) }
    public func simultaneousGesture<T>(_ gesture: T, including mask: GestureMask = .all) -> some View where T: Gesture { modifier(Touches { feels(gesture, { _ in }, { _ in }) }) }
    public func onLongPressGesture(minimumDuration: Double = 0.5, maximumDistance: CGFloat = 10, perform action: @escaping () -> Void, onPressingChanged: ((Bool) -> Void)?) -> some View { gesture(LongPressGesture(minimumDuration: minimumDuration, maximumDistance: maximumDistance).onEnded { _ in action() }) }
}

// MARK: - work, looking for words, files, and the rest

struct Works: ViewModifier, PlainModifier { typealias Body = Never; let p: TaskPriority, key: AnyHashable?, f: () async -> Void
    func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let l = inner(cx), s = cx.slot, f = f, p = p; if let was = s.kept["task"] as? (AnyHashable?, Task<Void, Never>) { if was.0 == key { return l }; was.1.cancel() }; let t = Task(priority: p) { @MainActor in await f() }; s.kept["task"] = (key, t); s.gone = [{ t.cancel() }]; return l } }
@frozen public struct _TaskModifier: ViewModifier { public var action: @Sendable () async -> Void; public var priority: TaskPriority; public init(priority: TaskPriority, action: @escaping @Sendable () async -> Void) { self.priority = priority; self.action = action }; public func body(content: Content) -> some View { content.modifier(Works(p: priority, key: nil, f: action)) } }
public struct _TaskModifier2: ViewModifier { let p: TaskPriority, f: () async -> Void
    @available(macOS 15, *) public init(name: String, executorPreference: (any TaskExecutor)?, priority: TaskPriority, action: __owned @escaping @isolated(any) () async -> Void) { p = priority; f = { await action() } }
    public func body(content: Content) -> some View { content.modifier(Works(p: p, key: nil, f: f)) } }
@frozen public struct _TaskValueModifier<Value>: ViewModifier where Value: Equatable { @usableFromInline var f: @Sendable () async -> Void; @usableFromInline var p: TaskPriority; @usableFromInline var v: Value; public init(value: Value, priority: TaskPriority, action: @escaping @Sendable () async -> Void) { v = value; p = priority; f = action }; public func body(content: Content) -> some View { content.modifier(Works(p: p, key: (v as? AnyHashable) ?? AnyHashable(String(describing: v)), f: f)) } }
public struct _TaskValueModifier2<Value>: ViewModifier where Value: Equatable { let v: Value, p: TaskPriority, f: () async -> Void
    @available(macOS 15, *) public init(id: Value, name: String, executorPreference: (any TaskExecutor)?, priority: TaskPriority, action: __owned @escaping @isolated(any) () async -> Void) { v = id; p = priority; f = { await action() } }
    public func body(content: Content) -> some View { content.modifier(Works(p: p, key: (v as? AnyHashable) ?? AnyHashable(String(describing: v)), f: f)) } }
@frozen public struct StrokeBorderShapeView<Content, Style, Background>: View where Content: InsettableShape, Style: ShapeStyle, Background: View {
    @usableFromInline var view: ModifiedContent<_ShapeView<_StrokedShape<Content.InsetShape>, Style>, _BackgroundModifier<Background>>
    public init(shape: Content, style: Style, strokeStyle: StrokeStyle, isAntialiased: Bool, background: Background) { view = .init(content: _ShapeView(shape: _StrokedShape(shape: shape.inset(by: strokeStyle.lineWidth * 0.5), style: strokeStyle), style: style, fillStyle: FillStyle(antialiased: isAntialiased)), modifier: _BackgroundModifier(background: background)) }
    public typealias Body = Never; public var body: Never { fatalError() }
    public static func _makeView(view v: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { .init(items: build(v.value.view, inputs.cx.down("line"))) } }
struct AnyChange<V: Equatable>: ViewModifier, PlainModifier { typealias Body = Never; let v: V, first: Bool, f: (V, V) -> Void
    func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let l = inner(cx), was = cx.slot.kept["was"] as? V, v = v, f = f; cx.slot.kept["was"] = v; if let w = was { if w != v { cx.host.after.append { f(w, v) } } } else if first { cx.host.after.append { f(v, v) } }; return l } }
@frozen public struct _AllowsHitTestingModifier: ViewModifier { public var allowsHitTesting: Bool; public typealias Body = Never; @inlinable public init(allowsHitTesting: Bool) { self.allowsHitTesting = allowsHitTesting } }
final class Deaf: Box { var hears = true; override func hitTest(_ p: NSPoint) -> NSView? { hears ? super.hitTest(p) : nil } }
extension _AllowsHitTestingModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { if allowsHitTesting && cx.slot.kept["deaf"] == nil { return inner(cx) }; let b = cx.slot.keep("deaf") { Deaf() }; b.hears = allowsHitTesting; return [Inside(single(inner(cx)), b) { _, _ in }] } }
@frozen public struct _HiddenModifier: ViewModifier { public typealias Body = Never; @inlinable public init() {} }
extension _HiddenModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { [Gone(single(inner(cx)))] } }
final class Gone: Around { override func put(_ r: CGRect, _ c: Sheaf) {} }
public struct ZIndexTraitKey: _ViewTraitKey { public static var defaultValue: Double { 0 } }
@frozen public struct _PositionLayout: ViewModifier { public var position: CGPoint; public typealias Body = Never; @inlinable public init(position: CGPoint) { self.position = position } }
final class Put: Around { let p: CGPoint; init(_ i: Item, _ p: CGPoint) { self.p = p; super.init(i) }; override func measure(_ a: Ask) -> CGSize { let s = inner.size(a); return CGSize(width: a.w.map { $0 == .infinity ? 1e7 : $0 } ?? s.width, height: a.h.map { $0 == .infinity ? 1e7 : $0 } ?? s.height) }; override func put(_ r: CGRect, _ c: Sheaf) { let s = inner.size(Ask(r.width, r.height)); inner.put(CGRect(x: r.minX + p.x - s.width / 2, y: r.minY + p.y - s.height / 2, width: s.width, height: s.height), c) } }
extension _PositionLayout: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { [Put(single(inner(cx)), position)] } }
@frozen public struct _MaskAlignmentEffect<Mask>: ViewModifier where Mask: View { public var alignment: Alignment; public var mask: Mask; public typealias Body = Never; @inlinable public init(alignment: Alignment, mask: Mask) { self.alignment = alignment; self.mask = mask } }
extension _MaskAlignmentEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _MaskEffect<Mask>: ViewModifier where Mask: View { public var mask: Mask; public typealias Body = Never; @inlinable public init(mask: Mask) { self.mask = mask } }
extension _MaskEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _BrightnessEffect: ViewModifier { public var amount: Double; public typealias Body = Never; @inlinable public init(amount: Double) { self.amount = amount } }
extension _BrightnessEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@frozen public struct _SaturationEffect: ViewModifier { public var amount: Double; public typealias Body = Never; @inlinable public init(amount: Double) { self.amount = amount } }
extension _SaturationEffect: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
@usableFromInline class AnyTransitionBox { let k: Int; init(_ k: Int) { self.k = k } }
@frozen public struct AnyTransition { @usableFromInline let box: AnyTransitionBox; var k: Int { box.k }; init(k: Int) { box = AnyTransitionBox(k) }; public static let opacity = AnyTransition(k: 0), slide = AnyTransition(k: 1), scale = AnyTransition(k: 2), identity = AnyTransition(k: 3); public static func move(edge: Edge) -> AnyTransition { .slide }; public static func scale(scale: CGFloat, anchor: UnitPoint = .center) -> AnyTransition { .init(k: 2) }; public static func asymmetric(insertion: AnyTransition, removal: AnyTransition) -> AnyTransition { insertion }; public static func offset(_ offset: CGSize) -> AnyTransition { .slide }; public static func push(from edge: Edge) -> AnyTransition { .slide }; public func combined(with other: AnyTransition) -> AnyTransition { self }; public func animation(_ animation: Animation?) -> AnyTransition { self } }
public struct TransitionTraitKey: _ViewTraitKey { public static var defaultValue: AnyTransition { .opacity } }
public struct ListItemTint { enum K { case fixed(Color), preferred(Color), monochrome }; let k: K; public static func fixed(_ tint: Color) -> ListItemTint { .init(k: .fixed(tint)) }; public static func preferred(_ tint: Color) -> ListItemTint { .init(k: .preferred(tint)) }; public static let monochrome = ListItemTint(k: .monochrome) }
extension View { public func listItemTint(_ tint: Color?) -> some View { _trait(ListItemTintTraitKey.self, tint.map { .fixed($0) }) } }
public struct ListItemTintTraitKey: _ViewTraitKey { public static var defaultValue: ListItemTint? { nil } }
public struct ScrollBounceBehavior { public static var automatic: Self { .init() }; public static var always: Self { .init() }; public static var basedOnSize: Self { .init() }; public static var never: Self { .init() } }
@frozen public enum VerticalEdge: Int8, CaseIterable, Codable { case top, bottom; @frozen public struct Set: OptionSet { public let rawValue: Int8; public init(rawValue: Int8) { self.rawValue = rawValue }; public static let top = Set(rawValue: 1), bottom = Set(rawValue: 2), all = Set(rawValue: 3); public init(_ e: VerticalEdge) { self.init(rawValue: 1 << e.rawValue) } } }
@frozen public enum HorizontalEdge: Int8, CaseIterable, Codable { case leading, trailing; @frozen public struct Set: OptionSet { public let rawValue: Int8; public init(rawValue: Int8) { self.rawValue = rawValue }; public static let leading = Set(rawValue: 1), trailing = Set(rawValue: 2), all = Set(rawValue: 3) } }
extension View { public func popoverCore<Content>(isPresented: Binding<Bool>, attachmentAnchor: PopoverAttachmentAnchor, arrowEdges: Edge.Set?, isDetachable: Bool, @ViewBuilder content: @escaping () -> Content) -> some View where Content: View { let e: Edge = arrowEdges == .leading ? .leading : arrowEdges == .trailing ? .trailing : arrowEdges == .bottom ? .bottom : .top; return popover(isPresented: isPresented, attachmentAnchor: attachmentAnchor, arrowEdge: e, content: content) } }
public enum PopoverAttachmentAnchor { case rect(Anchor<CGRect>.Source); case point(UnitPoint) }
@usableFromInline class AnchorBoxBase<T> {}
final class AnchorAt<T>: AnchorBoxBase<T> { let k: UnitPoint?; init(_ k: UnitPoint?) { self.k = k } }
@frozen public struct Anchor<Value> { @usableFromInline class Held_ {}; @usableFromInline var box: Held_; init() { box = Held_() }; @frozen public struct Source { @usableFromInline var box: AnchorBoxBase<Value>; init(k: UnitPoint?) { box = AnchorAt<Value>(k) }; var k: UnitPoint? { (box as? AnchorAt<Value>)?.k } } }
extension Anchor.Source where Value == CGRect { public static var bounds: Anchor<CGRect>.Source { .init(k: nil) }; public static func rect(_ r: CGRect) -> Anchor<CGRect>.Source { .init(k: nil) } }
extension Anchor.Source where Value == CGPoint { public static func unitPoint(_ p: UnitPoint) -> Anchor<CGPoint>.Source { .init(k: p) }; public static var topLeading: Anchor<CGPoint>.Source { .init(k: .topLeading) }; public static var center: Anchor<CGPoint>.Source { .init(k: .center) }; public static var top: Anchor<CGPoint>.Source { .init(k: .top) }; public static var bottom: Anchor<CGPoint>.Source { .init(k: .bottom) }; public static var leading: Anchor<CGPoint>.Source { .init(k: .leading) }; public static var trailing: Anchor<CGPoint>.Source { .init(k: .trailing) } }
final class Bubble: NSObject, NSPopoverDelegate { var off: () -> Void = {}; func popoverDidClose(_ n: Notification) { off() } }
struct Pops: ViewModifier, PlainModifier { typealias Body = Never; let on: () -> Bool, off: () -> Void, edge: Edge, make: () -> AnyView
    func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] {
        let b = cx.slot.keep("anchor") { Box() }, s = cx.slot; var e = cx.env; e.dismiss_ = nil; e.closes = off; let root = AnyView(make().modifier(Within(env: e))), old = s.kept["pop"] as? NSPopover, off = off, edge = edge
        if on() { if let p = old { (p.contentViewController as? NSHostingController<AnyView>)?.rootView = root } else { let p = NSPopover(), h = cx.slot.keep("bubble") { Bubble() }; h.off = { s.kept["pop"] = nil; off() }; p.delegate = h; p.behavior = .transient; p.contentViewController = NSHostingController(rootView: root); s.kept["pop"] = p; cx.host.after.append { DispatchQueue.main.async { if b.window != nil { p.show(relativeTo: b.bounds, of: b, preferredEdge: edge == .top ? .maxY : edge == .bottom ? .minY : edge == .leading ? .minX : .maxX) } } } } }
        else if let p = old { s.kept["pop"] = nil; cx.host.after.append { p.close() } }
        return [Inside(single(inner(cx)), b) { _, _ in }] } }
struct Finds: ViewModifier { @Binding var text: String; let hint: String; func body(content: Content) -> some View { content.toolbar { ToolbarItem(placement: .primaryAction) { TextField(hint, text: $text).textFieldStyle(.roundedBorder).frame(width: 180) } } } }
struct Picks: ViewModifier, PlainModifier { typealias Body = Never; let on: Binding<Bool>, run: (NSWindow?) -> Void; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let s = cx.slot, on = on, run = run, h = cx.host; if on.wrappedValue { if s.kept["asking"] == nil { s.kept["asking"] = true; h.after.append { DispatchQueue.main.async { on.wrappedValue = false; run(h.view?.window) } } } } else { s.kept["asking"] = nil }; return inner(cx) } }
public struct SearchFieldPlacement { public static let automatic = SearchFieldPlacement(), toolbar = SearchFieldPlacement(), sidebar = SearchFieldPlacement() }
extension View {
    public func task(priority: TaskPriority = .userInitiated, _ action: @escaping @Sendable () async -> Void) -> some View { modifier(_TaskModifier(priority: priority, action: action)) }
    public func task<T>(id value: T, priority: TaskPriority = .userInitiated, _ action: @escaping @Sendable () async -> Void) -> some View where T: Equatable { modifier(_TaskValueModifier(value: value, priority: priority, action: action)) }
    public func onChange<V>(of value: V, initial: Bool = false, _ action: @escaping (_ oldValue: V, _ newValue: V) -> Void) -> some View where V: Equatable { modifier(AnyChange(v: value, first: initial, f: action)) }
    public func onChange<V>(of value: V, initial: Bool = false, _ action: @escaping () -> Void) -> some View where V: Equatable { modifier(AnyChange(v: value, first: initial) { _, _ in action() }) }
    @inlinable public func allowsHitTesting(_ enabled: Bool) -> some View { return modifier(_AllowsHitTestingModifier(allowsHitTesting: enabled)) }
    @inlinable public func hidden() -> some View { return modifier(_HiddenModifier()) }
    @inlinable public func zIndex(_ value: Double) -> some View { return _trait(ZIndexTraitKey.self, value) }
    @inlinable public func position(_ position: CGPoint) -> some View { return modifier(_PositionLayout(position: position)) }
    @inlinable public func position(x: CGFloat = 0, y: CGFloat = 0) -> some View { return position(CGPoint(x: x, y: y)) }
    @inlinable public func mask<Mask>(alignment: Alignment = .center, @ViewBuilder _ mask: () -> Mask) -> some View where Mask: View { return modifier(_MaskAlignmentEffect(alignment: alignment, mask: mask())) }
    @inlinable public func mask<Mask>(_ mask: Mask) -> some View where Mask: View { return modifier(_MaskEffect(mask: mask)) }
    @inlinable public func brightness(_ amount: Double) -> some View { return modifier(_BrightnessEffect(amount: amount)) }
    @inlinable public func saturation(_ amount: Double) -> some View { return modifier(_SaturationEffect(amount: amount)) }
    @inlinable public func transition(_ t: AnyTransition) -> some View { return _trait(TransitionTraitKey.self, t) }
    @inlinable public func border<S>(_ content: S, width: CGFloat = 1) -> some View where S: ShapeStyle { return overlay(Rectangle().inset(by: width * 0.5).stroke(style: StrokeStyle(lineWidth: width)).fill(content)) }
    public func listItemTint(_ tint: ListItemTint?) -> some View { _trait(ListItemTintTraitKey.self, tint) }
    public func listRowSeparator(_ visibility: Visibility, edges: VerticalEdge.Set = .all) -> some View { self }
    public func scrollBounceBehavior(_ behavior: ScrollBounceBehavior, axes: Axis.Set = [.vertical]) -> some View { self }
    public func scrollContentBackground(_ visibility: Visibility) -> some View { self }
    public func scrollIndicators(_ visibility: ScrollIndicatorVisibility, axes: Axis.Set = [.vertical, .horizontal]) -> some View { self }
    public func scrollDisabled(_ disabled: Bool) -> some View { environment(\.isScrollEnabled, !disabled) }
    public func badge(_ count: Int) -> some View { modifier(Badge(t: count == 0 ? nil : "\(count)")) }
    public func badge(_ label: Text?) -> some View { modifier(Badge(t: label?.made(nil).string)) }
    public func badge<S>(_ label: S?) -> some View where S: StringProtocol { modifier(Badge(t: label.map { String($0) })) }
    public func disableAutocorrection(_ disable: Bool?) -> some View { self }
    public func autocorrectionDisabled(_ disable: Bool = true) -> some View { self }
    public func interactiveDismissDisabled(_ isDisabled: Bool = true) -> some View { self }
    public func searchable(text: Binding<String>, placement: SearchFieldPlacement = .automatic, prompt: Text? = nil) -> some View { modifier(Finds(text: text, hint: prompt?.made(nil).string ?? "Search")) }
    public func searchable(text: Binding<String>, placement: SearchFieldPlacement = .automatic, prompt: LocalizedStringKey) -> some View { modifier(Finds(text: text, hint: prompt.text(nil, nil))) }
    public func searchable<S>(text: Binding<String>, placement: SearchFieldPlacement = .automatic, prompt: S) -> some View where S: StringProtocol { modifier(Finds(text: text, hint: String(prompt))) }
    public func popover<Content>(isPresented: Binding<Bool>, attachmentAnchor: PopoverAttachmentAnchor = .rect(.bounds), arrowEdge: Edge = .top, @ViewBuilder content: @escaping () -> Content) -> some View where Content: View { modifier(Pops(on: { isPresented.wrappedValue }, off: { isPresented.wrappedValue = false }, edge: arrowEdge) { AnyView(content()) }) }
    public func popover<Item, Content>(item: Binding<Item?>, attachmentAnchor: PopoverAttachmentAnchor = .rect(.bounds), arrowEdge: Edge = .top, @ViewBuilder content: @escaping (Item) -> Content) -> some View where Item: Identifiable, Content: View { modifier(Pops(on: { item.wrappedValue != nil }, off: { item.wrappedValue = nil }, edge: arrowEdge) { item.wrappedValue.map { AnyView(content($0)) } ?? AnyView(EmptyView()) }) }
    public func fileImporter(isPresented: Binding<Bool>, allowedContentTypes: [UTType], allowsMultipleSelection: Bool, onCompletion: @escaping (_ result: Result<[URL], Error>) -> Void) -> some View { modifier(Picks(on: isPresented) { w in let p = NSOpenPanel(); p.allowedContentTypes = allowedContentTypes; p.allowsMultipleSelection = allowsMultipleSelection; p.canChooseDirectories = allowedContentTypes.contains(.folder) || allowedContentTypes.contains(.directory); if p.runModal() == .OK { onCompletion(.success(p.urls)) } }) }
    public func fileImporter(isPresented: Binding<Bool>, allowedContentTypes: [UTType], onCompletion: @escaping (_ result: Result<URL, Error>) -> Void) -> some View { fileImporter(isPresented: isPresented, allowedContentTypes: allowedContentTypes, allowsMultipleSelection: false) { r in switch r { case .success(let l): if let u = l.first { onCompletion(.success(u)) }; case .failure(let e): onCompletion(.failure(e)) } } }
    public func fileDialogDefaultDirectory(_ defaultDirectory: URL?) -> some View { self }
    public func accessibilityElement(children: AccessibilityChildBehavior = .ignore) -> some View { self }
    public func monospacedDigit() -> some View { self }
    public func monospaced(_ isActive: Bool = true) -> some View { self }
    public func contentTransition(_ transition: ContentTransition) -> some View { environment(\.contentTransition, transition) }
    public func symbolVariant(_ variant: SymbolVariants) -> some View { self }
    public func menuStyle<S>(_ style: S) -> some View where S: MenuStyle { let plain = style is BorderlessButtonMenuStyle; return modifier(EnvChange { e in if plain { e.buttonLook = .borderless } }) }
    public func toggleStyle<S>(_ style: S) -> some View where S: ToggleStyle { let k = style is SwitchToggleStyle ? 1 : style is ButtonToggleStyle ? 2 : 0, own = !(style is SwitchToggleStyle || style is ButtonToggleStyle || style is DefaultToggleStyle || style is CheckboxToggleStyle); return modifier(EnvChange { $0.switches = k; $0.ownToggle = own ? ToggleBox { on, l in AnyView(style.makeBody(configuration: .init(label: .init(m: l), isOn: on))) } : nil }) }
    public func presentationDetents(_ detents: Set<PresentationDetent>) -> some View { self }
    public func defaultFocus<V>(_ binding: FocusState<V>.Binding, _ value: V) -> some View where V: Hashable { self }
    public func inspector<V>(isPresented: Binding<Bool>, @ViewBuilder content: () -> V) -> some View where V: View { let c = content(); return HStack(spacing: 0) { self.frame(maxWidth: .infinity, maxHeight: .infinity); if isPresented.wrappedValue { Mover { _ in }; c.frame(width: 260).frame(maxHeight: .infinity) } } }
}
enum KSwitch {}
extension EnvironmentValues { var switches: Int { get { self[Key<KSwitch, Int?>.self] ?? 0 } set { self[Key<KSwitch, Int?>.self] = newValue } } }
struct Badge: ViewModifier { let t: String?; func body(content: Content) -> some View { HStack(spacing: 6) { content; if let t = t { Spacer(minLength: 4); Text(verbatim: t).font(.caption).foregroundColor(.secondary) } } } }
public struct AccessibilityChildBehavior: Hashable { let k: Int; public static let ignore = Self(k: 0), contain = Self(k: 1), combine = Self(k: 2) }
public struct ScrollIndicatorVisibility: Equatable { let k: Int; public static var automatic: Self { .init(k: 0) }; public static var visible: Self { .init(k: 1) }; public static var hidden: Self { .init(k: 2) }; public static var never: Self { .init(k: 3) } }
public struct ContentTransition: Equatable { let k: Int; public static let identity = Self(k: 0), opacity = Self(k: 1), interpolate = Self(k: 2); public static func numericText(countsDown: Bool = false) -> Self { .init(k: 3) } }
@frozen public struct MatchedGeometryProperties: OptionSet { public let rawValue: UInt32; public init(rawValue: UInt32) { self.rawValue = rawValue }; public static let position = Self(rawValue: 1), size = Self(rawValue: 2), frame = Self(rawValue: 3) }
public struct KeyPress { public enum Result { case handled, ignored }; public let phase: Phases; public let key: KeyEquivalent; public let characters: String; public let modifiers: EventModifiers; public struct Phases: OptionSet { public let rawValue: Int; public init(rawValue: Int) { self.rawValue = rawValue }; public static let down = Phases(rawValue: 1), `repeat` = Phases(rawValue: 2), up = Phases(rawValue: 4), all = Phases(rawValue: 7) } }
public struct SymbolRenderingMode { enum K { case a, b }; let k = K.a; public static let monochrome = Self(), multicolor = Self(), hierarchical = Self(), palette = Self() }
public struct SymbolVariants: Hashable { let k: Int; public static let none = Self(k: 0), circle = Self(k: 1), square = Self(k: 2), fill = Self(k: 3), slash = Self(k: 4); public var fill: Self { .init(k: k | 8) }; public var circle: Self { .init(k: k | 16) }; public var square: Self { .init(k: k | 32) }; public var slash: Self { .init(k: k | 64) }; public var rectangle: Self { .init(k: k | 128) } }
public struct PresentationDetent: Hashable { let k: Int; public static let medium = Self(k: 0), large = Self(k: 1) }
public protocol MenuStyle {}
public struct DefaultMenuStyle: MenuStyle { public init() {} }; public struct BorderlessButtonMenuStyle: MenuStyle { public init() {} }; public struct ButtonMenuStyle: MenuStyle { public init() {} }
extension MenuStyle where Self == DefaultMenuStyle { public static var automatic: DefaultMenuStyle { .init() } }
extension MenuStyle where Self == BorderlessButtonMenuStyle { public static var borderlessButton: BorderlessButtonMenuStyle { .init() } }
extension MenuStyle where Self == ButtonMenuStyle { public static var button: ButtonMenuStyle { .init() } }
public struct ToggleStyleConfiguration { public struct Label: View { let m: AnyView; public var body: some View { m } }; public let label: ToggleStyleConfiguration.Label; @Binding public var isOn: Bool; public var isMixed: Bool { false } }
public protocol ToggleStyle { associatedtype Body: View; @ViewBuilder func makeBody(configuration: Self.Configuration) -> Self.Body; typealias Configuration = ToggleStyleConfiguration }
public struct DefaultToggleStyle: ToggleStyle { public init() {}; public func makeBody(configuration: Configuration) -> some View { Toggle(isOn: configuration.$isOn) { configuration.label } } }
public struct SwitchToggleStyle: ToggleStyle { public init() {}; public init(tint: Color) {}; public func makeBody(configuration: Configuration) -> some View { Toggle(isOn: configuration.$isOn) { configuration.label } } }
public struct CheckboxToggleStyle: ToggleStyle { public init() {}; public func makeBody(configuration: Configuration) -> some View { Toggle(isOn: configuration.$isOn) { configuration.label } } }
public struct ButtonToggleStyle: ToggleStyle { public init() {}; public func makeBody(configuration: Configuration) -> some View { Toggle(isOn: configuration.$isOn) { configuration.label } } }
final class ToggleBox { let make: (Binding<Bool>, AnyView) -> AnyView; init(_ m: @escaping (Binding<Bool>, AnyView) -> AnyView) { make = m } }
enum KToggles {}
extension EnvironmentValues { var ownToggle: ToggleBox? { get { self[Key<KToggles, ToggleBox?>.self] } set { self[Key<KToggles, ToggleBox?>.self] = newValue } } }
extension ToggleStyle where Self == DefaultToggleStyle { public static var automatic: DefaultToggleStyle { .init() } }
extension ToggleStyle where Self == SwitchToggleStyle { public static var `switch`: SwitchToggleStyle { .init() } }
extension ToggleStyle where Self == CheckboxToggleStyle { public static var checkbox: CheckboxToggleStyle { .init() } }
extension ToggleStyle where Self == ButtonToggleStyle { public static var button: ButtonToggleStyle { .init() } }
public struct LabeledContent<Label, Content> { let l: Label, c: Content }
extension LabeledContent: View where Label: View, Content: View { public init(@ViewBuilder content: () -> Content, @ViewBuilder label: () -> Label) { l = label(); c = content() }; public var body: some View { HStack { l; Spacer(minLength: 8); c.foregroundColor(.secondary) } } }
extension LabeledContent where Label == Text, Content: View { public init(_ titleKey: LocalizedStringKey, @ViewBuilder content: () -> Content) { self.init(content: content) { Text(titleKey) } }; public init<S>(_ title: S, @ViewBuilder content: () -> Content) where S: StringProtocol { self.init(content: content) { Text(title) } } }
extension LabeledContent where Label == Text, Content == Text { public init<S>(_ titleKey: LocalizedStringKey, value: S) where S: StringProtocol { self.init(titleKey) { Text(value) } }; public init<S1, S2>(_ title: S1, value: S2) where S1: StringProtocol, S2: StringProtocol { self.init(title) { Text(value) } } }
public struct ContentUnavailableView<Label, Description, Actions>: View where Label: View, Description: View, Actions: View { let l: Label, d: Description, a: Actions; public init(@ViewBuilder label: () -> Label, @ViewBuilder description: () -> Description = { EmptyView() }, @ViewBuilder actions: () -> Actions = { EmptyView() }) { l = label(); d = description(); a = actions() }
    public var body: some View { VStack(spacing: 8) { l.font(.title2); d.font(.body).foregroundColor(.secondary).multilineTextAlignment(.center); a }.padding().frame(maxWidth: .infinity, maxHeight: .infinity) } }
extension ContentUnavailableView where Label == SwiftUJ.Label<Text, Image>, Description == Text?, Actions == EmptyView {
    public init(_ title: LocalizedStringKey, systemImage name: String, description: Text? = nil) { self.init { SwiftUJ.Label(title, systemImage: name) } description: { description } actions: { EmptyView() } }
    public init<S>(_ title: S, systemImage name: String, description: Text? = nil) where S: StringProtocol { self.init { SwiftUJ.Label(title, systemImage: name) } description: { description } actions: { EmptyView() } } }
@frozen public struct _SizeFittingRoot: _VariadicView_UnaryViewRoot { @usableFromInline var axes: Axis.Set; @inlinable init(axes: Axis.Set) { self.axes = axes }; public typealias Body = Never
    public static func _makeView(root: _GraphValue<Self>, inputs: _ViewInputs, body: (_Graph, _ViewInputs) -> _ViewListOutputs) -> _ViewOutputs { .init(items: [First(body(_Graph(), _ViewInputs(cx: inputs.cx.down("fits"))).items)]) } }
@frozen public struct ViewThatFits<Content>: View where Content: View { @usableFromInline var _tree: _VariadicView.Tree<_SizeFittingRoot, Content>; @inlinable public init(in axes: Axis.Set = [.horizontal, .vertical], @ViewBuilder content: () -> Content) { _tree = .init(_SizeFittingRoot(axes: axes)) { content() } }; public typealias Body = Never; public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { .init(items: build(view.value._tree, inputs.cx)) } }
final class First: Item { let l: [Item]; init(_ l: [Item]) { self.l = l }; func best(_ a: Ask) -> Item? { l.first { let s = $0.size(Ask(nil, nil)); return s.width <= (a.w ?? .infinity) + 0.5 && s.height <= (a.h ?? .infinity) + 0.5 } ?? l.last }; override func measure(_ a: Ask) -> CGSize { best(a)?.size(a) ?? .zero }; override func put(_ r: CGRect, _ c: Sheaf) { best(Ask(r.width, r.height))?.put(r, c) } }
public struct HelpLink: View { let f: () -> Void; public init(action: @escaping () -> Void) { f = action }; public init(destination: URL) { f = { NSWorkspace.shared.open(destination) } }; public var body: some View { Button(action: f) { Text(verbatim: "?") } } }
public enum AsyncImagePhase { case empty; case success(Image); case failure(Error); public var image: Image? { if case .success(let i) = self { return i }; return nil }; public var error: Error? { if case .failure(let e) = self { return e }; return nil } }
public struct AsyncImage<Content>: View where Content: View { let u: URL?, f: (AsyncImagePhase) -> Content; @State var p = AsyncImagePhase.empty
    public init(url: URL?, scale: CGFloat = 1, transaction: Transaction = Transaction(), @ViewBuilder content: @escaping (AsyncImagePhase) -> Content) { u = url; f = content }
    public init<I, P>(url: URL?, scale: CGFloat = 1, @ViewBuilder content: @escaping (Image) -> I, @ViewBuilder placeholder: @escaping () -> P) where Content == _ConditionalContent<I, P>, I: View, P: View { u = url; f = { x in if let i = x.image { return ViewBuilder.buildEither(first: content(i)) }; return ViewBuilder.buildEither(second: placeholder()) } }
    public var body: some View { let p = $p, u = u; return f(p.wrappedValue).onAppear { guard let u = u else { return }; URLSession.shared.dataTask(with: u) { d, _, e in DispatchQueue.main.async { if let i = d.flatMap({ NSImage(data: $0) }) { p.wrappedValue = .success(Image(nsImage: i)) } else { p.wrappedValue = .failure(e ?? URLError(.cannotDecodeContentData)) } } }.resume() } } }
extension AsyncImage where Content == Image { public init(url: URL?, scale: CGFloat = 1) { self.init(url: url, scale: scale) { $0.image ?? Image(nsImage: NSImage()) } } }
public struct Material: ShapeStyle { let k: Double; public static let ultraThin = Self(k: 0.8), thin = Self(k: 0.86), regular = Self(k: 0.91), thick = Self(k: 0.95), ultraThick = Self(k: 0.98), bar = Self(k: 0.96); public func _apply(to shape: inout _ShapeStyle_Shape) { Color { [k] in NSColor.windowBackgroundColor.withAlphaComponent(CGFloat(k)) }._apply(to: &shape) } }
extension ShapeStyle where Self == Material { public static var ultraThinMaterial: Material { .ultraThin }; public static var thinMaterial: Material { .thin }; public static var regularMaterial: Material { .regular }; public static var thickMaterial: Material { .thick }; public static var ultraThickMaterial: Material { .ultraThick }; public static var bar: Material { .bar } }
extension Color { public static let cyan = Color { .systemTeal }, mint = Color { NSColor(srgbRed: 0, green: 0.78, blue: 0.75, alpha: 1) }, teal = Color { .systemTeal }, brown = Color { .systemBrown }, indigo = Color { .systemIndigo } }
extension MutableCollection { public mutating func move(fromOffsets source: IndexSet, toOffset destination: Int) { let l = Array(self), a = source.filter { $0 < l.count }; let gone = Set(a), put = a.map { l[$0] }; var o: [Element] = []; for i in 0...l.count { if i == destination { o += put }; if i < l.count && !gone.contains(i) { o.append(l[i]) } }; for (i, x) in zip(indices, o) { self[i] = x } } }
extension RangeReplaceableCollection { public mutating func remove(atOffsets offsets: IndexSet) { var n = 0, l: [Element] = []; for x in self { if !offsets.contains(n) { l.append(x) }; n += 1 }; self = Self(l) } }
extension Text { public enum Case: Equatable { case uppercase, lowercase } }
public protocol InsettableShape: Shape { associatedtype InsetShape: InsettableShape; func inset(by amount: CGFloat) -> Self.InsetShape }
extension Rectangle: InsettableShape { @frozen public struct _Inset: InsettableShape { public var amount: CGFloat; @inlinable public init(amount: CGFloat) { self.amount = amount }; public func path(in r: CGRect) -> Path { Path(r.insetBy(dx: amount, dy: amount)) }; public typealias AnimatableData = EmptyAnimatableData; @inlinable public func inset(by a: CGFloat) -> Rectangle._Inset { .init(amount: amount + a) } }; @inlinable public func inset(by amount: CGFloat) -> some InsettableShape { return _Inset(amount: amount) } }
extension RoundedRectangle: InsettableShape { @frozen public struct _Inset: InsettableShape { public var base: RoundedRectangle; public var amount: CGFloat; @inlinable public init(base: RoundedRectangle, amount: CGFloat) { (self.base, self.amount) = (base, amount) }; public func path(in r: CGRect) -> Path { RoundedRectangle(cornerRadius: max(0, base.cornerSize.width - amount)).path(in: r.insetBy(dx: amount, dy: amount)) }; public typealias AnimatableData = EmptyAnimatableData; @inlinable public func inset(by a: CGFloat) -> RoundedRectangle._Inset { .init(base: base, amount: amount + a) } }; @inlinable public func inset(by amount: CGFloat) -> some InsettableShape { return _Inset(base: self, amount: amount) } }
extension Circle: InsettableShape { @frozen public struct _Inset: InsettableShape { public var amount: CGFloat; @inlinable public init(amount: CGFloat) { self.amount = amount }; public func path(in r: CGRect) -> Path { Circle().path(in: r.insetBy(dx: amount, dy: amount)) }; public typealias AnimatableData = EmptyAnimatableData; @inlinable public func inset(by a: CGFloat) -> Circle._Inset { .init(amount: amount + a) } }; @inlinable public func inset(by amount: CGFloat) -> some InsettableShape { return _Inset(amount: amount) } }
extension Ellipse: InsettableShape { @frozen public struct _Inset: InsettableShape { public var amount: CGFloat; @inlinable public init(amount: CGFloat) { self.amount = amount }; public func path(in r: CGRect) -> Path { Path(ellipseIn: r.insetBy(dx: amount, dy: amount)) }; public typealias AnimatableData = EmptyAnimatableData; @inlinable public func inset(by a: CGFloat) -> Ellipse._Inset { .init(amount: amount + a) } }; @inlinable public func inset(by amount: CGFloat) -> some InsettableShape { return _Inset(amount: amount) } }
extension Capsule: InsettableShape { @frozen public struct _Inset: InsettableShape { public var amount: CGFloat; @inlinable public init(amount: CGFloat) { self.amount = amount }; public func path(in r: CGRect) -> Path { Capsule().path(in: r.insetBy(dx: amount, dy: amount)) }; public typealias AnimatableData = EmptyAnimatableData; @inlinable public func inset(by a: CGFloat) -> Capsule._Inset { .init(amount: amount + a) } }; @inlinable public func inset(by amount: CGFloat) -> some InsettableShape { return _Inset(amount: amount) } }
extension InsettableShape {
    @inlinable public func strokeBorder<S>(_ content: S, style: StrokeStyle, antialiased: Bool = true) -> some View where S: ShapeStyle { return inset(by: style.lineWidth * 0.5).stroke(style: style).fill(content, style: FillStyle(antialiased: antialiased)) }
    @inlinable public func strokeBorder<S>(_ content: S, lineWidth: CGFloat = 1, antialiased: Bool = true) -> some View where S: ShapeStyle { return strokeBorder(content, style: StrokeStyle(lineWidth: lineWidth), antialiased: antialiased) }
}
