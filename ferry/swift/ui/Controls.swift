import AppKit
import Combine

final class Hand: NSObject, NSTextFieldDelegate {
    var go: (Any?) -> Void = { _ in }, typed: (String) -> Void = { _ in }, focus: (Bool) -> Void = { _ in }
    @objc func act(_ s: Any?) { go(s) }
    func controlTextDidChange(_ n: Notification) { if let f = n.object as? NSTextField { typed(f.stringValue) } }
    func controlTextDidBeginEditing(_ n: Notification) { focus(true) }
    func controlTextDidEndEditing(_ n: Notification) { focus(false) }
}
private func size(_ c: NSControl, _ e: EnvironmentValues) { c.controlSize = [.mini: .mini, .small: .small, .regular: .regular, .large: .regular][e.controlSize]!; c.isEnabled = e.isEnabled; if e.controlSize != .regular, e.controlSize != .large, !(c is NSTextField) { c.font = .systemFont(ofSize: e.controlSize == .mini ? 9 : 11) } }
/// How high controls are on macOS 26, measured from outside: regular, small, mini.
private func high(_ e: EnvironmentValues, _ r: CGFloat, _ s: CGFloat, _ m: CGFloat) -> CGFloat { e.controlSize == .mini ? m : e.controlSize == .small ? s : r }
private func pushed(_ b: NSButton, _ e: EnvironmentValues) -> CGSize { let f = b.font ?? .systemFont(ofSize: 13); var w = b.title.isEmpty ? 0 : (b.title as NSString).size(withAttributes: [.font: f]).width; if let p = b.image { w += p.size.width + (b.title.isEmpty ? 0 : 4) }; return CGSize(width: (w + high(e, 24, 20, 17)).rounded(.up), height: high(e, 24, 20, 13)) }
private func natural(_ v: NSView) -> CGSize { let i = v.intrinsicContentSize; let f = i.width > 0 && i.height > 0 ? i : v.fittingSize; return CGSize(width: f.width.rounded(.up), height: f.height.rounded(.up)) }
/// Something to press that is not a button of AppKit's.
final class Tap: Box { override var solid: Bool { true };
    var hand: (() -> Void)?, times = 1, on = true, dim: ((Bool) -> Void)?, keys: ((UInt16) -> Bool)?
    override var acceptsFirstResponder: Bool { keys != nil }
    override func keyDown(with e: NSEvent) { if keys?(e.keyCode) != true { super.keyDown(with: e) } }
    override func mouseDown(with e: NSEvent) { guard on, hand != nil else { super.mouseDown(with: e); return }; dim?(true) }
    override func mouseUp(with e: NSEvent) { guard on, let h = hand else { super.mouseUp(with: e); return }; dim?(false); if bounds.contains(convert(e.locationInWindow, from: nil)) && e.clickCount >= times { if keys != nil { window?.makeFirstResponder(self) }; h() } }
    override func acceptsFirstMouse(for e: NSEvent?) -> Bool { true }
}

// MARK: - buttons

enum ButtonLook { case bordered, prominent, plain, link, borderless }
public struct ButtonRole: Equatable { let n: Int; public static let destructive = ButtonRole(n: 1), cancel = ButtonRole(n: 2) }
public struct PrimitiveButtonStyleConfiguration { public struct Label: View { let m: (Cx) -> [Item]; public typealias Body = Never; public var body: Never { fatalError() }; public static func _makeView(view: _GraphValue<Label>, inputs: _ViewInputs) -> _ViewOutputs { _ViewOutputs(items: view.value.m(inputs.cx)) } }
    public let role: ButtonRole?; public let label: Label; let go: () -> Void; public func trigger() { go() } }
public struct ButtonStyleConfiguration { public struct Label: View { let m: (Cx) -> [Item]; public typealias Body = Never; public var body: Never { fatalError() }; public static func _makeView(view: _GraphValue<Label>, inputs: _ViewInputs) -> _ViewOutputs { _ViewOutputs(items: view.value.m(inputs.cx)) } }
    public let role: ButtonRole?; public let label: Label; public let isPressed: Bool }
public protocol PrimitiveButtonStyle { associatedtype Body: View; @ViewBuilder func makeBody(configuration: Configuration) -> Body; typealias Configuration = PrimitiveButtonStyleConfiguration }
public protocol ButtonStyle { associatedtype Body: View; @ViewBuilder func makeBody(configuration: Configuration) -> Body; typealias Configuration = ButtonStyleConfiguration }
protocol Looks { var look: ButtonLook { get } }
struct Pressed: View { let look: ButtonLook, c: PrimitiveButtonStyleConfiguration; typealias Body = Never; var body: Never { fatalError() }
    static func _makeView(view: _GraphValue<Pressed>, inputs: _ViewInputs) -> _ViewOutputs { _ViewOutputs(items: [pressable(view.value.look, view.value.c.label.m, view.value.c.go, inputs.cx)]) } }
