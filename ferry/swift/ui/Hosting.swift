import AppKit

// MARK: - SwiftUI inside AppKit

public struct NSHostingSizingOptions: OptionSet { public let rawValue: Int; public init(rawValue: Int) { self.rawValue = rawValue }; public static let minSize = Self(rawValue: 1), intrinsicContentSize = Self(rawValue: 2), maxSize = Self(rawValue: 4), preferredContentSize = Self(rawValue: 8), standardBounds: Self = [.minSize, .intrinsicContentSize, .maxSize] }
open class NSHostingView<Content>: NSView where Content: View {
    public var rootView: Content { didSet { host?.invalidate("root view set") } }
    var host: Host!
    public required init(rootView: Content) {
        self.rootView = rootView; super.init(frame: .zero); set()
        let s = host.fitting(); if s.width > 0 && s.height > 0 { setFrameSize(s) }
    }
    public required dynamic init?(coder: NSCoder) { fatalError("init(coder:) needs a root view") }
    public init?(coder: NSCoder, rootView: Content) { self.rootView = rootView; super.init(coder: coder); set() }
    private func set() {
        host = Host { [weak self] in self.map { AnyView($0.rootView) } ?? AnyView(EmptyView()) }; host.view = self
        host.changed = { [weak self] in guard let s = self else { return }; s.invalidateIntrinsicContentSize(); s.resized?() }
        setContentHuggingPriority(.defaultLow, for: .horizontal)
    }
    var resized: (() -> Void)?
    open var sizingOptions: NSHostingSizingOptions = .standardBounds
    open override var isFlipped: Bool { true }
    open override func layout() { super.layout(); host.place() }
    open override func setFrameSize(_ n: NSSize) { let was = frame.size; super.setFrameSize(n); if was != n && host != nil { host.place() } }
    open override var intrinsicContentSize: NSSize { let s = host.fitting(); return NSSize(width: s.width >= 1e6 ? NSView.noIntrinsicMetric : s.width, height: s.height >= 1e6 ? NSView.noIntrinsicMetric : s.height) }
    open override var fittingSize: NSSize { host.fitting() }
    open override func viewDidMoveToWindow() { super.viewDidMoveToWindow(); if window != nil { host.invalidate() } }
}
open class NSHostingController<Content>: NSViewController where Content: View {
    private var root: Content
    public var rootView: Content { get { root } set { root = newValue; (viewIfThere)?.rootView = newValue } }
    private var viewIfThere: NSHostingView<Content>?
    public init(rootView: Content) { root = rootView; super.init(nibName: nil, bundle: nil); make() }
    public init?(coder: NSCoder, rootView: Content) { root = rootView; super.init(coder: coder); make() }
    public required dynamic init?(coder: NSCoder) { fatalError("init(coder:) needs a root view") }
    private func make() { let v = NSHostingView(rootView: root); viewIfThere = v; view = v; preferredContentSize = v.host.fitting(); v.resized = { [weak self, weak v] in if let v = v { self?.preferredContentSize = v.host.fitting() } } }
    open override func loadView() { make() }
    open var sizingOptions: NSHostingSizingOptions = .preferredContentSize
    public func sizeThatFits(in size: CGSize) -> CGSize { viewIfThere?.host.fitting(Ask(size)) ?? .zero }
}

// MARK: - AppKit inside SwiftUI

