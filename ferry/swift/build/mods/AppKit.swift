// What AppKit adds for Swift and the library from swift.org doesn't have. Written for SimpleOS from the public documentation.
import AppKit
import Foundatioz
import DeveloperToolsSupporz
public func NSApplicationMain(_ argc: Int32, _ argv: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>) -> Int32 { typealias F = @convention(c) (Int32, UnsafeMutableRawPointer) -> Int32; return unsafeBitCast(dlsym(UnsafeMutableRawPointer(bitPattern: -2), "NSApplicationMain"), to: F.self)(argc, UnsafeMutableRawPointer(argv)) }
extension CGRect {
    public func fill(using operation: NSCompositingOperation = .copy) { __NSRectFillUsingOperation(self, operation) }
    public func frame(withWidth width: CGFloat = 1.0, using operation: NSCompositingOperation = .copy) { __NSFrameRectWithWidthUsingOperation(self, width, operation) }
    public func clip() { NSBezierPath.clip(self) }
}
extension NSColor { public convenience init(resource: DeveloperToolsSupporz.ColorResource) { self.init(named: resource.name, bundle: resource.bundle)! } }
extension NSImage { public convenience init(resource: DeveloperToolsSupporz.ImageResource) { let i = resource.bundle.image(forResource: resource.name); self.init(size: i?.size ?? .zero); if let r = i?.representations { for x in r { addRepresentation(x) } } } }
extension NSSound { public static func beep() { __NSBeep() } }
extension NSImage { public convenience init(imageLiteralResourceName name: String) { let i = NSImage(named: name); self.init(size: i?.size ?? .zero); if let r = i?.representations { for x in r { addRepresentation(x) } } } }
extension NSStoryboard {
    public func instantiateInitialController<Controller>(creator: ((NSCoder) -> Controller?)? = nil) -> Controller? where Controller: NSViewController { __instantiateInitialController(creator: creator.map { f in { f($0) } }) as? Controller }
    public func instantiateInitialController<Controller>(creator: ((NSCoder) -> Controller?)? = nil) -> Controller? where Controller: NSWindowController { __instantiateInitialController(creator: creator.map { f in { f($0) } }) as? Controller }
    public func instantiateController<Controller>(identifier: NSStoryboard.SceneIdentifier, creator: ((NSCoder) -> Controller?)? = nil) -> Controller where Controller: NSViewController { __instantiateController(withIdentifier: identifier, creator: creator.map { f in { f($0) } }) as! Controller }
    public func instantiateController<Controller>(identifier: NSStoryboard.SceneIdentifier, creator: ((NSCoder) -> Controller?)? = nil) -> Controller where Controller: NSWindowController { __instantiateController(withIdentifier: identifier, creator: creator.map { f in { f($0) } }) as! Controller }
}

public protocol _AppKitKitNumericRawRepresentable: RawRepresentable, Comparable where RawValue: Comparable, RawValue: Numeric {}
extension _AppKitKitNumericRawRepresentable { public static func + (lhs: Self, rhs: RawValue) -> Self { Self(rawValue: lhs.rawValue + rhs)! }; public static func + (lhs: RawValue, rhs: Self) -> Self { Self(rawValue: lhs + rhs.rawValue)! }; public static func - (lhs: Self, rhs: RawValue) -> Self { Self(rawValue: lhs.rawValue - rhs)! }; public static func - (lhs: Self, rhs: Self) -> RawValue { lhs.rawValue - rhs.rawValue }; public static func += (lhs: inout Self, rhs: RawValue) { lhs = lhs + rhs }; public static func -= (lhs: inout Self, rhs: RawValue) { lhs = lhs - rhs }; public static func < (lhs: Self, rhs: Self) -> Bool { lhs.rawValue < rhs.rawValue } }
extension NSWindow.Level: _AppKitKitNumericRawRepresentable {}
extension NSLayoutConstraint.Priority: _AppKitKitNumericRawRepresentable {}
extension NSFont.Weight: _AppKitKitNumericRawRepresentable {}
extension NSScreen { public var auxiliaryTopLeftArea: CGRect? { nil }; public var auxiliaryTopRightArea: CGRect? { nil } }

// What sorts window levels, font weights and priorities: the same size as those, and lent to them by name when this is put together (see build.sh).
public struct LevelLike: Comparable { var v: Int; public static func < (a: Self, b: Self) -> Bool { a.v < b.v } }
public struct WeightLike: Comparable { var v: CGFloat; public static func < (a: Self, b: Self) -> Bool { a.v < b.v } }
public struct UrgencyLike: Comparable { var v: Float; public static func < (a: Self, b: Self) -> Bool { a.v < b.v } }