public struct DefaultButtonStyle: PrimitiveButtonStyle, Looks { public init() {}; var look: ButtonLook { .bordered }; public func makeBody(configuration: Configuration) -> some View { Pressed(look: look, c: configuration) } }
public struct BorderedButtonStyle: PrimitiveButtonStyle, Looks { public init() {}; var look: ButtonLook { .bordered }; public func makeBody(configuration: Configuration) -> some View { Pressed(look: look, c: configuration) } }
public struct BorderedProminentButtonStyle: PrimitiveButtonStyle, Looks { public init() {}; var look: ButtonLook { .prominent }; public func makeBody(configuration: Configuration) -> some View { Pressed(look: look, c: configuration) } }
public struct BorderlessButtonStyle: PrimitiveButtonStyle, Looks { public init() {}; var look: ButtonLook { .borderless }; public func makeBody(configuration: Configuration) -> some View { Pressed(look: look, c: configuration) } }
public struct PlainButtonStyle: PrimitiveButtonStyle, Looks { public init() {}; var look: ButtonLook { .plain }; public func makeBody(configuration: Configuration) -> some View { Pressed(look: look, c: configuration) } }
public struct LinkButtonStyle: PrimitiveButtonStyle, Looks { public init() {}; var look: ButtonLook { .link }; public func makeBody(configuration: Configuration) -> some View { Pressed(look: look, c: configuration) } }
/// A style of the app's own, told apart from ours by its making a whole view.
final class StyleBox { let make: (ButtonRole?, @escaping (Cx) -> [Item], @escaping () -> Void, Cx) -> Item; init(_ m: @escaping (ButtonRole?, @escaping (Cx) -> [Item], @escaping () -> Void, Cx) -> Item) { make = m } }
enum KStyle {}
extension EnvironmentValues { var ownButton: StyleBox? { get { self[Key<KStyle, StyleBox?>.self] } set { self[Key<KStyle, StyleBox?>.self] = newValue } } }
func pressable(_ look: ButtonLook, _ label: @escaping (Cx) -> [Item], _ go: @escaping () -> Void, _ cx: Cx) -> Item {
    let hand = cx.slot.keep("hand") { Hand() }; hand.go = { _ in go() }
    var c = cx.down("label"); if look == .link { c.env.foregroundColor = Color { .linkColor } }; if look == .prominent { c.env.foregroundColor = .white }
    let i = single(label(c))
    if look == .bordered || look == .prominent, i.words != nil || i.picture != nil || (i as? Stack)?.flat.contains(where: { $0.words != nil }) == true {
        let b = cx.slot.keep("button") { () -> NSButton in let b = NSButton(title: "", target: nil, action: nil); b.bezelStyle = .rounded; return b }
        b.target = hand; b.action = #selector(Hand.act(_:)); size(b, cx.env)
        b.title = i.words?.string ?? i.deep.compactMap { $0.words?.string }.joined(separator: " "); if let p = i.picture ?? i.deep.compactMap({ $0.picture }).first { b.image = p; b.imagePosition = b.title.isEmpty ? .imageOnly : .imageLeading }
        if look == .prominent { b.keyEquivalent = "\r" } else if let k = cx.env.shortcut { b.keyEquivalent = k.0; b.keyEquivalentModifierMask = k.1 }
        let e = cx.env; return Leaf(b, base: { s, _ in s.height * 0.68 }) { _ in pushed(b, e) }
    }
    let t = cx.slot.keep("tap") { Tap() }; t.hand = go; t.on = cx.env.isEnabled; t.dim = { [weak t] d in t?.alphaValue = d ? 0.6 : 1 }
    return Inside(i, t) { _, _ in }
}
public struct Button<Label>: View where Label: View {
    let role: ButtonRole?, action: () -> Void, label: Label
    public init(action: @escaping () -> Void, @ViewBuilder label: () -> Label) { role = nil; self.action = action; self.label = label() }
    public init(role: ButtonRole?, action: @escaping () -> Void, @ViewBuilder label: () -> Label) { self.role = role; self.action = action; self.label = label() }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        let b = view.value, cx = inputs.cx, l: (Cx) -> [Item] = { build(b.label, $0) }; cx.slot.become(Self.self)
        cx.host.commands.append((cx.slot, b.role, b.action)); let i: Item
        if let s = cx.env.ownButton { i = s.make(b.role, l, b.action, cx.down("own")) } else { i = pressable(cx.env.buttonLook, l, b.action, cx) }
        i.press = b.action; i.role = b.role; i.short = cx.env.shortcut; if i.words == nil { i.words = { $0.isEmpty ? nil : NSAttributedString(string: $0) }(build(b.label, cx.down("title")).flatMap { $0.flat }.compactMap { $0.words?.string }.joined(separator: " ")) }; return _ViewOutputs(items: [i])
    }
}
extension Button where Label == Text {
    public init(_ titleKey: LocalizedStringKey, action: @escaping () -> Void) { self.init(action: action) { Text(titleKey) } }
    public init<S>(_ title: S, action: @escaping () -> Void) where S: StringProtocol { self.init(action: action) { Text(title) } }
    public init(_ titleKey: LocalizedStringKey, role: ButtonRole?, action: @escaping () -> Void) { self.init(role: role, action: action) { Text(titleKey) } }
    public init<S>(_ title: S, role: ButtonRole?, action: @escaping () -> Void) where S: StringProtocol { self.init(role: role, action: action) { Text(title) } }
}
enum KKeys {}
public struct KeyEquivalent { public var character: Character; public init(_ c: Character) { character = c }; public static let `return` = KeyEquivalent("\r"), escape = KeyEquivalent("\u{1b}"), delete = KeyEquivalent("\u{8}"), tab = KeyEquivalent("\t"), space = KeyEquivalent(" ") }
extension KeyEquivalent: ExpressibleByExtendedGraphemeClusterLiteral { public init(extendedGraphemeClusterLiteral: Character) { self.init(extendedGraphemeClusterLiteral) } }
@frozen public struct EventModifiers: OptionSet { public let rawValue: Int; public init(rawValue: Int) { self.rawValue = rawValue }; public static let capsLock = EventModifiers(rawValue: 1), shift = EventModifiers(rawValue: 2), control = EventModifiers(rawValue: 4), option = EventModifiers(rawValue: 8), command = EventModifiers(rawValue: 16), numericPad = EventModifiers(rawValue: 32), all = EventModifiers(rawValue: 63)
    var ns: NSEvent.ModifierFlags { var f: NSEvent.ModifierFlags = []; if contains(.shift) { f.insert(.shift) }; if contains(.control) { f.insert(.control) }; if contains(.option) { f.insert(.option) }; if contains(.command) { f.insert(.command) }; return f } }
public struct KeyboardShortcut { public var key: KeyEquivalent; public var modifiers: EventModifiers; public init(_ key: KeyEquivalent, modifiers: EventModifiers = .command) { self.key = key; self.modifiers = modifiers }; public static let defaultAction = KeyboardShortcut(.return, modifiers: []), cancelAction = KeyboardShortcut(.escape, modifiers: []); public struct Localization { public static let automatic = Self(), withoutMirroring = Self(), custom = Self() }; public init(_ key: KeyEquivalent, modifiers: EventModifiers = .command, localization: KeyboardShortcut.Localization) { self.init(key, modifiers: modifiers) } }
extension KeyboardShortcut: Hashable { public static func == (a: Self, b: Self) -> Bool { a.key.character == b.key.character && a.modifiers == b.modifiers }; public func hash(into h: inout Hasher) { h.combine(key.character); h.combine(modifiers.rawValue) } }
extension KeyEquivalent: Hashable {}
extension KeyEquivalent { public static let upArrow = KeyEquivalent("\u{F700}"), downArrow = KeyEquivalent("\u{F701}"), leftArrow = KeyEquivalent("\u{F702}"), rightArrow = KeyEquivalent("\u{F703}"), deleteForward = KeyEquivalent("\u{F728}"), home = KeyEquivalent("\u{F729}"), end = KeyEquivalent("\u{F72B}"), pageUp = KeyEquivalent("\u{F72C}"), pageDown = KeyEquivalent("\u{F72D}"), clear = KeyEquivalent("\u{F739}") }
extension EnvironmentValues { var shortcut: (String, NSEvent.ModifierFlags)? { get { self[Key<KKeys, (String, NSEvent.ModifierFlags)?>.self] } set { self[Key<KKeys, (String, NSEvent.ModifierFlags)?>.self] = newValue } } }
extension View {
    public func buttonStyle<S>(_ style: S) -> some View where S: PrimitiveButtonStyle { modifier(EnvChange { e in
        if let l = style as? Looks { e.buttonLook = l.look; e.ownButton = nil } else { e.ownButton = StyleBox { r, l, go, cx in one(style.makeBody(configuration: .init(role: r, label: .init(m: l), go: go)), cx) } } }) }
    public func buttonStyle<S>(_ style: S) -> some View where S: ButtonStyle { modifier(EnvChange { e in e.ownButton = StyleBox { r, l, go, cx in
        let down = cx.slot.keep("down") { Cell(false, cx.host) }, t = cx.slot.keep("tap") { Tap() }; t.hand = go; t.on = cx.env.isEnabled; t.dim = { down.set($0) }
        return Inside(one(style.makeBody(configuration: .init(role: r, label: .init(m: l), isPressed: down.v)), cx.down("made")), t) { _, _ in } } }) }
    public func keyboardShortcut(_ key: KeyEquivalent, modifiers: EventModifiers = .command) -> some View { modifier(EnvChange { $0.shortcut = (String(key.character), modifiers.ns) }) }
    public func keyboardShortcut(_ shortcut: KeyboardShortcut?) -> some View { modifier(EnvChange { $0.shortcut = shortcut.map { (String($0.key.character), $0.modifiers.ns) } }) }
    public func keyboardShortcut(_ shortcut: KeyboardShortcut) -> some View { keyboardShortcut(shortcut.key, modifiers: shortcut.modifiers) }
    public func onTapGesture(count: Int = 1, perform action: @escaping () -> Void) -> some View { modifier(Tapped(n: count, f: action)) }
}
struct Tapped: ViewModifier, PlainModifier { typealias Body = Never; let n: Int, f: () -> Void; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let t = cx.slot.keep("tap") { Tap() }; t.hand = f; t.times = n; return [Inside(single(inner(cx)), t) { _, _ in }] } }

