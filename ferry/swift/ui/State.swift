import AppKit
import Combine

// MARK: - places where values live

public class AnyLocationBase {}
public class AnyLocation<Value>: AnyLocationBase { func get() -> Value { fatalError() }; func set(_ v: Value) { fatalError() } }
final class Cell<Value>: AnyLocation<Value> {
    var v: Value; weak var host: Host?
    init(_ v: Value, _ h: Host) { self.v = v; host = h }
    override func get() -> Value { v }
    override func set(_ n: Value) { if let a = n as? any Equatable { if same(a, v) { return } } else if alike(n, v) { return }; v = n; host?.invalidate("state \(Value.self) is \(n)") }
}
/// Whether two things are the same bit by bit, for those that can't be asked.
func alike<V>(_ a: V, _ b: V) -> Bool { withUnsafeBytes(of: a) { x in withUnsafeBytes(of: b) { y in x.elementsEqual(y) } } }
func same<A: Equatable>(_ a: A, _ b: Any) -> Bool { (b as? A) == a }
final class Loose<Value>: AnyLocation<Value> { let g: () -> Value, s: (Value) -> Void; init(_ g: @escaping () -> Value, _ s: @escaping (Value) -> Void) { self.g = g; self.s = s }; override func get() -> Value { g() }; override func set(_ n: Value) { s(n) } }

// MARK: - DynamicProperty

public struct _DynamicPropertyBuffer {}
public protocol DynamicProperty {
    static func _makeProperty<V>(in buffer: inout _DynamicPropertyBuffer, container: _GraphValue<V>, fieldOffset: Int, inputs: inout _GraphInputs)
    static var _propertyBehaviors: UInt32 { get }
    static var _propertyStorageSize: Int? { get }
    mutating func update()
}
extension DynamicProperty {
    public static func _makeProperty<V>(in buffer: inout _DynamicPropertyBuffer, container: _GraphValue<V>, fieldOffset: Int, inputs: inout _GraphInputs) {}
    public static var _propertyBehaviors: UInt32 { 0 }
    public static var _propertyStorageSize: Int? { nil }
    public mutating func update() {}
}
/// One of ours: is told where it lives.
protocol Held: DynamicProperty { mutating func hold(_ cx: Cx, _ at: Int) }
let telling = getenv("SIMPLE_SWIFTUI_TELL") != nil, asking = getenv("SIMPLE_SWIFTUI_WHY") != nil
func tell(_ s: @autoclosure () -> String) { if telling { fputs("swiftui: " + s() + "\n", stderr) } }
func attach<T>(_ v: inout T, _ cx: Cx) { let t = T.self; tell("view \(String(reflecting: t)) of \(MemoryLayout<T>.size)"); withUnsafeMutableBytes(of: &v) { b in if let p = b.baseAddress { attach(p, t, cx, 0) } } }
private func attach(_ p: UnsafeMutableRawPointer, _ t: Any.Type, _ cx: Cx, _ base: Int) {
    if t is AnyClass { return }
    for i in 0..<fieldCount(t) {
        var f = FieldInfo(); let ft = fieldType(t, index: i, fieldMetadata: &f); f.free?(f.name)
        let o = fieldOffset(t, index: i); tell("  \(i) at \(o): \(ft)")
        if let h = ft as? any Held.Type { hold(h, p + o, cx, base + o) }
        else if let d = ft as? any DynamicProperty.Type { attach(p + o, ft, cx, base + o); update(d, p + o) }
    }
}
private func hold<H: Held>(_ h: H.Type, _ p: UnsafeMutableRawPointer, _ cx: Cx, _ at: Int) { p.assumingMemoryBound(to: H.self).pointee.hold(cx, at) }
private func update<D: DynamicProperty>(_ d: D.Type, _ p: UnsafeMutableRawPointer) { p.assumingMemoryBound(to: D.self).pointee.update() }
/// Looks again when the object says that it is about to change.
func watch<O: ObservableObject>(_ o: O, _ cx: Cx, _ at: Int) {
    let k = "watch\(at)", id = ObjectIdentifier(o); if (cx.slot.kept[k] as? (ObjectIdentifier, AnyCancellable))?.0 == id { return }
    let h = cx.host; cx.slot.kept[k] = (id, AnyCancellable(o.objectWillChange.sink { [weak h, weak o] _ in h?.invalidate("object \(o.map { String(describing: type(of: $0)) } ?? "gone")") }))
}

// MARK: - State and Binding