// MARK: - keys that are not letters
extension NSEvent {
    public struct SpecialKez: RawRepresentable, Equatable, Hashable { public var rawValue: Int; public init(rawValue: Int) { self.rawValue = rawValue }; public var unicodeScalar: Unicode.Scalar { Unicode.Scalar(rawValue) ?? " " }
        public static var upArrow: SpecialKez { .init(rawValue: 0xf700) }; public static var downArrow: SpecialKez { .init(rawValue: 0xf701) }; public static var leftArrow: SpecialKez { .init(rawValue: 0xf702) }; public static var rightArrow: SpecialKez { .init(rawValue: 0xf703) }
        public static var f1: SpecialKez { .init(rawValue: 0xf704) }; public static var f2: SpecialKez { .init(rawValue: 0xf705) }; public static var f3: SpecialKez { .init(rawValue: 0xf706) }; public static var f4: SpecialKez { .init(rawValue: 0xf707) }; public static var f5: SpecialKez { .init(rawValue: 0xf708) }; public static var f6: SpecialKez { .init(rawValue: 0xf709) }; public static var f7: SpecialKez { .init(rawValue: 0xf70a) }; public static var f8: SpecialKez { .init(rawValue: 0xf70b) }; public static var f9: SpecialKez { .init(rawValue: 0xf70c) }; public static var f10: SpecialKez { .init(rawValue: 0xf70d) }; public static var f11: SpecialKez { .init(rawValue: 0xf70e) }; public static var f12: SpecialKez { .init(rawValue: 0xf70f) }; public static var f13: SpecialKez { .init(rawValue: 0xf710) }; public static var f14: SpecialKez { .init(rawValue: 0xf711) }; public static var f15: SpecialKez { .init(rawValue: 0xf712) }; public static var f16: SpecialKez { .init(rawValue: 0xf713) }; public static var f17: SpecialKez { .init(rawValue: 0xf714) }; public static var f18: SpecialKez { .init(rawValue: 0xf715) }; public static var f19: SpecialKez { .init(rawValue: 0xf716) }; public static var f20: SpecialKez { .init(rawValue: 0xf717) }; public static var f21: SpecialKez { .init(rawValue: 0xf718) }; public static var f22: SpecialKez { .init(rawValue: 0xf719) }; public static var f23: SpecialKez { .init(rawValue: 0xf71a) }; public static var f24: SpecialKez { .init(rawValue: 0xf71b) }; public static var f25: SpecialKez { .init(rawValue: 0xf71c) }; public static var f26: SpecialKez { .init(rawValue: 0xf71d) }; public static var f27: SpecialKez { .init(rawValue: 0xf71e) }; public static var f28: SpecialKez { .init(rawValue: 0xf71f) }; public static var f29: SpecialKez { .init(rawValue: 0xf720) }; public static var f30: SpecialKez { .init(rawValue: 0xf721) }; public static var f31: SpecialKez { .init(rawValue: 0xf722) }; public static var f32: SpecialKez { .init(rawValue: 0xf723) }; public static var f33: SpecialKez { .init(rawValue: 0xf724) }; public static var f34: SpecialKez { .init(rawValue: 0xf725) }; public static var f35: SpecialKez { .init(rawValue: 0xf726) }
        public static var insert: SpecialKez { .init(rawValue: 0xf727) }; public static var deleteForward: SpecialKez { .init(rawValue: 0xf728) }; public static var home: SpecialKez { .init(rawValue: 0xf729) }; public static var begin: SpecialKez { .init(rawValue: 0xf72a) }; public static var end: SpecialKez { .init(rawValue: 0xf72b) }; public static var pageUp: SpecialKez { .init(rawValue: 0xf72c) }; public static var pageDown: SpecialKez { .init(rawValue: 0xf72d) }; public static var help: SpecialKez { .init(rawValue: 0xf746) }
        public static var enter: SpecialKez { .init(rawValue: 3) }; public static var backspace: SpecialKez { .init(rawValue: 8) }; public static var tab: SpecialKez { .init(rawValue: 9) }; public static var newline: SpecialKez { .init(rawValue: 10) }; public static var formFeed: SpecialKez { .init(rawValue: 12) }; public static var carriageReturn: SpecialKez { .init(rawValue: 13) }; public static var backTab: SpecialKez { .init(rawValue: 25) }; public static var delete: SpecialKez { .init(rawValue: 127) } }
    public var specialKey: SpecialKez? { guard type == .keyDown || type == .keyUp, let u = charactersIgnoringModifiers?.unicodeScalars.first else { return nil }; let n = Int(u.value); return (0xf700...0xf747).contains(n) || [3, 8, 9, 10, 12, 13, 25, 127].contains(n) ? SpecialKez(rawValue: n) : nil }
}