// MARK: - toggle, slider, fields

public struct Toggle<Label>: View where Label: View {
    var isOn: Binding<Bool>, label: Label
    public init(isOn: Binding<Bool>, @ViewBuilder label: () -> Label) { self.isOn = isOn; self.label = label() }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        let t = view.value; var cx = inputs.cx; cx.slot.become(Self.self); if let own = cx.env.ownToggle { cx.env.ownToggle = nil; return _ViewOutputs(items: build(own.make(t.isOn, AnyView(t.label)), cx.down("own"))) }
        if cx.env.switches == 1 { let h = cx.slot.keep("hand") { Hand() }, b = cx.slot.keep("switch") { NSSwitch() }; b.target = h; b.action = #selector(Hand.act(_:)); b.isEnabled = cx.env.isEnabled; let on = t.isOn; h.go = { s in on.wrappedValue = (s as? NSSwitch)?.state == .on }; let want: NSControl.StateValue = on.wrappedValue ? .on : .off; if b.state != want { b.state = want }; let k = Leaf(b) { _ in CGSize(width: 54, height: 24) }; if cx.env.hidesLabels { return _ViewOutputs(items: [k]) }; return _ViewOutputs(items: [Stack(false, .center, 8, [single(build(t.label, cx.down("label"))), k])]) }
        let hand = cx.slot.keep("hand") { Hand() }, b = cx.slot.keep("check") { () -> NSButton in let b = NSButton(checkboxWithTitle: "", target: nil, action: nil); return b }
        b.target = hand; b.action = #selector(Hand.act(_:)); let on = t.isOn; hand.go = { s in on.wrappedValue = (s as? NSButton)?.state == .on }; size(b, cx.env)
        let i = single(build(t.label, cx.down("label"))); if b.state != (on.wrappedValue ? .on : .off) { b.state = on.wrappedValue ? .on : .off }
        if let w = i.words, !cx.env.hidesLabels { if b.title != w.string { b.title = w.string }; if let f = w.length > 0 ? w.attribute(.font, at: 0, effectiveRange: nil) as? NSFont : nil { b.font = f }
            let e = cx.env; let k = Leaf(b, base: { s, _ in s.height * 0.75 }) { _ in CGSize(width: natural(b).width, height: high(e, 17, 15, 13)) }; k.end = .check; k.words = w; k.on = on.wrappedValue; k.press = { on.wrappedValue.toggle() }; return _ViewOutputs(items: [k]) }
        b.title = ""; let c = Leaf(b) { _ in let n = natural(b); return CGSize(width: max(n.width, 16), height: max(n.height, 16)) }
        return _ViewOutputs(items: cx.env.hidesLabels ? [c] : [Stack(false, .center, 4, [c, i])])
    }
}
extension Toggle where Label == Text {
    public init(_ titleKey: LocalizedStringKey, isOn: Binding<Bool>) { self.init(isOn: isOn) { Text(titleKey) } }
    public init<S>(_ title: S, isOn: Binding<Bool>) where S: StringProtocol { self.init(isOn: isOn) { Text(title) } }
}
/// A control with its name in front, as forms on the Mac have it.
func named<L: View>(_ l: L, _ i: Item, _ cx: Cx, after: Bool = false) -> Item { if cx.env.hidesLabels { return i }; let n = build(l, cx.down("label")); return n.isEmpty || n.allSatisfy({ $0.words?.length == 0 }) ? i : Stack(false, (i as? Leaf)?.base != nil ? .init(.center, .firstTextBaseline) : .center, 8, n + [i]) }
public struct Slider<Label, ValueLabel>: View where Label: View, ValueLabel: View {
    let get: () -> Double, set: (Double) -> Void, lo: Double, hi: Double, step: Double?, label: Label, edit: (Bool) -> Void; var low: ValueLabel?, high: ValueLabel?
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        let s = view.value, cx = inputs.cx, hand = cx.slot.keep("hand") { Hand() }, v = cx.slot.keep("slider") { NSSlider(value: 0, minValue: 0, maxValue: 1, target: nil, action: nil) }
        v.target = hand; v.action = #selector(Hand.act(_:)); v.minValue = s.lo; v.maxValue = s.hi; size(v, cx.env); v.isContinuous = true; if v.doubleValue != s.get() { v.doubleValue = s.get() }
        hand.go = { x in guard let x = x as? NSSlider else { return }; var d = x.doubleValue; if let k = s.step, k > 0 { d = s.lo + ((d - s.lo) / k).rounded() * k }; s.set(d) }
        let bar: Item = Leaf(v) { a in CGSize(width: max(a.w.map { $0 == .infinity ? 1e7 : $0 } ?? 100, 40), height: 16) }, all: [Item] = (s.low.map { build($0, cx.down("low")) } ?? []) + [bar] + (s.high.map { build($0, cx.down("high")) } ?? [])
        return _ViewOutputs(items: [named(s.label, all.count == 1 ? bar : Stack(false, .center, 8, all), cx)])
    }
}
extension Slider {
    public init<V>(value: Binding<V>, in bounds: ClosedRange<V> = 0...1, onEditingChanged: @escaping (Bool) -> Void = { _ in }, minimumValueLabel: ValueLabel, maximumValueLabel: ValueLabel, @ViewBuilder label: () -> Label) where V: BinaryFloatingPoint, V.Stride: BinaryFloatingPoint { self.init(get: { Double(value.wrappedValue) }, set: { value.wrappedValue = V($0) }, lo: Double(bounds.lowerBound), hi: Double(bounds.upperBound), step: nil, label: label(), edit: onEditingChanged); low = minimumValueLabel; high = maximumValueLabel }
    public init<V>(value: Binding<V>, in bounds: ClosedRange<V>, step: V.Stride = 1, onEditingChanged: @escaping (Bool) -> Void = { _ in }, minimumValueLabel: ValueLabel, maximumValueLabel: ValueLabel, @ViewBuilder label: () -> Label) where V: BinaryFloatingPoint, V.Stride: BinaryFloatingPoint { self.init(get: { Double(value.wrappedValue) }, set: { value.wrappedValue = V($0) }, lo: Double(bounds.lowerBound), hi: Double(bounds.upperBound), step: Double(step), label: label(), edit: onEditingChanged); low = minimumValueLabel; high = maximumValueLabel }
}
extension Slider where Label == EmptyView, ValueLabel == EmptyView {
    public init<V>(value: Binding<V>, in bounds: ClosedRange<V> = 0...1, onEditingChanged: @escaping (Bool) -> Void = { _ in }) where V: BinaryFloatingPoint, V.Stride: BinaryFloatingPoint { self.init(get: { Double(value.wrappedValue) }, set: { value.wrappedValue = V($0) }, lo: Double(bounds.lowerBound), hi: Double(bounds.upperBound), step: nil, label: EmptyView(), edit: onEditingChanged) }
    public init<V>(value: Binding<V>, in bounds: ClosedRange<V>, step: V.Stride = 1, onEditingChanged: @escaping (Bool) -> Void = { _ in }) where V: BinaryFloatingPoint, V.Stride: BinaryFloatingPoint { self.init(get: { Double(value.wrappedValue) }, set: { value.wrappedValue = V($0) }, lo: Double(bounds.lowerBound), hi: Double(bounds.upperBound), step: Double(step), label: EmptyView(), edit: onEditingChanged) }
}
private func field(_ cx: Cx, _ secret: Bool, _ text: Binding<String>, _ hint: String?, _ edit: @escaping (Bool) -> Void, _ done: @escaping () -> Void) -> Item {
    let hand = cx.slot.keep("hand") { Hand() }, f = cx.slot.keep("field") { () -> NSTextField in let f: NSTextField = secret ? NSSecureTextField(string: "") : NSTextField(string: ""); f.cell?.isScrollable = true; f.lineBreakMode = .byClipping; return f }
    f.delegate = hand; f.target = hand; f.action = #selector(Hand.act(_:)); hand.typed = { if text.wrappedValue != $0 { text.wrappedValue = $0 } }; hand.focus = edit; hand.go = { s in if let t = s as? NSTextField, text.wrappedValue != t.stringValue { text.wrappedValue = t.stringValue }; done(); cx.env.submit?() }
    if f.stringValue != text.wrappedValue { f.stringValue = text.wrappedValue }; f.placeholderString = hint; f.isEnabled = cx.env.isEnabled; if let n = cx.env.font { f.font = n.ns }
    let plain = cx.env.plainField; f.isBezeled = !plain; f.drawsBackground = !plain; if !plain { f.bezelStyle = .roundedBezel }; f.focusRingType = plain ? .none : .default
    return Leaf(f, base: { s, _ in s.height * 0.72 }) { a in CGSize(width: max(a.w.map { $0 == .infinity ? 1e7 : $0 } ?? 120, 20), height: plain ? 16 : max(natural(f).height, 24)) }
}
enum KSubmit {}
extension EnvironmentValues { var submit: (() -> Void)? { get { self[Key<KSubmit, (() -> Void)?>.self] } set { self[Key<KSubmit, (() -> Void)?>.self] = newValue } } }
public struct TextField<Label>: View where Label: View {
    let text: Binding<String>, label: Label, prompt: Text?, edit: (Bool) -> Void, done: () -> Void
    init(_ l: Label, _ t: Binding<String>, _ p: Text?) { text = t; label = l; prompt = p; edit = { _ in }; done = {} }
    public init(text: Binding<String>, prompt: Text? = nil, @ViewBuilder label: () -> Label) { self.text = text; self.prompt = prompt; self.label = label(); edit = { _ in }; done = {} }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let t = view.value, cx = inputs.cx; let n = build(t.label, cx.down("name")).compactMap { $0.words?.string }.joined(); return _ViewOutputs(items: [field(cx, false, t.text, t.prompt?.made(nil).string ?? n, t.edit, t.done)]) }
}
extension TextField where Label == Text {
    init(_ l: Text, _ t: Binding<String>, _ e: @escaping (Bool) -> Void, _ d: @escaping () -> Void) { text = t; label = l; prompt = nil; edit = e; done = d }
    public init(_ titleKey: LocalizedStringKey, text: Binding<String>, onEditingChanged: @escaping (Bool) -> Void = { _ in }, onCommit: @escaping () -> Void = {}) { self.init(Text(titleKey), text, onEditingChanged, onCommit) }
    public init<S>(_ title: S, text: Binding<String>, onEditingChanged: @escaping (Bool) -> Void = { _ in }, onCommit: @escaping () -> Void = {}) where S: StringProtocol { self.init(Text(title), text, onEditingChanged, onCommit) }
    public init(_ titleKey: LocalizedStringKey, text: Binding<String>) { self.init(Text(titleKey), text, { _ in }, {}) }
    public init<S>(_ title: S, text: Binding<String>) where S: StringProtocol { self.init(Text(title), text, { _ in }, {}) }
}
public struct SecureField<Label>: View where Label: View {
    let text: Binding<String>, label: Label, prompt: Text?
    public init(text: Binding<String>, prompt: Text? = nil, @ViewBuilder label: () -> Label) { self.text = text; self.prompt = prompt; self.label = label() }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let t = view.value, cx = inputs.cx; let n = build(t.label, cx.down("name")).compactMap { $0.words?.string }.joined(); return _ViewOutputs(items: [field(cx, true, t.text, t.prompt?.made(nil).string ?? n, { _ in }, {})]) }
}
extension SecureField where Label == Text { public init(_ titleKey: LocalizedStringKey, text: Binding<String>) { self.init(text: text) { Text(titleKey) } }; public init<S>(_ title: S, text: Binding<String>) where S: StringProtocol { self.init(text: text) { Text(title) } } }
public protocol TextFieldStyle { associatedtype _Body: View; @ViewBuilder func _body(configuration: TextField<Self._Label>) -> _Body; typealias _Label = _TextFieldStyleLabel }
public struct _TextFieldStyleLabel: View { public typealias Body = Never; public var body: Never { fatalError() } }
public struct PlainTextFieldStyle: TextFieldStyle { public init() {}; public func _body(configuration: TextField<_Label>) -> some View { configuration } }
public struct RoundedBorderTextFieldStyle: TextFieldStyle { public init() {}; public func _body(configuration: TextField<_Label>) -> some View { configuration } }
public struct DefaultTextFieldStyle: TextFieldStyle { public init() {}; public func _body(configuration: TextField<_Label>) -> some View { configuration } }
extension View {
    public func textFieldStyle<S>(_ style: S) -> some View where S: TextFieldStyle { modifier(EnvChange { $0.plainField = style is PlainTextFieldStyle }) }
    public func onSubmit(of triggers: SubmitTriggers = .text, _ action: @escaping () -> Void) -> some View { modifier(EnvChange { $0.submit = action }) }
}
public struct SubmitTriggers: OptionSet { public let rawValue: Int; public init(rawValue: Int) { self.rawValue = rawValue }; public static let text = SubmitTriggers(rawValue: 1), search = SubmitTriggers(rawValue: 2) }