public enum _IdentifiedViewTree { case empty }
public struct _PlatformViewRepresentableLayoutOptions: OptionSet { public let rawValue: Int; public init(rawValue: Int) { self.rawValue = rawValue } }
public struct _LayoutTraits {}
public struct _ProposedSize {}
@frozen public struct ProposedViewSize: Equatable { public var width: CGFloat?; public var height: CGFloat?; public init(width: CGFloat?, height: CGFloat?) { self.width = width; self.height = height }; public init(_ size: CGSize) { width = size.width; height = size.height }; public func replacingUnspecifiedDimensions(by size: CGSize = CGSize(width: 10, height: 10)) -> CGSize { CGSize(width: width ?? size.width, height: height ?? size.height) }; public static let zero = ProposedViewSize(width: 0, height: 0), infinity = ProposedViewSize(width: .infinity, height: .infinity), unspecified = ProposedViewSize(width: nil, height: nil) }
public struct NSViewRepresentableContext<View> where View: NSViewRepresentable { public let coordinator: View.Coordinator; public var environment: EnvironmentValues; public var transaction: Transaction { Transaction() } }
public protocol NSViewRepresentable: View where Body == Never {
    associatedtype NSViewType: NSView
    func makeNSView(context: Context) -> NSViewType
    func updateNSView(_ nsView: NSViewType, context: Context)
    static func dismantleNSView(_ nsView: NSViewType, coordinator: Coordinator)
    associatedtype Coordinator = Void
    func makeCoordinator() -> Coordinator
    func _identifiedViewTree(in nsView: NSViewType) -> _IdentifiedViewTree
    static var _invalidatesSizeOnConstraintChanges: Bool { get }
    static func _layoutOptions(_ provider: NSViewType) -> _PlatformViewRepresentableLayoutOptions
    static func _modifyBridgedViewInputs(_ inputs: inout _ViewInputs)
    func sizeThatFits(_ proposal: ProposedViewSize, nsView: NSViewType, context: Context) -> CGSize?
    func _overrideSizeThatFits(_ size: inout CGSize, in proposedSize: _ProposedSize, nsView: NSViewType)
    func _overrideLayoutTraits(_ layoutTraits: inout _LayoutTraits, for nsView: NSViewType)
    typealias Context = NSViewRepresentableContext<Self>
}
extension NSViewRepresentable where Coordinator == Void { public func makeCoordinator() -> Coordinator { () } }
private func fits(_ v: NSView, _ a: Ask) -> CGSize {
    let i = v.intrinsicContentSize, none = NSView.noIntrinsicMetric, f = v.fittingSize
    func one(_ i: CGFloat, _ f: CGFloat, _ a: CGFloat?, _ rigid: Bool) -> CGFloat { let b = i != none ? i : f; if i != none && rigid { return i }; return a.map { $0 == .infinity ? 1e7 : max($0, 0) } ?? max(b, 10) }
    return CGSize(width: one(i.width, f.width, a.w, v.contentHuggingPriority(for: .horizontal).rawValue > 250), height: one(i.height, f.height, a.h, v.contentHuggingPriority(for: .vertical).rawValue >= 250))
}
extension NSViewRepresentable {
    public var body: Never { fatalError() }
    public static func dismantleNSView(_ nsView: NSViewType, coordinator: Coordinator) {}
    public func _identifiedViewTree(in nsView: NSViewType) -> _IdentifiedViewTree { .empty }
    public static var _invalidatesSizeOnConstraintChanges: Bool { true }
    public static func _layoutOptions(_ provider: NSViewType) -> _PlatformViewRepresentableLayoutOptions { [] }
    public static func _modifyBridgedViewInputs(_ inputs: inout _ViewInputs) {}
    public static func _makeViewList(view: _GraphValue<Self>, inputs: _ViewListInputs) -> _ViewListOutputs { _ViewListOutputs(items: _makeView(view: view, inputs: _ViewInputs(cx: inputs.cx)).items) }
    public func sizeThatFits(_ proposal: ProposedViewSize, nsView: NSViewType, context: Context) -> CGSize? { nil }
    public func _overrideSizeThatFits(_ size: inout CGSize, in proposedSize: _ProposedSize, nsView: NSViewType) {}
    public func _overrideLayoutTraits(_ layoutTraits: inout _LayoutTraits, for nsView: NSViewType) {}
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        var r = view.value; let cx = inputs.cx; cx.slot.become(Self.self); attach(&r, cx); let me = r
        let c = NSViewRepresentableContext<Self>(coordinator: cx.slot.keep("coordinator") { me.makeCoordinator() }, environment: cx.env), v = cx.slot.keep("view") { me.makeNSView(context: c) }
        cx.slot.gone = [{ Self.dismantleNSView(v, coordinator: c.coordinator) }]; r.updateNSView(v, context: c)
        return _ViewOutputs(items: [Leaf(v) { a in me.sizeThatFits(ProposedViewSize(width: a.w, height: a.h), nsView: v, context: c) ?? fits(v, a) }])
    }
}
public struct NSViewControllerRepresentableContext<ViewController> where ViewController: NSViewControllerRepresentable { public let coordinator: ViewController.Coordinator; public var environment: EnvironmentValues; public var transaction: Transaction { Transaction() } }
public protocol NSViewControllerRepresentable: View where Body == Never {
    associatedtype NSViewControllerType: NSViewController
    func makeNSViewController(context: Context) -> NSViewControllerType
    func updateNSViewController(_ nsViewController: NSViewControllerType, context: Context)
    static func dismantleNSViewController(_ nsViewController: NSViewControllerType, coordinator: Coordinator)
    associatedtype Coordinator = Void
    func makeCoordinator() -> Coordinator
    func _identifiedViewTree(in nsViewController: NSViewControllerType) -> _IdentifiedViewTree
    func sizeThatFits(_ proposal: ProposedViewSize, nsViewController: NSViewControllerType, context: Context) -> CGSize?
    static func _layoutOptions(_ provider: NSViewControllerType) -> _PlatformViewRepresentableLayoutOptions
    static var _invalidatesSizeOnConstraintChanges: Bool { get }
    typealias Context = NSViewControllerRepresentableContext<Self>
}
extension NSViewControllerRepresentable where Coordinator == Void { public func makeCoordinator() -> Coordinator { () } }
extension NSViewControllerRepresentable {
    public var body: Never { fatalError() }
    public static func dismantleNSViewController(_ nsViewController: NSViewControllerType, coordinator: Coordinator) {}
    public func _identifiedViewTree(in nsViewController: NSViewControllerType) -> _IdentifiedViewTree { .empty }
    public func sizeThatFits(_ proposal: ProposedViewSize, nsViewController: NSViewControllerType, context: Context) -> CGSize? { nil }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        var r = view.value; let cx = inputs.cx; cx.slot.become(Self.self); attach(&r, cx); let me = r
        let c = NSViewControllerRepresentableContext<Self>(coordinator: cx.slot.keep("coordinator") { me.makeCoordinator() }, environment: cx.env), v = cx.slot.keep("controller") { me.makeNSViewController(context: c) }
        cx.slot.gone = [{ Self.dismantleNSViewController(v, coordinator: c.coordinator) }]; r.updateNSViewController(v, context: c)
        return _ViewOutputs(items: [Leaf(v.view) { a in me.sizeThatFits(ProposedViewSize(width: a.w, height: a.h), nsViewController: v, context: c) ?? fits(v.view, a) }])
    }
}