@frozen @propertyWrapper public struct State<Value>: DynamicProperty, Held {
    @usableFromInline var _value: Value
    @usableFromInline var _location: AnyLocation<Value>?
    public init(wrappedValue value: Value) { _value = value; _location = nil }
    public init(initialValue value: Value) { _value = value; _location = nil }
    public var wrappedValue: Value { get { _location?.get() ?? _value } nonmutating set { _location?.set(newValue) } }
    public var projectedValue: Binding<Value> { if let l = _location { return Binding(location: l) }; let v = _value; return .constant(v) }
    mutating func hold(_ cx: Cx, _ at: Int) { let v = _value; let l = cx.slot.keep("state\(at)") { Cell(v, cx.host) }; _location = l; _value = l.v }
}
extension State where Value: ExpressibleByNilLiteral { public init() { self.init(wrappedValue: nil) } }

public class PropertyListElement {}
@frozen public struct PropertyList { @usableFromInline var elements: PropertyListElement?; public init() { elements = nil } }
@frozen public struct Transaction { @usableFromInline var plist: PropertyList; public init() { plist = PropertyList() }; public init(animation: Animation?) { self.init() }
    public var animation: Animation? { get { nil } set {} }; public var disablesAnimations: Bool { get { false } set {} } }

@frozen @propertyWrapper @dynamicMemberLookup public struct Binding<Value> {
    public var transaction: Transaction
    @usableFromInline var location: AnyLocation<Value>
    @usableFromInline var _value: Value
    init(location: AnyLocation<Value>) { transaction = Transaction(); self.location = location; _value = location.get() }
    public init(get: @escaping () -> Value, set: @escaping (Value) -> Void) { self.init(location: Loose(get, set)) }
    public init(get: @escaping () -> Value, set: @escaping (Value, Transaction) -> Void) { self.init(location: Loose(get, { set($0, Transaction()) })) }
    public static func constant(_ value: Value) -> Binding<Value> { Binding(location: Loose({ value }, { _ in })) }
    public var wrappedValue: Value { get { location.get() } nonmutating set { location.set(newValue) } }
    public var projectedValue: Binding<Value> { self }
    public init(projectedValue: Binding<Value>) { self = projectedValue }
    public subscript<Subject>(dynamicMember keyPath: WritableKeyPath<Value, Subject>) -> Binding<Subject> { let l = location; return Binding<Subject>(location: Loose({ l.get()[keyPath: keyPath] }, { var v = l.get(); v[keyPath: keyPath] = $0; l.set(v) })) }
}
extension Binding: DynamicProperty {}
extension Binding {
    public init<V>(_ base: Binding<V>) where Value == V? { let l = base.location; self.init(location: Loose({ l.get() }, { if let v = $0 { l.set(v) } })) }
    public init?(_ base: Binding<Value?>) { let l = base.location; guard let first = l.get() else { return nil }; self.init(location: Loose({ l.get() ?? first }, { l.set($0) })) }
}

// MARK: - objects

@propertyWrapper @frozen public struct ObservedObject<ObjectType>: DynamicProperty, Held where ObjectType: ObservableObject {
    @dynamicMemberLookup @frozen public struct Wrapper {
        let root: ObjectType
        public subscript<Subject>(dynamicMember keyPath: ReferenceWritableKeyPath<ObjectType, Subject>) -> Binding<Subject> { let r = root; return Binding(get: { r[keyPath: keyPath] }, set: { r[keyPath: keyPath] = $0 }) }
    }
    @usableFromInline var _seed = 0
    public var wrappedValue: ObjectType
    public init(wrappedValue: ObjectType) { self.wrappedValue = wrappedValue }
    public init(initialValue: ObjectType) { wrappedValue = initialValue }
    public var projectedValue: ObservedObject<ObjectType>.Wrapper { Wrapper(root: wrappedValue) }
    mutating func hold(_ cx: Cx, _ at: Int) { watch(wrappedValue, cx, at) }
}
@propertyWrapper @frozen public struct StateObject<ObjectType>: DynamicProperty, Held where ObjectType: ObservableObject {
    @usableFromInline @frozen enum Storage { case initially(() -> ObjectType); case object(ObservedObject<ObjectType>) }
    @usableFromInline var storage: Storage
    public init(wrappedValue thunk: @autoclosure @escaping () -> ObjectType) { storage = .initially(thunk) }
    public var wrappedValue: ObjectType { switch storage { case .initially(let f): return f(); case .object(let o): return o.wrappedValue } }
    public var projectedValue: ObservedObject<ObjectType>.Wrapper { ObservedObject(wrappedValue: wrappedValue).projectedValue }
    mutating func hold(_ cx: Cx, _ at: Int) { guard case .initially(let f) = storage else { return }; let o = cx.slot.keep("object\(at)", f); storage = .object(ObservedObject(wrappedValue: o)); watch(o, cx, at) }
}
@propertyWrapper @frozen public struct EnvironmentObject<ObjectType>: DynamicProperty, Held where ObjectType: ObservableObject {
    @dynamicMemberLookup @frozen public struct Wrapper {
        let root: ObjectType
        public subscript<Subject>(dynamicMember keyPath: ReferenceWritableKeyPath<ObjectType, Subject>) -> Binding<Subject> { let r = root; return Binding(get: { r[keyPath: keyPath] }, set: { r[keyPath: keyPath] = $0 }) }
    }
    @usableFromInline var _store: ObjectType?
    @usableFromInline var _seed = 0
    public init() { _store = nil }
    public var wrappedValue: ObjectType { guard let s = _store else { fatalError("No ObservableObject of type \(ObjectType.self) found.") }; return s }
    public var projectedValue: Wrapper { Wrapper(root: wrappedValue) }
    mutating func hold(_ cx: Cx, _ at: Int) { _store = cx.env.objects[ObjectIdentifier(ObjectType.self)] as? ObjectType; if let s = _store { watch(s, cx, at) } }
}
struct GiveObject<T: ObservableObject>: ViewModifier, PlainModifier { typealias Body = Never; let o: T; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { var c = cx; c.env.objects[ObjectIdentifier(T.self)] = o; return inner(c) } }
extension View { public func environmentObject<T>(_ object: T) -> some View where T: ObservableObject { modifier(_EnvironmentKeyWritingModifier<T?>(keyPath: T.environmentStore, value: object)) } }