// MARK: - picker

enum PickerLook { case menu, segments, radio }
public protocol PickerStyle { static func _look() -> Int }
public struct DefaultPickerStyle: PickerStyle { public init() {}; public static func _look() -> Int { 0 } }
public struct MenuPickerStyle: PickerStyle { public init() {}; public static func _look() -> Int { 0 } }
public struct SegmentedPickerStyle: PickerStyle { public init() {}; public static func _look() -> Int { 1 } }
public struct RadioGroupPickerStyle: PickerStyle { public init() {}; public static func _look() -> Int { 2 } }
extension View {
    public func pickerStyle<S>(_ style: S) -> some View where S: PickerStyle { modifier(EnvChange { $0.pickerLook = [PickerLook.menu, .segments, .radio][S._look()] }) }
}
public struct Picker<Label, SelectionValue, Content>: View where Label: View, SelectionValue: Hashable, Content: View {
    let selection: Binding<SelectionValue>, label: Label, content: Content
    public init(selection: Binding<SelectionValue>, label: Label, @ViewBuilder content: () -> Content) { self.selection = selection; self.label = label; self.content = content() }
    public init(selection: Binding<SelectionValue>, @ViewBuilder content: () -> Content, @ViewBuilder label: () -> Label) { self.selection = selection; self.label = label(); self.content = content() }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        let p = view.value, cx = inputs.cx, hand = cx.slot.keep("hand") { Hand() }, l = build(p.content, cx.down("choices")).flatMap { $0.tag == nil ? $0.flat : [$0] }, sel = p.selection, now = AnyHashable(sel.wrappedValue)
        func right(_ t: AnyHashable?) -> Bool { guard let t = t else { return false }; if t == now { return true }; if let o = now.base as? any OptionalLike { return o.inside == t }; return false }
        func pick(_ i: Int) { guard l.indices.contains(i), let b = l[i].tag?.base else { return }; if let v = b as? SelectionValue { sel.wrappedValue = v } else if let w = Optional(b) as? SelectionValue { sel.wrappedValue = w } }
        let at = l.firstIndex { right($0.tag) }; if at == nil { tell("picker: nothing is \(now) \(type(of: now.base)) among " + l.map { ($0.tag.map { "\($0) \(type(of: $0.base))" } ?? "no tag") }.joined(separator: ", ")) }
        let names = l.map { $0.words?.string ?? $0.deep.compactMap { $0.words?.string }.joined(separator: " ") }, c: Item
        switch cx.env.pickerLook {
        case .menu:
            let e = cx.env
            let b = cx.slot.keep("popup") { NSPopUpButton(frame: .zero, pullsDown: false) }; size(b, cx.env); b.target = hand; b.action = #selector(Hand.act(_:)); hand.go = { if let b = $0 as? NSPopUpButton { pick(b.indexOfSelectedItem) } }
            if b.itemTitles != names { b.removeAllItems(); for n in names { let i = NSMenuItem(title: n, action: nil, keyEquivalent: ""); b.menu?.addItem(i) } }; b.selectItem(at: at ?? -1); c = Leaf(b, base: { s, _ in s.height * 0.68 }) { a in let n = natural(b); return CGSize(width: max(n.width, min(a.w ?? 0, 1e5)), height: high(e, 24, 20, 13)) }
        case .segments:
            let e = cx.env
            let b = cx.slot.keep("segments") { NSSegmentedControl() }; size(b, cx.env); b.target = hand; b.action = #selector(Hand.act(_:)); hand.go = { if let b = $0 as? NSSegmentedControl { pick(b.selectedSegment) } }
            b.segmentCount = names.count; for (i, n) in names.enumerated() { b.setLabel(n, forSegment: i); if let p = l[i].picture { b.setImage(p, forSegment: i) } }; b.selectedSegment = at ?? -1; c = Leaf(b) { _ in CGSize(width: natural(b).width, height: high(e, 24, 20, 13)) }
        case .radio:
            c = Stack(true, .leading, 5, names.enumerated().map { i, n in let s = cx.down("radio\(i)").slot, h = s.keep("hand") { Hand() }, b = s.keep("b") { NSButton(radioButtonWithTitle: "", target: nil, action: nil) }; b.title = n; b.target = h; b.action = #selector(Hand.act(_:)); h.go = { _ in pick(i) }; b.state = i == at ? .on : .off; b.isEnabled = cx.env.isEnabled; return Leaf(b) { _ in CGSize(width: natural(b).width, height: 17) } })
        }
        return _ViewOutputs(items: [named(p.label, c, cx)])
    }
}
protocol OptionalLike { var inside: AnyHashable? { get } }
extension Optional: OptionalLike { var inside: AnyHashable? { flatMap { $0 as? AnyHashable } } }
extension Picker where Label == Text {
    public init(_ titleKey: LocalizedStringKey, selection: Binding<SelectionValue>, @ViewBuilder content: () -> Content) { self.init(selection: selection, label: Text(titleKey), content: content) }
    public init<S>(_ title: S, selection: Binding<SelectionValue>, @ViewBuilder content: () -> Content) where S: StringProtocol { self.init(selection: selection, label: Text(title), content: content) }
}

// MARK: - pictures, progress, gauges

@frozen public struct Image: Equatable {
    @usableFromInline final class Source { let f: (EnvironmentValues) -> NSImage?; var stretch = false; init(_ f: @escaping (EnvironmentValues) -> NSImage?) { self.f = f } }
    @usableFromInline var provider: Source
    var stretch: Bool { provider.stretch }
    public enum Scale { case small, medium, large }
    public enum ResizingMode { case tile, stretch }
    public init(_ name: String, bundle: Bundle? = nil) { provider = Source { _ in (bundle ?? .main).image(forResource: name) ?? NSImage(named: name) } }
    public init(systemName: String) { provider = Source { e in NSImage(systemSymbolName: systemName, accessibilityDescription: nil)?.withSymbolConfiguration(.init(pointSize: (e.font ?? .body).ns.pointSize, weight: .regular)) } }
    public init(nsImage: NSImage) { provider = Source { _ in nsImage } }
    public func resizable(capInsets: EdgeInsets = EdgeInsets(), resizingMode: ResizingMode = .stretch) -> Image { var i = self; i.provider = Source(provider.f); i.provider.stretch = true; return i }
    public static func == (a: Image, b: Image) -> Bool { a.provider === b.provider }
}
extension Image: View {
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Image>, inputs: _ViewInputs) -> _ViewOutputs {
        let i = view.value, cx = inputs.cx, n = i.provider.f(cx.env), v = cx.slot.keep("image") { NSImageView() }; v.image = n; v.imageScaling = i.stretch ? .scaleAxesIndependently : .scaleNone; if n?.isTemplate == true { v.contentTintColor = (cx.env.foregroundColor ?? .primary).ns }
        let s = n?.size ?? .zero, l = Leaf(v) { a in i.stretch ? CGSize(width: a.w.map { $0 == .infinity ? 1e7 : $0 } ?? s.width, height: a.h.map { $0 == .infinity ? 1e7 : $0 } ?? s.height) : s }; l.picture = n; l.shape = s; return _ViewOutputs(items: [l])
    }
}
@frozen public enum ContentMode: Hashable, CaseIterable { case fit, fill }
struct Shaped: ViewModifier, PlainModifier { typealias Body = Never; let r: CGFloat?, m: ContentMode; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx).map { Boxed($0, .center) { a, i in
    let q = r ?? { let s = i.shape ?? i.size(Ask(nil, nil)); return s.height > 0 ? s.width / s.height : 1 }(); var w = a.w, h = a.h; if w == nil && h == nil { let s = i.size(Ask(nil, nil)); w = s.width; h = s.height }
    let x = w ?? .infinity, y = h ?? .infinity, byW = m == .fit ? x / q <= y : x / q >= y || y == .infinity; let s = byW && x != .infinity ? CGSize(width: x, height: x / q) : CGSize(width: y * q, height: y); let k = Ask(s); return (i.size(k), k) } } } }