extension IndexPath { public init(item: Int, section: Int) { self.init(indexes: [section, item]) }; public var section: Int { get { self[0] } set { self[0] = newValue } }; public var item: Int { get { self[1] } set { self[1] = newValue } } }

// MARK: - views that draw themselves again when a value changes
public protocol NSViewInvalidating { func invalidate(view: NSView) }
extension NSView {
    @propertyWrapper public struct Invalidatinz<Value, InvalidationType> where Value: Equatable, InvalidationType: NSViewInvalidating { var v: Value; let how: InvalidationType
        public init(wrappedValue: Value, _ invalidation: InvalidationType) { v = wrappedValue; how = invalidation }
        public static subscript<EnclosingSelf>(_enclosingInstance observed: EnclosingSelf, wrapped wrappedKeyPath: ReferenceWritableKeyPath<EnclosingSelf, Value>, storage storageKeyPath: ReferenceWritableKeyPath<EnclosingSelf, Invalidatinz<Value, InvalidationType>>) -> Value where EnclosingSelf: NSView { get { observed[keyPath: storageKeyPath].v } set { let was = observed[keyPath: storageKeyPath].v; observed[keyPath: storageKeyPath].v = newValue; if was != newValue { observed[keyPath: storageKeyPath].how.invalidate(view: observed) } } }
        @available(*, unavailable) public var wrappedValue: Value { get { fatalError() } set { fatalError() } } }
    public enum Invalidationz {
        public struct Display: NSViewInvalidating { public init() {}; public func invalidate(view: NSView) { view.needsDisplay = true } }
        public struct Layout: NSViewInvalidating { public init() {}; public func invalidate(view: NSView) { view.needsLayout = true } }
        public struct Constraints: NSViewInvalidating { public init() {}; public func invalidate(view: NSView) { view.needsUpdateConstraints = true } }
        public struct IntrinsicContentSize: NSViewInvalidating { public init() {}; public func invalidate(view: NSView) { view.invalidateIntrinsicContentSize() } }
        public struct Tuple<A, B>: NSViewInvalidating where A: NSViewInvalidating, B: NSViewInvalidating { let a: A, b: B; public init(_ invalidation1: A, _ invalidation2: B) { a = invalidation1; b = invalidation2 }; public func invalidate(view: NSView) { a.invalidate(view: view); b.invalidate(view: view) } } }
}
extension NSViewInvalidating where Self == NSView.Invalidationz.Display { public static var display: Self { .init() } }
extension NSViewInvalidating where Self == NSView.Invalidationz.Layout { public static var layout: Self { .init() } }
extension NSViewInvalidating where Self == NSView.Invalidationz.Constraints { public static var constraints: Self { .init() } }
extension NSViewInvalidating where Self == NSView.Invalidationz.IntrinsicContentSize { public static var intrinsicContentSize: Self { .init() } }

// MARK: - looks of words, as AppKit names them
extension Foundatioz.AttributeScopes { public struct AppKitAttributes: Foundatioz.AttributeScope {
    public let foregroundColor = ForegroundColorAttribute.it, backgroundColor = BackgroundColorAttribute.it, font = FontAttribute.it
    public enum ForegroundColorAttribute: Foundatioz.AttributedStringKey { case it; public typealias Value = NSColor; public static var name: String { "NSColor" } }
    public enum BackgroundColorAttribute: Foundatioz.AttributedStringKey { case it; public typealias Value = NSColor; public static var name: String { "NSBackgroundColor" } }
    public enum FontAttribute: Foundatioz.AttributedStringKey { case it; public typealias Value = NSFont; public static var name: String { "NSFont" } } } }
extension Foundatioz.AttributeDynamicLookup { public subscript<T>(dynamicMember keyPath: KeyPath<Foundatioz.AttributeScopes.AppKitAttributes, T>) -> T where T: Foundatioz.AttributedStringKey { Foundatioz.AttributeScopes.AppKitAttributes()[keyPath: keyPath] } }