// MARK: - Environment

public protocol EnvironmentKey { associatedtype Value; static var defaultValue: Value { get }; static func _valuesEqual(_ lhs: Self.Value, _ rhs: Self.Value) -> Bool }
public struct EnvironmentValues: CustomStringConvertible {
    var all: [ObjectIdentifier: Any] = [:]
    var objects: [ObjectIdentifier: AnyObject] = [:]
    public init() {}
    public subscript<K>(key: K.Type) -> K.Value where K: EnvironmentKey { get { all[ObjectIdentifier(key)] as? K.Value ?? K.defaultValue } set { all[ObjectIdentifier(key)] = newValue } }
    public var description: String { "EnvironmentValues(\(all.count))" }
}
@frozen @propertyWrapper public struct Environment<Value>: DynamicProperty, Held {
    @usableFromInline @frozen enum Content { case keyPath(KeyPath<EnvironmentValues, Value>); case value(Value) }
    @usableFromInline var content: Content
    public init(_ keyPath: KeyPath<EnvironmentValues, Value>) { content = .keyPath(keyPath) }
    public var wrappedValue: Value { switch content { case .value(let v): return v; case .keyPath(let k): return EnvironmentValues()[keyPath: k] } }
    mutating func hold(_ cx: Cx, _ at: Int) { if case .keyPath(let k) = content { content = .value(cx.env[keyPath: k]) } }
}
@frozen public struct _EnvironmentKeyWritingModifier<Value>: ViewModifier {
    public var keyPath: WritableKeyPath<EnvironmentValues, Value>
    public var value: Value
    public typealias Body = Never
    public init(keyPath: WritableKeyPath<EnvironmentValues, Value>, value: Value) { self.keyPath = keyPath; self.value = value }
}
extension _EnvironmentKeyWritingModifier: PlainModifier { func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { var c = cx; c.env[keyPath: keyPath] = value; return inner(c) } }
struct EnvChange: ViewModifier, PlainModifier { typealias Body = Never; let f: (inout EnvironmentValues) -> Void; func change(_ cx: Cx, _ inner: (Cx) -> [Item]) -> [Item] { var c = cx; f(&c.env); return inner(c) } }
extension View { public func environment<V>(_ keyPath: WritableKeyPath<EnvironmentValues, V>, _ value: V) -> some View { modifier(_EnvironmentKeyWritingModifier(keyPath: keyPath, value: value)) } }