extension View {
    public func scaledToFit() -> some View { aspectRatio(contentMode: .fit) }
    public func scaledToFill() -> some View { aspectRatio(contentMode: .fill) }
}
public struct ProgressView<Label, CurrentValueLabel>: View where Label: View, CurrentValueLabel: View {
    let v: Double?, label: Label; var now: CurrentValueLabel?
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let p = view.value, cx = inputs.cx
        if p.now != nil || cx.env.own(ProgressViewStyleConfiguration.self) != nil { let c = ProgressViewStyleConfiguration(fractionCompleted: p.v, label: p.label is EmptyView ? nil : .init(v: AnyView(p.label)), currentValueLabel: p.now.map { .init(v: AnyView($0)) }); var k = cx.down("style"); let s = cx.env.own(ProgressViewStyleConfiguration.self); k.env.set(own: nil as OwnStyle<ProgressViewStyleConfiguration>?); return .init(items: build(s?.make(c) ?? AnyView(Bar_(c: c, round: nil)), k)) }
        let b = cx.slot.keep("progress") { () -> NSProgressIndicator in let b = NSProgressIndicator(); b.style = p.v == nil ? .spinning : .bar; b.isIndeterminate = p.v == nil; b.minValue = 0; b.maxValue = 1; if p.v == nil { b.startAnimation(nil) }; return b }; if let v = p.v { b.doubleValue = v }
        return _ViewOutputs(items: build(p.label, cx.down("label")) + [Leaf(b) { a in p.v == nil ? CGSize(width: cx.env.controlSize == .small ? 16 : 32, height: cx.env.controlSize == .small ? 16 : 32) : CGSize(width: a.w.map { $0 == .infinity ? 1e7 : $0 } ?? 100, height: 20) }]) }
}
extension ProgressView {
    public init<V>(value: V?, total: V = 1.0) where Label == EmptyView, CurrentValueLabel == EmptyView, V: BinaryFloatingPoint { v = value.map { Double($0 / total) }; label = EmptyView() }
    public init<V>(value: V?, total: V = 1.0, @ViewBuilder label: () -> Label) where CurrentValueLabel == EmptyView, V: BinaryFloatingPoint { v = value.map { Double($0 / total) }; self.label = label() }
}
extension ProgressView {
    public init<V>(value: V?, total: V = 1.0, @ViewBuilder label: () -> Label, @ViewBuilder currentValueLabel: () -> CurrentValueLabel) where V: BinaryFloatingPoint { v = value.map { Double($0 / total) }; self.label = label(); now = currentValueLabel() }
    public init<V>(_ titleKey: LocalizedStringKey, value: V?, total: V = 1.0) where Label == Text, CurrentValueLabel == EmptyView, V: BinaryFloatingPoint { v = value.map { Double($0 / total) }; label = Text(titleKey) }
    public init<S, V>(_ title: S, value: V?, total: V = 1.0) where Label == Text, CurrentValueLabel == EmptyView, S: StringProtocol, V: BinaryFloatingPoint { v = value.map { Double($0 / total) }; label = Text(title) }
}
extension ProgressView where CurrentValueLabel == EmptyView {
    public init(@ViewBuilder label: () -> Label) { v = nil; self.label = label() }
    public init(_ titleKey: LocalizedStringKey) where Label == Text { v = nil; label = Text(titleKey) }
    public init<S>(_ title: S) where Label == Text, S: StringProtocol { v = nil; label = Text(title) }
 public init() where Label == EmptyView { v = nil; label = EmptyView() }
}
public protocol GaugeStyle { associatedtype Body: View; func makeBody(configuration: GaugeStyleConfiguration) -> Body; typealias Configuration = GaugeStyleConfiguration }
public struct GaugeStyleConfiguration { public var value: Double }
public struct AccessoryCircularGaugeStyle: GaugeStyle { public init() {}; public func makeBody(configuration: GaugeStyleConfiguration) -> some View { EmptyView() } }
extension View { public func gaugeStyle<S>(_ style: S) -> some View where S: GaugeStyle { modifier(EnvChange { $0.gaugeRound = style is AccessoryCircularGaugeStyle }) } }
public struct Gauge<Label, CurrentValueLabel, BoundsLabel, MarkedValueLabels>: View where Label: View, CurrentValueLabel: View, BoundsLabel: View, MarkedValueLabels: View {
    let v: Double, label: Label, now: CurrentValueLabel
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        let g = view.value, cx = inputs.cx, f = cx.slot.keep("gauge") { Fill() }, tint = cx.env.tint ?? AnyShapeStyle(Color.accentColor), v = min(max(g.v, 0), 1)
        if cx.env.gaugeRound {
            f.paint = { c, r in let w: CGFloat = 5, q = min(r.width, r.height) / 2 - w / 2, m = CGPoint(x: r.midX, y: r.midY), a = CGFloat.pi * 0.75, e = CGFloat.pi * 1.5; let p = CGMutablePath(); p.addArc(center: m, radius: q, startAngle: a, endAngle: a + e, clockwise: false); tint.fill(c, r, p.copy(strokingWithWidth: w, lineCap: .round, lineJoin: .round, miterLimit: 10))
                let t = a + e * v, d = CGPoint(x: m.x + q * cos(t), y: m.y + q * sin(t)); c.setFillColor(NSColor.white.cgColor); c.fillEllipse(in: CGRect(x: d.x - 3.5, y: d.y - 3.5, width: 7, height: 7)) }
            return _ViewOutputs(items: [Beside(Leaf(f) { _ in CGSize(width: 58, height: 58) }, single(build(g.now, cx.down("now"))), .center, front: true)])
        }
        f.paint = { c, r in let b = CGRect(x: 0, y: r.midY - 3, width: r.width, height: 6); c.setFillColor(NSColor.quaternaryLabelColor.cgColor); c.addPath(CGPath(roundedRect: b, cornerWidth: 3, cornerHeight: 3, transform: nil)); c.fillPath(); tint.fill(c, b, CGPath(roundedRect: CGRect(x: 0, y: b.minY, width: max(6, b.width * v), height: 6), cornerWidth: 3, cornerHeight: 3, transform: nil)) }
        return _ViewOutputs(items: [Stack(true, .leading, 2, build(g.label, cx.down("label")) + [Leaf(f) { CGSize(width: all($0.w), height: 8) }])])
    }
}
extension Gauge { public init<V>(value: V, in bounds: ClosedRange<V> = 0...1, @ViewBuilder label: () -> Label, @ViewBuilder currentValueLabel: () -> CurrentValueLabel) where BoundsLabel == EmptyView, MarkedValueLabels == EmptyView, V: BinaryFloatingPoint { let w = Double(bounds.upperBound - bounds.lowerBound); v = w > 0 ? Double(value - bounds.lowerBound) / w : 0; self.label = label(); now = currentValueLabel() } }
public struct Label<Title, Icon>: View where Title: View, Icon: View {
    let title: Title, icon: Icon
    public init(@ViewBuilder title: () -> Title, @ViewBuilder icon: () -> Icon) { self.title = title(); self.icon = icon() }
    @Environment(\.ownLabel) var own
    public var body: some View { if let o = own { o.make(AnyView(title), AnyView(icon)) } else { HStack(spacing: 4) { icon; title } } }
}
extension Label where Title == Text, Icon == Image { public init(_ titleKey: LocalizedStringKey, systemImage name: String) { self.init { Text(titleKey) } icon: { Image(systemName: name) } }; public init<S>(_ title: S, systemImage name: String) where S: StringProtocol { self.init { Text(title) } icon: { Image(systemName: name) } } }
public struct Link<Label>: View where Label: View { let to: URL, label: Label; public init(destination: URL, @ViewBuilder label: () -> Label) { to = destination; self.label = label() }; public var body: some View { let u = to; return Button(action: { NSWorkspace.shared.open(u) }) { label }.buttonStyle(LinkButtonStyle()) } }
extension Link where Label == Text { public init(_ titleKey: LocalizedStringKey, destination: URL) { self.init(destination: destination) { Text(titleKey) } }; public init<S>(_ title: S, destination: URL) where S: StringProtocol { self.init(destination: destination) { Text(title) } } }

// MARK: - containers

final class Paper: Box { override var solid: Bool { true }; var body: Item? }
public struct ScrollView<Content>: View where Content: View {
    public var content: Content
    public var axes: Axis.Set
    public var showsIndicators: Bool
    public init(_ axes: Axis.Set = .vertical, showsIndicators: Bool = true, @ViewBuilder content: () -> Content) { self.axes = axes; self.showsIndicators = showsIndicators; self.content = content() }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let v = view.value, cx = inputs.cx; return _ViewOutputs(items: [scrolling(cx, v.axes, v.showsIndicators, Stack(true, .center, nil, build(v.content, cx.down("in"))))]) }
}
func scrolling(_ cx: Cx, _ axes: Axis.Set, _ bars: Bool, _ i: Item, back: Bool = false) -> Item {
    let s = cx.slot.keep("scroll") { () -> NSScrollView in let s = NSScrollView(); s.documentView = Paper(); s.drawsBackground = back; s.borderType = .noBorder; s.autohidesScrollers = true; return s }
    s.hasVerticalScroller = bars && axes.contains(.vertical); s.hasHorizontalScroller = bars && axes.contains(.horizontal)
    return Placed(s, { a in let n = i.size(Ask(axes.contains(.horizontal) ? nil : a.w, axes.contains(.vertical) ? nil : a.h)); return CGSize(width: axes.contains(.horizontal) ? a.w.map { $0 == .infinity ? 1e7 : $0 } ?? n.width : n.width, height: axes.contains(.vertical) ? a.h.map { $0 == .infinity ? 1e7 : $0 } ?? n.height : n.height) }) { r in
        guard let p = s.documentView as? Paper else { return }; let room = s.contentSize, n = i.size(Ask(axes.contains(.horizontal) ? nil : room.width, axes.contains(.vertical) ? nil : room.height)), z = CGSize(width: max(n.width, room.width), height: max(n.height, axes.contains(.vertical) ? n.height : room.height))
        if p.frame.size != z { p.setFrameSize(z) }; p.canvas.begin(); i.put(CGRect(x: (z.width - n.width) / 2, y: 0, width: n.width, height: n.height), p.canvas); p.canvas.end()
    }
}
/// A view that fills itself once it has its place.
final class Placed: Item { let v: NSView, f: (Ask) -> CGSize, then: (CGRect) -> Void; init(_ v: NSView, _ f: @escaping (Ask) -> CGSize, _ t: @escaping (CGRect) -> Void) { self.v = v; self.f = f; then = t }; override func measure(_ a: Ask) -> CGSize { f(a) }; override func put(_ r: CGRect, _ c: Sheaf) { c.add(v, r); then(r) } }
public struct List<SelectionValue, Content>: View where SelectionValue: Hashable, Content: View {
    let content: Content, isOn: (AnyHashable) -> Bool, pick: (AnyHashable) -> Void
    public init(selection: Binding<SelectionValue?>?, @ViewBuilder content: () -> Content) { self.content = content(); isOn = { k in selection?.wrappedValue.map { AnyHashable($0) } == k }; pick = { if let v = $0.base as? SelectionValue { selection?.wrappedValue = v } } }
    public init(selection: Binding<SelectionValue>, @ViewBuilder content: () -> Content) { self.content = content(); isOn = { AnyHashable(selection.wrappedValue) == $0 }; pick = { if let v = $0.base as? SelectionValue { selection.wrappedValue = v } } }
    public init(selection: Binding<Set<SelectionValue>>?, @ViewBuilder content: () -> Content) { self.content = content(); isOn = { k in (k.base as? SelectionValue).map { selection?.wrappedValue.contains($0) == true } ?? false }; pick = { if let v = $0.base as? SelectionValue { selection?.wrappedValue = [v] } } }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        let v = view.value, cx = inputs.cx
        let made = build(v.content, cx.down("rows")), names = made.compactMap { $0.tag }
        let step: (Int) -> Bool = { d in guard let at = names.firstIndex(where: v.isOn), names.indices.contains(at + d) else { return false }; v.pick(names[at + d]); return true }
        let rows: [Item] = made.enumerated().map { n, i in
            let s = cx.down("row\(i.tag.map { "\($0)" } ?? "#\(n)")").slot, t = s.keep("tap") { Tap() }, g = i.tag, on = g.map(v.isOn) ?? false; t.hand = g.map { k in { v.pick(k) } }; t.keys = { c in if c == 125 || c == 126 { return step(c == 125 ? 1 : -1) }; guard c == 51 || c == 117, let f = i.traits[ObjectIdentifier(OnDeleteTraitKey.self)] as? (IndexSet) -> Void, let n = i.traits[ObjectIdentifier(RowNumber.self)] as? Int else { return false }; f(IndexSet(integer: n)); return true }; t.wantsLayer = true
            return Inside(Boxed(Padded(i, EdgeInsets(top: 4, leading: 10, bottom: 4, trailing: 10)), .leading) { a, i in let z = i.size(Ask(a.w, nil)); return (CGSize(width: a.w.map { $0 == .infinity ? 1e7 : $0 } ?? z.width, height: z.height), Ask(a.w, nil)) }, t) { b, _ in b.layer?.cornerRadius = 5; b.layer?.backgroundColor = on ? NSColor.selectedContentBackgroundColor.cgColor : nil; whiten(b, on) }
        }
        let inner = Padded(Stack(true, .leading, 0, rows), EdgeInsets(top: 5, leading: 5, bottom: 5, trailing: 5))
        let s = scrolling(cx, .vertical, true, inner, back: true); return _ViewOutputs(items: [Boxed(s, .center) { a, _ in let z = CGSize(width: a.w.map { $0 == .infinity ? 1e7 : $0 } ?? 200, height: a.h.map { $0 == .infinity ? 1e7 : $0 } ?? 200); return (z, Ask(z)) }])
    }
}
extension List where SelectionValue == Never { public init(@ViewBuilder content: () -> Content) { self.content = content(); isOn = { _ in false }; pick = { _ in } } }
public struct Section<Parent, Content, Footer> { let header: Parent, content: Content, footer: Footer; var open: Binding<Bool>? }
extension Section: View where Parent: View, Content: View, Footer: View {
    public init(@ViewBuilder content: () -> Content, @ViewBuilder header: () -> Parent, @ViewBuilder footer: () -> Footer) { self.header = header(); self.content = content(); self.footer = footer() }
    public init(header: Parent, footer: Footer, @ViewBuilder content: () -> Content) { self.header = header; self.content = content(); self.footer = footer }
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs { let s = view.value, cx = inputs.cx; if cx.env.chapters { return _ViewOutputs(items: [Chapter(build(s.header, cx.down("head")), build(s.content, cx.down("in")), build(s.footer, cx.down("foot")))]) }; var h = cx.down("head"); h.env.font = .headline; guard let o = s.open else { return _ViewOutputs(items: build(s.header, h) + build(s.content, cx.down("in")) + build(s.footer, cx.down("foot"))) }; let t = s.header; return _ViewOutputs(items: build(HStack(spacing: 4) { t; Triangle(down: o.wrappedValue).frame(width: 9, height: 9) }.onTapGesture { o.wrappedValue.toggle() }, h) + (o.wrappedValue ? build(s.content, cx.down("in")) : [])) }
}
extension Section where Parent == EmptyView, Content: View, Footer == EmptyView { public init(@ViewBuilder content: () -> Content) { self.init(header: EmptyView(), footer: EmptyView(), content: content) } }
extension Section where Parent: View, Content: View, Footer == EmptyView { public init(header: Parent, @ViewBuilder content: () -> Content) { self.init(header: header, footer: EmptyView(), content: content) } }
extension Section where Parent == Text, Content: View, Footer == EmptyView { public init(_ titleKey: LocalizedStringKey, @ViewBuilder content: () -> Content) { self.init(header: Text(titleKey), footer: EmptyView(), content: content) }; public init<S>(_ title: S, @ViewBuilder content: () -> Content) where S: StringProtocol { self.init(header: Text(title), footer: EmptyView(), content: content) } }
public struct Form<Content>: View where Content: View { let content: Content; public init(@ViewBuilder content: () -> Content) { self.content = content() }; public var body: some View { VStack(alignment: .leading, spacing: 10) { content } } }
public protocol FormStyle { associatedtype Body: View; @ViewBuilder func makeBody(configuration: Configuration) -> Body; typealias Configuration = FormStyleConfiguration }
public struct GroupedFormStyle: FormStyle { public init() {}; public func makeBody(configuration: Configuration) -> some View { configuration.content } }; public struct ColumnsFormStyle: FormStyle { public init() {}; public func makeBody(configuration: Configuration) -> some View { configuration.content } }; public struct AutomaticFormStyle: FormStyle { public init() {}; public func makeBody(configuration: Configuration) -> some View { configuration.content } }
public struct GroupBox<Label, Content>: View where Label: View, Content: View { let label: Label, content: Content; public init(@ViewBuilder content: () -> Content, @ViewBuilder label: () -> Label) { self.label = label(); self.content = content() }
    @Environment(\.groupLook) var look
    public var body: some View { if let l = look { l.make(.init(label: .init(v: AnyView(label)), content: .init(v: AnyView(content)))) } else { plain } }
    var plain: some View { VStack(alignment: .leading, spacing: 1) { label; content.padding(.horizontal, 4).padding(.vertical, 5).background(RoundedRectangle(cornerRadius: 6).fill(Color { .quaternaryLabelColor }.opacity(0.4))) } } }