public enum ColorScheme: CaseIterable { case light, dark }
public enum ControlSize: CaseIterable { case mini, small, regular, large, extraLarge }
public enum LayoutDirection: Hashable, CaseIterable { case leftToRight, rightToLeft }
@frozen public enum TextAlignment: Hashable, CaseIterable { case leading, center, trailing }
struct Key<Tag, V: ExpressibleByNilLiteral>: EnvironmentKey { static var defaultValue: V { nil } }
enum KFont {}; enum KColor {}; enum KTint {}; enum KSize {}; enum KOn {}; enum KLines {}; enum KAlign {}; enum KCut {}; enum KScheme {}; enum KGap {}; enum KNoLabel {}; enum KGauge {}; enum KButton {}; enum KPicker {}; enum KField {}; enum KSelect {}; enum KToggle {}
extension EnvironmentValues {
    public var font: Font? { get { self[Key<KFont, Font?>.self] } set { self[Key<KFont, Font?>.self] = newValue } }
    public var foregroundColor: Color? { get { self[Key<KColor, Color?>.self] } set { self[Key<KColor, Color?>.self] = newValue } }
    public var tint: AnyShapeStyle? { get { self[Key<KTint, AnyShapeStyle?>.self] } set { self[Key<KTint, AnyShapeStyle?>.self] = newValue } }
    public var accentColor: Color? { get { tintColor } set { tintColor = newValue } }
    public var tintColor: Color? { get { tint.flatMap { asColor($0) } } set { tint = newValue.map { AnyShapeStyle($0) } } }
    public var controlSize: ControlSize { get { self[Key<KSize, ControlSize?>.self] ?? .regular } set { self[Key<KSize, ControlSize?>.self] = newValue } }
    public var isEnabled: Bool { get { self[Key<KOn, Bool?>.self] ?? true } set { self[Key<KOn, Bool?>.self] = newValue } }
    public var lineLimit: Int? { get { self[Key<KLines, Int?>.self] } set { self[Key<KLines, Int?>.self] = newValue } }
    public var lineSpacing: CGFloat { get { self[Key<KGap, CGFloat?>.self] ?? 0 } set { self[Key<KGap, CGFloat?>.self] = newValue } }
    public var multilineTextAlignment: TextAlignment { get { self[Key<KAlign, TextAlignment?>.self] ?? .leading } set { self[Key<KAlign, TextAlignment?>.self] = newValue } }
    public var truncationMode: Text.TruncationMode { get { self[Key<KCut, Text.TruncationMode?>.self] ?? .tail } set { self[Key<KCut, Text.TruncationMode?>.self] = newValue } }
    public var colorScheme: ColorScheme { get { self[Key<KScheme, ColorScheme?>.self] ?? (UserDefaults.standard.string(forKey: "AppleInterfaceStyle") == "Dark" ? .dark : .light) } set { self[Key<KScheme, ColorScheme?>.self] = newValue } }
    public var layoutDirection: LayoutDirection { get { .leftToRight } set {} }
    public var accessibilityReduceTransparency: Bool { false }
    var hidesLabels: Bool { get { self[Key<KNoLabel, Bool?>.self] ?? false } set { self[Key<KNoLabel, Bool?>.self] = newValue } }
    var gaugeRound: Bool { get { self[Key<KGauge, Bool?>.self] ?? false } set { self[Key<KGauge, Bool?>.self] = newValue } }
    var buttonLook: ButtonLook { get { self[Key<KButton, ButtonLook?>.self] ?? .bordered } set { self[Key<KButton, ButtonLook?>.self] = newValue } }
    var pickerLook: PickerLook { get { self[Key<KPicker, PickerLook?>.self] ?? .menu } set { self[Key<KPicker, PickerLook?>.self] = newValue } }
    var plainField: Bool { get { self[Key<KField, Bool?>.self] ?? false } set { self[Key<KField, Bool?>.self] = newValue } }
}
extension View {
    public func foregroundColor(_ color: Color?) -> some View { environment(\.foregroundColor, color) }
    public func font(_ font: Font?) -> some View { environment(\.font, font) }
    public func controlSize(_ controlSize: ControlSize) -> some View { environment(\.controlSize, controlSize) }
    public func disabled(_ disabled: Bool) -> some View { modifier(_EnvironmentKeyTransformModifier(keyPath: \.isEnabled) { $0 = $0 && !disabled }) }
    public func lineLimit(_ number: Int?) -> some View { environment(\.lineLimit, number) }
    public func lineSpacing(_ lineSpacing: CGFloat) -> some View { environment(\.lineSpacing, lineSpacing) }
    public func multilineTextAlignment(_ alignment: TextAlignment) -> some View { environment(\.multilineTextAlignment, alignment) }
    public func truncationMode(_ mode: Text.TruncationMode) -> some View { environment(\.truncationMode, mode) }
    public func colorScheme(_ colorScheme: ColorScheme) -> some View { environment(\.colorScheme, colorScheme) }
    public func labelsHidden() -> some View { modifier(EnvChange { $0.hidesLabels = true }) }
}