extension GroupBox where Label == EmptyView { public init(@ViewBuilder content: () -> Content) { self.init(content: content, label: { EmptyView() }) } }
public struct HSplitView<Content>: View where Content: View { let content: Content; public init(@ViewBuilder content: () -> Content) { self.content = content() }; public var body: some View { HStack(spacing: 1) { content } } }
public struct ControlGroup<Content>: View where Content: View { let content: Content; @Environment(\.bunchLook) var look; public init(@ViewBuilder content: () -> Content) { self.content = content() }; public var body: some View { if let l = look { l.make(.init(content: .init(v: AnyView(content)), label: .init(v: AnyView(EmptyView())))) } else { HStack(spacing: 2) { content } } } }
public protocol ListStyle {}; public struct SidebarListStyle: ListStyle { public init() {} }; public struct InsetListStyle: ListStyle { public init() {} }; public struct PlainListStyle: ListStyle { public init() {} }; public struct DefaultListStyle: ListStyle { public init() {} }
public struct LabelStyleConfiguration { public struct Title: View { let m: AnyView; public var body: some View { m } }; public struct Icon: View { let m: AnyView; public var body: some View { m } }; public var title: Title; public var icon: Icon }
public protocol LabelStyle { associatedtype Body: View; @ViewBuilder func makeBody(configuration: Self.Configuration) -> Self.Body; typealias Configuration = LabelStyleConfiguration }
public struct IconOnlyLabelStyle: LabelStyle { public init() {}; public func makeBody(configuration: Configuration) -> some View { configuration.icon } }
public struct TitleOnlyLabelStyle: LabelStyle { public init() {}; public func makeBody(configuration: Configuration) -> some View { configuration.title } }
public struct TitleAndIconLabelStyle: LabelStyle { public init() {}; public func makeBody(configuration: Configuration) -> some View { HStack(spacing: 4) { configuration.icon; configuration.title } } }
public struct DefaultLabelStyle: LabelStyle { public init() {}; public func makeBody(configuration: Configuration) -> some View { HStack(spacing: 4) { configuration.icon; configuration.title } } }
final class LabelBox { let make: (AnyView, AnyView) -> AnyView; init(_ m: @escaping (AnyView, AnyView) -> AnyView) { make = m } }
enum KLabel {}
extension EnvironmentValues { var ownLabel: LabelBox? { get { self[Key<KLabel, LabelBox?>.self] } set { self[Key<KLabel, LabelBox?>.self] = newValue } } }
public protocol TextSelectability { static var allowsSelection: Bool { get } }; public struct EnabledTextSelectability: TextSelectability { public init() {}; public static let allowsSelection = true }; public struct DisabledTextSelectability: TextSelectability { public init() {}; public static let allowsSelection = false }
extension View {
    public func listStyle<S>(_ style: S) -> some View where S: ListStyle { self }
    public func formStyle<S>(_ style: S) -> some View where S: FormStyle { self }
    public func labelStyle<S>(_ style: S) -> some View where S: LabelStyle { modifier(EnvChange { $0.ownLabel = LabelBox { t, i in AnyView(style.makeBody(configuration: .init(title: .init(m: t), icon: .init(m: i)))) } }) }
    public func textSelection<S>(_ selectability: S) -> some View where S: TextSelectability { self }
}

// MARK: - moments

struct Hears<P: Publisher>: ViewModifier, PlainModifier where P.Failure == Never { typealias Body = Never; let p: P, f: (P.Output) -> Void; final class Ear { var f: (P.Output) -> Void = { _ in }; var c: AnyCancellable? }
    func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let e = cx.slot.keep("ear") { () -> Ear in let e = Ear(); e.c = AnyCancellable(p.sink { [weak e] v in e?.f(v) }); return e }; e.f = f; return inner(cx) } }
struct Turns<V: Equatable>: ViewModifier, PlainModifier { typealias Body = Never; let v: V, first: Bool, f: (V, V) -> Void; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let l = inner(cx), was = cx.slot.kept["was"] as? V; cx.slot.kept["was"] = v; if let w = was { if w != v { cx.host.after.append { f(w, v) } } } else if first { cx.host.after.append { f(v, v) } }; return l } }
extension View {
    public func onExitCommand(perform action: (() -> Void)?) -> some View { modifier(KeysTo { k in guard k == 53, let f = action else { return false }; f(); return true }) }
    public func onDeleteCommand(perform action: (() -> Void)?) -> some View { modifier(KeysTo { k in guard k == 51 || k == 117, let f = action else { return false }; f(); return true }) }
    public func help(_ text: Text) -> some View { modifier(Tip(t: text.made(nil).string)) }
    public func help(_ textKey: LocalizedStringKey) -> some View { help(Text(textKey)) }
    public func help<S>(_ text: S) -> some View where S: StringProtocol { help(Text(text)) }
}
struct Tip: ViewModifier, PlainModifier { typealias Body = Never; let t: String; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { let l = inner(cx); if l.count == 1, let f = l[0] as? Leaf { f.v.toolTip = t }; return l } }

// MARK: - what assistive technology hears

public struct AccessibilityAttachmentModifier: ViewModifier { public typealias Body = Never }
extension AccessibilityAttachmentModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { inner(cx) } }
public struct AccessibilityTraits: OptionSet { public let rawValue: UInt64; public init(rawValue: UInt64) { self.rawValue = rawValue }; public static let isStaticText = AccessibilityTraits(rawValue: 8), updatesFrequently = AccessibilityTraits(rawValue: 16), isLink = AccessibilityTraits(rawValue: 32), isImage = AccessibilityTraits(rawValue: 64), isModal = AccessibilityTraits(rawValue: 128), isSearchField = AccessibilityTraits(rawValue: 256), isToggle = AccessibilityTraits(rawValue: 512), playsSound = AccessibilityTraits(rawValue: 1024), isKeyboardKey = AccessibilityTraits(rawValue: 2048), isSummaryElement = AccessibilityTraits(rawValue: 4096), startsMediaSession = AccessibilityTraits(rawValue: 8192), allowsDirectInteraction = AccessibilityTraits(rawValue: 16384), causesPageTurn = AccessibilityTraits(rawValue: 32768), isTabBar = AccessibilityTraits(rawValue: 65536); public static let isButton = AccessibilityTraits(rawValue: 1), isHeader = AccessibilityTraits(rawValue: 2), isSelected = AccessibilityTraits(rawValue: 4) }
extension View {
    public func accessibilityHidden(_ hidden: Bool) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { modifier(AccessibilityAttachmentModifier()) }
    public func accessibilityLabel(_ label: Text) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { modifier(AccessibilityAttachmentModifier()) }
    public func accessibilityLabel(_ labelKey: LocalizedStringKey) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { modifier(AccessibilityAttachmentModifier()) }
    public func accessibilityLabel<S>(_ label: S) -> ModifiedContent<Self, AccessibilityAttachmentModifier> where S: StringProtocol { modifier(AccessibilityAttachmentModifier()) }
    public func accessibilityAddTraits(_ traits: AccessibilityTraits) -> ModifiedContent<Self, AccessibilityAttachmentModifier> { modifier(AccessibilityAttachmentModifier()) }
}
