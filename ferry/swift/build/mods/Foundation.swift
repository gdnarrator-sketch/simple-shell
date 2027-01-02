import Foundation
import CoreGraphics
@_silgen_name("$s10Foundation4DateV3nowACvgZ") public func _dateNow() -> Date { Date() }
extension FileHandle { @_silgen_name("$sSo12NSFileHandleC10FoundationE4read9upToCountAC4DataVSgSi_tKF") public func read_(upToCount count: Int) throws -> Data? { let d = readData(ofLength: count); return d.isEmpty ? nil : d } }

// MARK: - what sorts (macOS 12)
@frozen public enum SortOrder: Hashable, Codable, Sendable { case forward; case reverse }
public protocol SortComparator<Compared>: Hashable { associatedtype Compared; func compare(_ lhs: Compared, _ rhs: Compared) -> ComparisonResult; var order: SortOrder { get set } }
private func turned(_ r: ComparisonResult, _ o: SortOrder) -> ComparisonResult { o == .forward ? r : r == .orderedAscending ? .orderedDescending : r == .orderedDescending ? .orderedAscending : .orderedSame }
private func plain<T: Comparable>(_ a: T, _ b: T) -> ComparisonResult { a < b ? .orderedAscending : b < a ? .orderedDescending : .orderedSame }
extension Never: SortComparator { public typealias Compared = Never; public func compare(_ lhs: Never, _ rhs: Never) -> ComparisonResult {}; public var order: SortOrder { get { switch self {} } set {} } }
public struct ComparableComparator<Compared>: SortComparator where Compared: Comparable { public var order: SortOrder; public init(order: SortOrder = .forward) { self.order = order }; public func compare(_ lhs: Compared, _ rhs: Compared) -> ComparisonResult { turned(plain(lhs, rhs), order) } }
public struct KeyPathComparator<Compared>: SortComparator {
    public let keyPath: PartialKeyPath<Compared>
    public var order: SortOrder
    let how: (Compared, Compared) -> ComparisonResult
    public init<Value>(_ keyPath: KeyPath<Compared, Value>, order: SortOrder = .forward) where Value: Comparable { self.keyPath = keyPath; self.order = order; how = { plain($0[keyPath: keyPath], $1[keyPath: keyPath]) } }
    public init<Value>(_ keyPath: KeyPath<Compared, Value?>, order: SortOrder = .forward) where Value: Comparable { self.keyPath = keyPath; self.order = order; how = { a, b in switch (a[keyPath: keyPath], b[keyPath: keyPath]) { case (nil, nil): return .orderedSame; case (nil, _): return .orderedAscending; case (_, nil): return .orderedDescending; case let (x?, y?): return plain(x, y) } } }
    public init<Value, Comparator>(_ keyPath: KeyPath<Compared, Value>, comparator: Comparator) where Value == Comparator.Compared, Comparator: SortComparator { self.keyPath = keyPath; order = comparator.order; var c = comparator; c.order = .forward; how = { c.compare($0[keyPath: keyPath], $1[keyPath: keyPath]) } }
    public init<Value, Comparator>(_ keyPath: KeyPath<Compared, Value>, comparator: Comparator, order: SortOrder) where Value == Comparator.Compared, Comparator: SortComparator { self.keyPath = keyPath; self.order = order; how = { comparator.compare($0[keyPath: keyPath], $1[keyPath: keyPath]) } }
    public func compare(_ lhs: Compared, _ rhs: Compared) -> ComparisonResult { turned(how(lhs, rhs), order) }
    public static func == (a: Self, b: Self) -> Bool { a.keyPath == b.keyPath && a.order == b.order }
    public func hash(into h: inout Hasher) { h.combine(keyPath); h.combine(order) }
}
extension String {
    public struct StandardComparatoz: SortComparator { enum Kind { case localizedStandard, localized, lexical }; let kind: Kind; public var order: SortOrder
        public static let localizedStandard = StandardComparatoz(kind: .localizedStandard, order: .forward), localized = StandardComparatoz(kind: .localized, order: .forward), lexical = StandardComparatoz(kind: .lexical, order: .forward)
        init(kind: Kind, order: SortOrder) { self.kind = kind; self.order = order }; public init(_ base: StandardComparatoz, order: SortOrder = .forward) { kind = base.kind; self.order = order }
        public func compare(_ lhs: String, _ rhs: String) -> ComparisonResult { turned(kind == .lexical ? plain(lhs, rhs) : kind == .localized ? (lhs as NSString).localizedCompare(rhs) : (lhs as NSString).localizedStandardCompare(rhs), order) } }
}
extension SortComparator where Self == String.StandardComparatoz { public static var localizedStandard: String.StandardComparatoz { .localizedStandard }; public static var localized: String.StandardComparatoz { .localized } }
extension Sequence {
    public func sorted<Comparator>(using comparator: Comparator) -> [Element] where Comparator: SortComparator, Element == Comparator.Compared { sorted { comparator.compare($0, $1) == .orderedAscending } }
    public func sorted<S, Comparator>(using comparators: S) -> [Element] where S: Sequence, Comparator: SortComparator, Comparator == S.Element, Element == Comparator.Compared { let l = Array(comparators); return sorted { a, b in for c in l { let r = c.compare(a, b); if r != .orderedSame { return r == .orderedAscending } }; return false } }
}
extension MutableCollection where Self: RandomAccessCollection {
    public mutating func sort<Comparator>(using comparator: Comparator) where Comparator: SortComparator, Element == Comparator.Compared { sort { comparator.compare($0, $1) == .orderedAscending } }
    public mutating func sort<S, Comparator>(using comparators: S) where S: Sequence, Comparator: SortComparator, Comparator == S.Element, Element == Comparator.Compared { let l = Array(comparators); sort { a, b in for c in l { let r = c.compare(a, b); if r != .orderedSame { return r == .orderedAscending } }; return false } }
}

// MARK: - text with looks (macOS 12), as far as it is a holder of one
@dynamicMemberLookup public struct AttributedString: Hashable, ExpressibleByStringLiteral, CustomStringConvertible {
    var s: NSAttributedString
    public init() { s = NSAttributedString() }
    public init(_ string: String) { s = NSAttributedString(string: string) }
    public init(_ nsStr: NSAttributedString) { s = nsStr }
    public init(stringLiteral value: String) { s = NSAttributedString(string: value) }
    public var description: String { s.string }
    public static func + (a: AttributedString, b: AttributedString) -> AttributedString { let m = NSMutableAttributedString(attributedString: a.s); m.append(b.s); return AttributedString(m) }
    public static func += (a: inout AttributedString, b: AttributedString) { a = a + b }
    public struct MarkdownParsingOptions: Sendable {
        public enum InterpretedSyntax: Equatable, Hashable, Codable, Sendable { case full; case inlineOnly; case inlineOnlyPreservingWhitespace }
        public enum FailurePolicy: Equatable, Hashable, Codable, Sendable { case throwError; case returnPartiallyParsedIfPossible }
        public var allowsExtendedAttributes: Bool, interpretedSyntax: InterpretedSyntax, failurePolicy: FailurePolicy, languageCode: String?
        public init(allowsExtendedAttributes: Bool = false, interpretedSyntax: InterpretedSyntax = .full, failurePolicy: FailurePolicy = .throwError, languageCode: String? = nil) { self.allowsExtendedAttributes = allowsExtendedAttributes; self.interpretedSyntax = interpretedSyntax; self.failurePolicy = failurePolicy; self.languageCode = languageCode }
    }
    /// The marks for bold, italic, code and links are taken out; what they stand for is kept where a plain text can show it.
    @_silgen_name("$s10Foundation16AttributedStringV8markdown7options7baseURLACSS_AC22MarkdownParsingOptionsVAA0G0VSgtKcfC") public init(markdown: String, options: MarkdownParsingOptions, baseURL: URL?) throws {
        var t = markdown; for (a, b) in [("\\[([^\\]]*)\\]\\([^)]*\\)", "$1"), ("\\*\\*([^*]+)\\*\\*", "$1"), ("__([^_]+)__", "$1"), ("\\*([^*\n]+)\\*", "$1"), ("`([^`]*)`", "$1")] { t = t.replacingOccurrences(of: a, with: b, options: .regularExpression) }
        s = NSAttributedString(string: t)
    }
    public subscript(dynamicMember key: KeyPath<NSAttributedString, Int>) -> Int { s[keyPath: key] }
}
extension NSAttributedString { public convenience init(_ attrStr: AttributedString) { self.init(attributedString: attrStr.s) } }

// MARK: - asking the net, the newer way (macOS 12)
extension URLSession {
    @_silgen_name("$sSo12NSURLSessionC10FoundationE4data3for8delegateAC4DataV_So13NSURLResponseCtAC10URLRequestV_So0A12TaskDelegate_pSgtYaKF") public func data_(for request: URLRequest, delegate: URLSessionTaskDelegate?) async throws -> (Data, URLResponse) {
        try await withCheckedThrowingContinuation { c in dataTask(with: request) { d, r, e in if let r = r { c.resume(returning: (d ?? Data(), r)) } else { c.resume(throwing: e ?? URLError(.unknown)) } }.resume() }
    }
}

// MARK: - words in the reader's language (macOS 12)
public protocol _FormatSpecifiable: Equatable { associatedtype _Arz: CVarArg; var _arg: _Arz { get }; var _specifier: String { get } }
extension Int: _FormatSpecifiable { public typealias _Arz = Int; public var _arg: Int { self }; public var _specifier: String { "%lld" } }
extension Int8: _FormatSpecifiable { public typealias _Arz = Int32; public var _arg: Int32 { Int32(self) }; public var _specifier: String { "%d" } }
extension Int16: _FormatSpecifiable { public typealias _Arz = Int32; public var _arg: Int32 { Int32(self) }; public var _specifier: String { "%d" } }
extension Int32: _FormatSpecifiable { public typealias _Arz = Int32; public var _arg: Int32 { self }; public var _specifier: String { "%d" } }
extension Int64: _FormatSpecifiable { public typealias _Arz = Int64; public var _arg: Int64 { self }; public var _specifier: String { "%lld" } }
extension UInt: _FormatSpecifiable { public typealias _Arz = UInt; public var _arg: UInt { self }; public var _specifier: String { "%llu" } }
extension UInt8: _FormatSpecifiable { public typealias _Arz = UInt32; public var _arg: UInt32 { UInt32(self) }; public var _specifier: String { "%u" } }
extension UInt16: _FormatSpecifiable { public typealias _Arz = UInt32; public var _arg: UInt32 { UInt32(self) }; public var _specifier: String { "%u" } }
extension UInt32: _FormatSpecifiable { public typealias _Arz = UInt32; public var _arg: UInt32 { self }; public var _specifier: String { "%u" } }
extension UInt64: _FormatSpecifiable { public typealias _Arz = UInt64; public var _arg: UInt64 { self }; public var _specifier: String { "%llu" } }
extension Float: _FormatSpecifiable { public typealias _Arz = Float; public var _arg: Float { self }; public var _specifier: String { "%f" } }
extension Double: _FormatSpecifiable { public typealias _Arz = Double; public var _arg: Double { self }; public var _specifier: String { "%lf" } }
extension CGFloat: _FormatSpecifiable { public typealias _Arz = CGFloat; public var _arg: CGFloat { self }; public var _specifier: String { "%lf" } }
private func told(_ f: Formatter?, _ v: Any) -> String { f?.string(for: v) ?? "\(v)" }
extension String {
    public struct LocalizationValuz: Equatable, ExpressibleByStringInterpolation {
        var key: String, more: [CVarArg]
        public init(_ value: String) { key = value; more = [] }
        public init(stringLiteral value: String) { key = value; more = [] }
        public init(stringInterpolation: StringInterpolation) { key = stringInterpolation.key; more = stringInterpolation.more }
        public static func == (a: Self, b: Self) -> Bool { a.key == b.key && "\(a.more)" == "\(b.more)" }
        func said(_ table: String?, _ bundle: Bundle?, _ locale: Locale) -> String { let f = (bundle ?? .main).localizedString(forKey: key, value: key, table: table); return more.isEmpty ? f.replacingOccurrences(of: "%%", with: "%") : String(format: f, locale: locale, arguments: more) }
        public struct StringInterpolation: StringInterpolationProtocol {
            var key = "", more: [CVarArg] = []
            public init(literalCapacity: Int, interpolationCount: Int) {}
            public mutating func appendLiteral(_ literal: String) { key += literal.replacingOccurrences(of: "%", with: "%%") }
            public mutating func appendInterpolation(_ string: String) { key += "%@"; more.append(string as NSString) }
            public mutating func appendInterpolation(_ string: Substring) { key += "%@"; more.append(String(string) as NSString) }
            public mutating func appendInterpolation<Subject>(_ subject: Subject, formatter: Formatter? = nil) where Subject: ReferenceConvertible { key += "%@"; more.append(told(formatter, subject) as NSString) }
            public mutating func appendInterpolation<Subject>(_ subject: Subject, formatter: Formatter? = nil) where Subject: NSObject { key += "%@"; more.append(told(formatter, subject) as NSString) }
            public mutating func appendInterpolation<T>(_ value: T) where T: _FormatSpecifiable { key += value._specifier; more.append(value._arg) }
            public mutating func appendInterpolation<T>(_ value: T, specifier: String) where T: _FormatSpecifiable { key += specifier; more.append(value._arg) }
            public mutating func appendInterpolation(_ string: AttributedString) { key += "%@"; more.append(string.s.string as NSString) }
            public mutating func appendInterpolation(_ resource: LocalizedStringResource) { key += "%@"; more.append(resource.said as NSString) }
        }
    }
    public init(localized keyAndValue: LocalizationValuz, table: String? = nil, bundle: Bundle? = nil, locale: Locale = .current, comment: StaticString? = nil) { self = keyAndValue.said(table, bundle, locale) }
    public init(localized key: StaticString, defaultValue: LocalizationValuz, table: String? = nil, bundle: Bundle? = nil, locale: Locale = .current, comment: StaticString? = nil) { let k = "\(key)", v = (bundle ?? .main).localizedString(forKey: k, value: "\u{1}", table: table); self = v == "\u{1}" ? defaultValue.said(table, bundle, locale) : defaultValue.more.isEmpty ? v : String(format: v, locale: locale, arguments: defaultValue.more) }
    public init(localized resource: LocalizedStringResource) { self = resource.said }
}
public struct LocalizedStringResource: Equatable, ExpressibleByStringInterpolation, CustomLocalizedStringResourceConvertible {
    public enum BundleDescription { case main; case forClass(AnyClass); case atURL(URL) }
    public let key: String; public let defaultValue: String.LocalizationValuz; public let table: String?; public var locale: Locale; public let bundle: BundleDescription
    var said: String { let b: Bundle?; switch bundle { case .main: b = .main; case .forClass(let c): b = Bundle(for: c); case .atURL(let u): b = Bundle(url: u) }; return key == defaultValue.key ? defaultValue.said(table, b, locale) : { let v = (b ?? .main).localizedString(forKey: key, value: "\u{1}", table: table); return v == "\u{1}" ? defaultValue.said(table, b, locale) : defaultValue.more.isEmpty ? v : String(format: v, locale: locale, arguments: defaultValue.more) }() }
    public init(_ keyAndValue: String.LocalizationValuz, table: String? = nil, locale: Locale = .current, bundle: BundleDescription = .main, comment: StaticString? = nil) { key = keyAndValue.key; defaultValue = keyAndValue; self.table = table; self.locale = locale; self.bundle = bundle }
    public init(_ key: StaticString, defaultValue: String.LocalizationValuz, table: String? = nil, locale: Locale = .current, bundle: BundleDescription = .main, comment: StaticString? = nil) { self.key = "\(key)"; self.defaultValue = defaultValue; self.table = table; self.locale = locale; self.bundle = bundle }
    public init(stringLiteral value: String) { self.init(String.LocalizationValuz(stringLiteral: value)) }
    public init(stringInterpolation: String.LocalizationValuz.StringInterpolation) { self.init(String.LocalizationValuz(stringInterpolation: stringInterpolation)) }
    public static func == (a: Self, b: Self) -> Bool { a.key == b.key && a.defaultValue == b.defaultValue && a.table == b.table }
    public var localizedStringResource: LocalizedStringResource { self }
}
public protocol CustomLocalizedStringResourceConvertible { var localizedStringResource: LocalizedStringResource { get } }
extension UndoManager { public func _setActionNameLocalizedStringResource(_ r: LocalizedStringResource?) { setActionName(r?.said ?? "") } }
extension AttributedString {
    public init(localized resource: LocalizedStringResource) { self.init(resource.said) }
    public init(localized key: String.LocalizationValuz, options: Int = 0, table: String? = nil, bundle: Bundle? = nil, locale: Locale? = nil, comment: StaticString? = nil) { self.init(key.said(table, bundle, locale ?? .current)) }
    public struct CharacterView: BidirectionalCollection { var s: String; public var startIndex: Index { .init(i: s.startIndex) }; public var endIndex: Index { .init(i: s.endIndex) }; public func index(after i: Index) -> Index { .init(i: s.index(after: i.i)) }; public func index(before i: Index) -> Index { .init(i: s.index(before: i.i)) }; public subscript(i: Index) -> Character { s[i.i] } }
    public struct Index: Comparable, Hashable { let i: String.Index; public static func < (a: Index, b: Index) -> Bool { a.i < b.i } }
    public var characters: CharacterView { .init(s: s.string) }
}

// MARK: - numbers and days as text (macOS 12)
public protocol FormatStyle<FormatInput, FormatOutput>: Decodable, Encodable, Hashable { associatedtype FormatInput; associatedtype FormatOutput; func format(_ value: FormatInput) -> FormatOutput; func locale(_ locale: Locale) -> Self }
extension FormatStyle { public func locale(_ locale: Locale) -> Self { self } }
public protocol ParseStrategy<ParseInput, ParseOutput>: Decodable, Encodable, Hashable { associatedtype ParseInput; associatedtype ParseOutput; func parse(_ value: ParseInput) throws -> ParseOutput }
public protocol ParseableFormatStyle: FormatStyle { associatedtype Strategy: ParseStrategy where Strategy.ParseInput == FormatOutput, Strategy.ParseOutput == FormatInput; var parseStrategy: Strategy { get } }
private func number(_ l: Locale, _ set: (NumberFormatter) -> Void) -> NumberFormatter { let f = NumberFormatter(); f.numberStyle = .decimal; f.locale = l; set(f); return f }
public struct NumberFormatStyleConfiguration {
    public struct Precision: Codable, Hashable { var low: Int?, high: Int?, whole: Int?; public static func fractionLength(_ length: Int) -> Precision { .init(low: length, high: length) }; public static func fractionLength<R>(_ limits: R) -> Precision where R: RangeExpression, R.Bound == Int { let r = limits.relative(to: 0..<20); return .init(low: r.lowerBound, high: r.upperBound - 1) }
        public static func integerLength(_ length: Int) -> Precision { .init(whole: length) }; public static func integerAndFractionLength(integer: Int, fraction: Int) -> Precision { .init(low: fraction, high: fraction, whole: integer) }; public static func significantDigits(_ digits: Int) -> Precision { .init(high: digits) } }
    public struct Grouping: Codable, Hashable { var on: Bool; public static var automatic: Grouping { .init(on: true) }; public static var never: Grouping { .init(on: false) } }
    struct Kept: Codable, Hashable { var p: Precision?, g: Grouping?, percent = false, locale = Locale.autoupdatingCurrent, scale = 1.0
        func text(_ n: NSNumber, _ deep: Int) -> String { let f = number(locale) { if percent { $0.numberStyle = .percent; $0.multiplier = 100 }; $0.maximumFractionDigits = deep; if let g = g { $0.usesGroupingSeparator = g.on }; if let p = p { if let l = p.low { $0.minimumFractionDigits = l }; if let h = p.high { $0.maximumFractionDigits = h }; if let w = p.whole { $0.minimumIntegerDigits = w } } }; return f.string(from: n) ?? "\(n)" }
        func back(_ s: String) -> Double? { let t = s.trimmingCharacters(in: CharacterSet(charactersIn: " %\u{a0}")); guard let v = number(locale, { $0.isLenient = true }).number(from: t)?.doubleValue else { return nil }; return percent ? v / 100 : v } }
}
private struct NotANumber: LocalizedError { var errorDescription: String? { "The value is not a number." } }
public struct IntegerFormatStyle<Value>: FormatStyle where Value: BinaryInteger { var k = NumberFormatStyleConfiguration.Kept()
    public var locale: Locale { get { k.locale } set { k.locale = newValue } }
    public init(locale: Locale = .autoupdatingCurrent) { k.locale = locale }
    public func format(_ value: Value) -> String { k.text(NSNumber(value: Int64(clamping: value)), 0) }
    public func locale(_ locale: Locale) -> Self { var s = self; s.k.locale = locale; return s }
    public func grouping(_ group: NumberFormatStyleConfiguration.Grouping) -> Self { var s = self; s.k.g = group; return s }
    public func precision(_ p: NumberFormatStyleConfiguration.Precision) -> Self { var s = self; s.k.p = p; return s }
    public static var number: Self { .init() } }
public struct IntegerParseStrategy<Format>: ParseStrategy where Format: FormatStyle, Format.FormatInput: BinaryInteger { public var formatStyle: Format; public var lenient: Bool; public func parse(_ value: String) throws -> Format.FormatInput { guard let v = NumberFormatStyleConfiguration.Kept().back(value), let n = Format.FormatInput(exactly: v.rounded()) else { throw NotANumber() }; return n } }
extension IntegerFormatStyle: ParseableFormatStyle { public var parseStrategy: IntegerParseStrategy<Self> { .init(formatStyle: self, lenient: true) } }
public struct FloatingPointFormatStyle<Value>: FormatStyle where Value: BinaryFloatingPoint { var k = NumberFormatStyleConfiguration.Kept()
    public var locale: Locale { get { k.locale } set { k.locale = newValue } }
    public init(locale: Locale = .autoupdatingCurrent) { k.locale = locale }
    public func format(_ value: Value) -> String { k.text(NSNumber(value: Double(value)), 6) }
    public func locale(_ locale: Locale) -> Self { var s = self; s.k.locale = locale; return s }
    public func grouping(_ group: NumberFormatStyleConfiguration.Grouping) -> Self { var s = self; s.k.g = group; return s }
    public func precision(_ p: NumberFormatStyleConfiguration.Precision) -> Self { var s = self; s.k.p = p; return s }
    public struct Percent: FormatStyle { public func rounded(rule: FloatingPointRoundingRule = .toNearestOrEven, increment: Double? = nil) -> Self { var s = self; if s.k.p == nil { s.k.p = .fractionLength(0) }; return s }; var k = NumberFormatStyleConfiguration.Kept(percent: true); public init(locale: Locale = .autoupdatingCurrent) { k.locale = locale }; public func format(_ value: Value) -> String { k.text(NSNumber(value: Double(value)), 0) }; public func locale(_ locale: Locale) -> Self { var s = self; s.k.locale = locale; return s }; public func precision(_ p: NumberFormatStyleConfiguration.Precision) -> Self { var s = self; s.k.p = p; return s } } }
public struct FloatingPointParseStrategy<Format>: ParseStrategy where Format: FormatStyle, Format.FormatInput: BinaryFloatingPoint { public var formatStyle: Format; public var lenient: Bool; public func parse(_ value: String) throws -> Format.FormatInput { guard let v = NumberFormatStyleConfiguration.Kept().back(value) else { throw NotANumber() }; return Format.FormatInput(v) } }
extension FloatingPointFormatStyle: ParseableFormatStyle { public var parseStrategy: FloatingPointParseStrategy<Self> { .init(formatStyle: self, lenient: true) } }
extension FormatStyle where Self == IntegerFormatStyle<Int> { public static var number: Self { .init() } }
extension FormatStyle where Self == FloatingPointFormatStyle<Double> { public static var number: Self { .init() } }
extension FormatStyle where Self == FloatingPointFormatStyle<Float> { public static var number: Self { .init() } }
extension FormatStyle where Self == FloatingPointFormatStyle<Double>.Percent { public static var percent: Self { .init() } }
extension BinaryInteger { public func formatted() -> String { IntegerFormatStyle<Self>().format(self) }; public func formatted<S>(_ format: S) -> S.FormatOutput where S: FormatStyle, Self == S.FormatInput { format.format(self) } }
extension BinaryFloatingPoint { public func formatted() -> String { FloatingPointFormatStyle<Self>().format(self) }; public func formatted<S>(_ format: S) -> S.FormatOutput where S: FormatStyle, Self == S.FormatInput { format.format(self) } }
extension Date {
    public struct FormatStylf: Foundatioz.FormatStyle {
        public struct DateStyle: Codable, Hashable { let n: Int; public static let omitted = DateStyle(n: 0), numeric = DateStyle(n: 1), abbreviated = DateStyle(n: 2), long = DateStyle(n: 3), complete = DateStyle(n: 4) }
        public struct TimeStyle: Codable, Hashable { let n: Int; public static let omitted = TimeStyle(n: 0), shortened = TimeStyle(n: 1), standard = TimeStyle(n: 2), complete = TimeStyle(n: 3) }
        var d: DateStyle?, t: TimeStyle?, parts = ""; public var locale: Locale; public var timeZone: TimeZone; public var calendar: Calendar
        public init(date: DateStyle? = nil, time: TimeStyle? = nil, locale: Locale = .autoupdatingCurrent, calendar: Calendar = .autoupdatingCurrent, timeZone: TimeZone = .autoupdatingCurrent) { d = date; t = time; self.locale = locale; self.calendar = calendar; self.timeZone = timeZone }
        public func format(_ value: Date) -> String { let f = DateFormatter(); f.locale = locale; f.timeZone = timeZone; f.calendar = calendar; if !parts.isEmpty { f.setLocalizedDateFormatFromTemplate(parts); return f.string(from: value) }; let both = d == nil && t == nil; f.dateStyle = both ? .short : [.none, .short, .medium, .long, .full][d?.n ?? 0]; f.timeStyle = both ? .short : [.none, .short, .medium, .long][t?.n ?? 0]; return f.string(from: value) }
        public func locale(_ locale: Locale) -> Self { var s = self; s.locale = locale; return s }
    }
    public func formatted(date: FormatStylf.DateStyle, time: FormatStylf.TimeStyle) -> String { FormatStylf(date: date, time: time).format(self) }
    public func formatted() -> String { FormatStylf().format(self) }
    public func formatted<F>(_ format: F) -> F.FormatOutput where F: Foundatioz.FormatStyle, F.FormatInput == Date { format.format(self) }
}
extension FormatStyle where Self == Date.FormatStylf { public static var dateTime: Self { .init() } }

// MARK: - places of files (macOS 13)
extension URL {
    public enum DirectoryHinz { case isDirectory, notDirectory, checkFileSystem, inferFromPath }
    public init(filePath path: String, directoryHint: DirectoryHinz = .inferFromPath, relativeTo base: URL? = nil) { let p = (path as NSString).expandingTildeInPath; switch directoryHint { case .isDirectory: self = URL(fileURLWithPath: p, isDirectory: true, relativeTo: base); case .notDirectory: self = URL(fileURLWithPath: p, isDirectory: false, relativeTo: base); case .checkFileSystem: self = URL(fileURLWithPath: p, relativeTo: base); case .inferFromPath: self = URL(fileURLWithPath: p, isDirectory: path.hasSuffix("/"), relativeTo: base) } }
    public func appending<S>(path: S, directoryHint: DirectoryHinz = .inferFromPath) -> URL where S: StringProtocol { let p = String(path); switch directoryHint { case .isDirectory: return appendingPathComponent(p, isDirectory: true); case .checkFileSystem: return appendingPathComponent(p); case .notDirectory: return appendingPathComponent(p, isDirectory: false); case .inferFromPath: return appendingPathComponent(p, isDirectory: p.hasSuffix("/")) } }
    public func appending<S>(component: S, directoryHint: DirectoryHinz = .inferFromPath) -> URL where S: StringProtocol { appending(path: component, directoryHint: directoryHint) }
    public mutating func append<S>(path: S, directoryHint: DirectoryHinz = .inferFromPath) where S: StringProtocol { self = appending(path: path, directoryHint: directoryHint) }
    public mutating func append<S>(component: S, directoryHint: DirectoryHinz = .inferFromPath) where S: StringProtocol { self = appending(path: component, directoryHint: directoryHint) }
    public func appending(queryItems: [URLQueryItem]) -> URL { guard var c = URLComponents(url: self, resolvingAgainstBaseURL: true) else { return self }; c.queryItems = (c.queryItems ?? []) + queryItems; return c.url ?? self }
    public func path(percentEncoded: Bool = true) -> String { let p = hasDirectoryPath && !path.hasSuffix("/") ? path + "/" : path; return percentEncoded ? p.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? p : p }
    public func host(percentEncoded: Bool = true) -> String? { host }
    public func query(percentEncoded: Bool = true) -> String? { percentEncoded ? query : query?.removingPercentEncoding }
    private static func at(_ d: FileManager.SearchPathDirectory) -> URL { FileManager.default.urls(for: d, in: d == .applicationDirectory ? .localDomainMask : .userDomainMask).first ?? URL(fileURLWithPath: NSHomeDirectory(), isDirectory: true) }
    public static var homeDirectory: URL { URL(fileURLWithPath: NSHomeDirectory(), isDirectory: true) }; public static var temporaryDirectory: URL { URL(fileURLWithPath: NSTemporaryDirectory(), isDirectory: true) }; public static func currentDirectory() -> URL { URL(fileURLWithPath: FileManager.default.currentDirectoryPath, isDirectory: true) }
    public static var applicationSupportDirectory: URL { at(.applicationSupportDirectory) }; public static var documentsDirectory: URL { at(.documentDirectory) }; public static var cachesDirectory: URL { at(.cachesDirectory) }; public static var libraryDirectory: URL { at(.libraryDirectory) }; public static var downloadsDirectory: URL { at(.downloadsDirectory) }; public static var desktopDirectory: URL { at(.desktopDirectory) }; public static var applicationDirectory: URL { at(.applicationDirectory) }; public static var picturesDirectory: URL { at(.picturesDirectory) }; public static var moviesDirectory: URL { at(.moviesDirectory) }; public static var musicDirectory: URL { at(.musicDirectory) }; public static var userDirectory: URL { at(.userDirectory) }
}
extension Locale { public struct Regiom: Hashable, Codable { public let identifier: String; public init(_ identifier: String) { self.identifier = identifier } }; public var region: Regiom? { regionCode.map { Regiom($0) } }
    public struct LanguageCodf: Hashable, Codable { public let identifier: String; public init(_ identifier: String) { self.identifier = identifier } }; public struct Languagf: Hashable, Codable { public var languageCode: LanguageCodf?; public var region: Regiom?; public var minimalIdentifier: String { languageCode?.identifier ?? "en" } }; public var language: Languagf { .init(languageCode: languageCode.map { LanguageCodf($0) }, region: region) } }
extension FileHandle { public func readToEnd() throws -> Data? { let d = readDataToEndOfFile(); return d.isEmpty ? nil : d } }
extension URLSession { public func data(from url: URL, delegate: URLSessionTaskDelegate? = nil) async throws -> (Data, URLResponse) { try await data_(for: URLRequest(url: url), delegate: delegate) } }
extension CGPath { public func union(_ other: CGPath, using rule: CGPathFillRule = .winding) -> CGPath { let p = CGMutablePath(); p.addPath(self); p.addPath(other); return p } }

// MARK: - notes one after the other (macOS 12)
extension NotificationCenter {
    public final class Notificationz: AsyncSequence, @unchecked Sendable { public typealias Element = Notification; public typealias AsyncIterator = Iterator
        let c: NotificationCenter, name: Notification.Name; weak var from: AnyObject?; init(_ c: NotificationCenter, _ n: Notification.Name, _ o: AnyObject?) { self.c = c; name = n; from = o }
        public struct Iterator: AsyncIteratorProtocol { var i: AsyncStream<Notification>.Iterator; public mutating func next() async -> Notification? { await i.next() } }
        public func makeAsyncIterator() -> Iterator { let c = c, s = AsyncStream<Notification> { k in let o = c.addObserver(forName: name, object: from, queue: nil) { k.yield($0) }; k.onTermination = { _ in c.removeObserver(o) } }; return Iterator(i: s.makeAsyncIterator()) } }
    public func notifications(named name: Notification.Name, object: AnyObject? = nil) -> Notificationz { Notificationz(self, name, object) }
}
extension AttributedString {
    public struct FormattingOptions: OptionSet { public let rawValue: UInt; public init(rawValue: UInt) { self.rawValue = rawValue }; public static let applyReplacementIndexAttribute = FormattingOptions(rawValue: 1) }
    public init(localized key: StaticString, defaultValue: String.LocalizationValuz, options: FormattingOptions = [], table: String? = nil, bundle: Bundle? = nil, locale: Locale? = nil, comment: StaticString? = nil) { self.init(String(localized: key, defaultValue: defaultValue, table: table, bundle: bundle, locale: locale ?? .current)) }
    public init(localized key: String.LocalizationValuz, options: FormattingOptions, table: String? = nil, bundle: Bundle? = nil, locale: Locale? = nil, comment: StaticString? = nil) { self.init(key.said(table, bundle, locale ?? .current)) }
}
extension FloatingPointFormatStyle.Percent: ParseableFormatStyle { public var parseStrategy: FloatingPointParseStrategy<Self> { .init(formatStyle: self, lenient: true) } }
extension NumberFormatStyleConfiguration.Precision { public static func integerAndFractionLength<A, B>(integerLimits: A, fractionLimits: B) -> Self where A: RangeExpression, B: RangeExpression, A.Bound == Int, B.Bound == Int { let i = integerLimits.relative(to: 0..<40), f = fractionLimits.relative(to: 0..<20); return .init(low: f.lowerBound, high: f.upperBound - 1, whole: i.lowerBound) } }
extension Date.FormatStylf {
    public struct Symbol { let k: String
        public struct Year: Codable, Hashable { let k: String; public static var defaultDigits: Year { .init(k: "y") }; public static var twoDigits: Year { .init(k: "yy") } }
        public struct Month: Codable, Hashable { let k: String; public static var defaultDigits: Month { .init(k: "M") }; public static var twoDigits: Month { .init(k: "MM") }; public static var abbreviated: Month { .init(k: "MMM") }; public static var wide: Month { .init(k: "MMMM") }; public static var narrow: Month { .init(k: "MMMMM") } }
        public struct Day: Codable, Hashable { let k: String; public static var defaultDigits: Day { .init(k: "d") }; public static var twoDigits: Day { .init(k: "dd") } }
        public struct Weekday: Codable, Hashable { let k: String; public static var abbreviated: Weekday { .init(k: "EEE") }; public static var wide: Weekday { .init(k: "EEEE") }; public static var narrow: Weekday { .init(k: "EEEEE") } }
        public struct Hour: Codable, Hashable { let k: String; public static func defaultDigits(amPM: AMPMStyle) -> Hour { .init(k: "j") }; public static func twoDigits(amPM: AMPMStyle) -> Hour { .init(k: "jj") }; public static var defaultDigitsNoAMPM: Hour { .init(k: "H") }; public static var twoDigitsNoAMPM: Hour { .init(k: "HH") }; public struct AMPMStyle: Codable, Hashable { let n: Int; public static var omitted: AMPMStyle { .init(n: 0) }; public static var abbreviated: AMPMStyle { .init(n: 1) }; public static var wide: AMPMStyle { .init(n: 2) }; public static var narrow: AMPMStyle { .init(n: 3) } } }
        public struct Minute: Codable, Hashable { let k: String; public static var defaultDigits: Minute { .init(k: "m") }; public static var twoDigits: Minute { .init(k: "mm") } }
        public struct Second: Codable, Hashable { let k: String; public static var defaultDigits: Second { .init(k: "s") }; public static var twoDigits: Second { .init(k: "ss") } } }
    private func with(_ k: String) -> Self { var s = self; s.parts += k; return s }
    public func year(_ format: Symbol.Year = .defaultDigits) -> Self { with(format.k) }; public func month(_ format: Symbol.Month = .abbreviated) -> Self { with(format.k) }; public func day(_ format: Symbol.Day = .defaultDigits) -> Self { with(format.k) }; public func weekday(_ format: Symbol.Weekday = .abbreviated) -> Self { with(format.k) }
    public func hour(_ format: Symbol.Hour = .defaultDigits(amPM: .abbreviated)) -> Self { with(format.k) }; public func minute(_ format: Symbol.Minute = .defaultDigits) -> Self { with(format.k) }; public func second(_ format: Symbol.Second = .defaultDigits) -> Self { with(format.k) }
}

// MARK: - sizes, spans of time and days, told in more ways
public struct ByteCountFormatStyle: FormatStyle { public enum Style: Int, Codable, Hashable { case file, memory, decimal, binary }
    public struct Units: OptionSet, Codable, Hashable { public var rawValue: Int; public init(rawValue: Int) { self.rawValue = rawValue }; public static var bytes: Units { .init(rawValue: 1) }; public static var kb: Units { .init(rawValue: 2) }; public static var mb: Units { .init(rawValue: 4) }; public static var gb: Units { .init(rawValue: 8) }; public static var tb: Units { .init(rawValue: 16) }; public static var pb: Units { .init(rawValue: 32) }; public static var eb: Units { .init(rawValue: 64) }; public static var zb: Units { .init(rawValue: 128) }; public static var ybOrHigher: Units { .init(rawValue: 0xff00) }; public static var all: Units { .init(rawValue: 0xffff) }; public static var `default`: Units { .all } }
    public var style: Style, allowedUnits: Units, spellsOutZero: Bool, includesActualByteCount: Bool, locale: Locale
    public init(style: Style = .file, allowedUnits: Units = .all, spellsOutZero: Bool = true, includesActualByteCount: Bool = false, locale: Locale = .autoupdatingCurrent) { self.style = style; self.allowedUnits = allowedUnits; self.spellsOutZero = spellsOutZero; self.includesActualByteCount = includesActualByteCount; self.locale = locale }
    public func format(_ value: Int64) -> String { let f = ByteCountFormatter(); f.countStyle = [.file, .memory, .decimal, .binary][style.rawValue]; if allowedUnits != .all { f.allowedUnits = .init(rawValue: UInt(allowedUnits.rawValue)) }; f.allowsNonnumericFormatting = spellsOutZero; f.includesActualByteCount = includesActualByteCount; return f.string(fromByteCount: value) }
    public func locale(_ locale: Locale) -> Self { var s = self; s.locale = locale; return s } }
extension FormatStyle where Self == ByteCountFormatStyle { public static func byteCount(style: ByteCountFormatStyle.Style, allowedUnits: ByteCountFormatStyle.Units = .all, spellsOutZero: Bool = true, includesActualByteCount: Bool = false) -> Self { .init(style: style, allowedUnits: allowedUnits, spellsOutZero: spellsOutZero, includesActualByteCount: includesActualByteCount) } }
public struct FormatStyleCapitalizationContext: Codable, Hashable { let n: Int; public static var unknown: Self { .init(n: 0) }; public static var standalone: Self { .init(n: 1) }; public static var listItem: Self { .init(n: 2) }; public static var beginningOfSentence: Self { .init(n: 3) }; public static var middleOfSentence: Self { .init(n: 4) } }
extension Date.FormatStylf { public init(date: DateStyle? = nil, time: TimeStyle? = nil, locale: Locale = .autoupdatingCurrent, calendar: Calendar = .autoupdatingCurrent, timeZone: TimeZone = .autoupdatingCurrent, capitalizationContext: FormatStyleCapitalizationContext) { self.init(date: date, time: time, locale: locale, calendar: calendar, timeZone: timeZone) } }
extension Date {
    public struct RelativeFormatStylf: Foundatioz.FormatStyle { public struct Presentation: Codable, Hashable { let n: Int; public static var numeric: Self { .init(n: 0) }; public static var named: Self { .init(n: 1) } }
        public struct UnitsStyle: Codable, Hashable { let n: Int; public static var wide: Self { .init(n: 0) }; public static var spellOut: Self { .init(n: 1) }; public static var abbreviated: Self { .init(n: 2) }; public static var narrow: Self { .init(n: 3) } }
        public var presentation: Presentation, unitsStyle: UnitsStyle, locale: Locale, calendar: Calendar, capitalizationContext: FormatStyleCapitalizationContext
        public init(presentation: Presentation = .numeric, unitsStyle: UnitsStyle = .wide, locale: Locale = .autoupdatingCurrent, calendar: Calendar = .autoupdatingCurrent, capitalizationContext: FormatStyleCapitalizationContext = .unknown) { self.presentation = presentation; self.unitsStyle = unitsStyle; self.locale = locale; self.calendar = calendar; self.capitalizationContext = capitalizationContext }
        public func format(_ value: Date) -> String { let s = value.timeIntervalSinceNow, a = abs(s); let l: [(Double, String, String)] = [(31536000, "year", "yr."), (2592000, "month", "mo."), (604800, "week", "wk."), (86400, "day", "day"), (3600, "hour", "hr."), (60, "minute", "min."), (1, "second", "sec.")]
            guard let u = l.first(where: { a >= $0.0 }) else { return presentation.n == 1 ? "now" : "in 0 seconds" }; let n = Int(a / u.0); if presentation.n == 1, n == 1, u.1 == "day" { return s < 0 ? "yesterday" : "tomorrow" }; let t = unitsStyle.n >= 2 ? "\(n) " + u.2 + (u.2 == "day" && n != 1 ? "s" : "") : "\(n) " + u.1 + (n == 1 ? "" : "s"); return s < 0 ? t + " ago" : "in " + t }
        public func locale(_ locale: Locale) -> Self { var s = self; s.locale = locale; return s } }
    public struct ISO8601FormatStylf: Foundatioz.FormatStyle, Foundatioz.ParseStrategy { public enum TimeZoneSeparator: String, Codable { case colon = ":", omitted = "" }; public enum DateSeparator: String, Codable { case dash = "-", omitted = "" }; public enum TimeSeparator: String, Codable { case colon = ":", omitted = "" }; public enum DateTimeSeparator: String, Codable { case space = " ", standard = "'T'" }
        public var timeSeparator: TimeSeparator, includingFractionalSeconds: Bool, timeZoneSeparator: TimeZoneSeparator, dateSeparator: DateSeparator, dateTimeSeparator: DateTimeSeparator, timeZone: TimeZone; var only: [String] = []
        public init(dateSeparator: DateSeparator = .dash, dateTimeSeparator: DateTimeSeparator = .standard, timeSeparator: TimeSeparator = .colon, timeZoneSeparator: TimeZoneSeparator = .omitted, includingFractionalSeconds: Bool = false, timeZone: TimeZone = TimeZone(secondsFromGMT: 0)!) { self.dateSeparator = dateSeparator; self.dateTimeSeparator = dateTimeSeparator; self.timeSeparator = timeSeparator; self.timeZoneSeparator = timeZoneSeparator; self.includingFractionalSeconds = includingFractionalSeconds; self.timeZone = timeZone }
        private var made: DateFormatter { let f = DateFormatter(); f.locale = Locale(identifier: "en_US_POSIX"); f.timeZone = timeZone; let whole = only.isEmpty, d = (whole ? ["y", "M", "d"] : ["y", "M", "d"].filter { only.contains($0) }).map { $0 == "y" ? "yyyy" : $0 + $0 }.joined(separator: dateSeparator.rawValue), t = whole || only.contains("t") ? ["HH", "mm", "ss"].joined(separator: timeSeparator.rawValue) + (includingFractionalSeconds ? ".SSS" : "") : "", z = whole || only.contains("z") ? (timeZoneSeparator == .colon ? "XXXXX" : "XX") : ""; f.dateFormat = d + (d.isEmpty || t.isEmpty ? "" : dateTimeSeparator.rawValue) + t + z; return f }
        public func format(_ value: Date) -> String { made.string(from: value) }
        public func parse(_ value: String) throws -> Date { if let d = made.date(from: value) { return d }; let f = ISO8601DateFormatter(); if let d = f.date(from: value) { return d }; f.formatOptions.insert(.withFractionalSeconds); if let d = f.date(from: value) { return d }; throw NSError(domain: NSCocoaErrorDomain, code: 2048) }
        private func with(_ k: String) -> Self { var s = self; s.only.append(k); return s }
        public func year() -> Self { with("y") }; public func month() -> Self { with("M") }; public func day() -> Self { with("d") }; public func time(includingFractionalSeconds: Bool) -> Self { var s = with("t"); s.includingFractionalSeconds = includingFractionalSeconds; return s }; public func timeZone(separator: TimeZoneSeparator) -> Self { var s = with("z"); s.timeZoneSeparator = separator; return s }
        public func dateSeparator(_ separator: DateSeparator) -> Self { var s = self; s.dateSeparator = separator; return s }; public func dateTimeSeparator(_ separator: DateTimeSeparator) -> Self { var s = self; s.dateTimeSeparator = separator; return s }; public func timeSeparator(_ separator: TimeSeparator) -> Self { var s = self; s.timeSeparator = separator; return s } }
    public func ISO8601Format(_ style: ISO8601FormatStylf = .init()) -> String { style.format(self) }
    public init<T>(_ value: T.ParseInput, strategy: T) throws where T: Foundatioz.ParseStrategy, T.ParseOutput == Date { self = try strategy.parse(value) }
}
extension FormatStyle where Self == Date.ISO8601FormatStylf { public static var iso8601: Self { .init() } }
extension ParseStrategy where Self == Date.ISO8601FormatStylf { @_disfavoredOverload public static var iso8601: Self { .init() } }
extension FormatStyle where Self == Date.RelativeFormatStylf { public static func relative(presentation: Date.RelativeFormatStylf.Presentation, unitsStyle: Date.RelativeFormatStylf.UnitsStyle = .wide) -> Self { .init(presentation: presentation, unitsStyle: unitsStyle) } }
@available(macOS 13, *) extension Duration {
    public struct UnitsFormatStylf: Foundatioz.FormatStyle {
        public struct Unit: Codable, Hashable { let n: Int; public static var weeks: Unit { .init(n: 6) }; public static var days: Unit { .init(n: 5) }; public static var hours: Unit { .init(n: 4) }; public static var minutes: Unit { .init(n: 3) }; public static var seconds: Unit { .init(n: 2) }; public static var milliseconds: Unit { .init(n: 1) }; public static var microseconds: Unit { .init(n: 0) }; public static var nanoseconds: Unit { .init(n: -1) }
            var size: Double { [-1: 1e-9, 0: 1e-6, 1: 1e-3, 2: 1, 3: 60, 4: 3600, 5: 86400, 6: 604800][n]! }; var names: (String, String, String) { [-1: ("nanosecond", "ns", "ns"), 0: ("microsecond", "μs", "μs"), 1: ("millisecond", "ms", "ms"), 2: ("second", "sec", "s"), 3: ("minute", "min", "m"), 4: ("hour", "hr", "h"), 5: ("day", "day", "d"), 6: ("week", "wk", "w")][n]! } }
        public struct UnitWidth: Codable, Hashable { let n: Int; public static var wide: Self { .init(n: 0) }; public static var abbreviated: Self { .init(n: 1) }; public static var condensedAbbreviated: Self { .init(n: 2) }; public static var narrow: Self { .init(n: 3) } }
        public struct ZeroValueUnitsDisplayStrategy: Codable, Hashable { let n: Int; public static var hide: Self { .init(n: 0) }; public static func show(length: Int) -> Self { .init(n: length) } }
        public struct FractionalPartDisplayStrategy: Codable, Hashable { let n: Int; public static var hide: Self { .init(n: 0) }; public static func show(length: Int, increment: Double? = nil) -> Self { .init(n: length) } }
        public var allowedUnits: Set<Unit>, unitWidth: UnitWidth, maximumUnitCount: Int?, zeroValueUnitsDisplay: ZeroValueUnitsDisplayStrategy, fractionalPartDisplay: FractionalPartDisplayStrategy, locale = Locale.autoupdatingCurrent
        public init(allowedUnits: Set<Unit>, width: UnitWidth, maximumUnitCount: Int? = nil, zeroValueUnits: ZeroValueUnitsDisplayStrategy = .hide, fractionalPart: FractionalPartDisplayStrategy = .hide) { self.allowedUnits = allowedUnits; unitWidth = width; self.maximumUnitCount = maximumUnitCount; zeroValueUnitsDisplay = zeroValueUnits; fractionalPartDisplay = fractionalPart }
        public func format(_ value: Duration) -> String { let c = value.components; var left = Double(c.seconds) + Double(c.attoseconds) / 1e18; let l = allowedUnits.sorted { $0.n > $1.n }; var out: [String] = []
            for (i, u) in l.enumerated() { if let m = maximumUnitCount, out.count >= m { break }; let last = i == l.count - 1 || maximumUnitCount == out.count + 1, k = left / u.size, n = last ? k.rounded() : k.rounded(.down); left -= n * u.size; if n == 0 && zeroValueUnitsDisplay.n == 0 && !(last && out.isEmpty) { continue }; let t = last && fractionalPartDisplay.n > 0 ? String(format: "%.\(fractionalPartDisplay.n)f", k) : String(Int(n)); out.append(unitWidth.n == 0 ? t + " " + u.names.0 + (n == 1 ? "" : "s") : unitWidth.n == 3 ? t + u.names.2 : t + " " + u.names.1) }
            return out.joined(separator: unitWidth.n == 3 ? " " : ", ") }
        public func locale(_ locale: Locale) -> Self { var s = self; s.locale = locale; return s } }
    public struct TimeFormatStylf: Foundatioz.FormatStyle { public struct Pattern: Codable, Hashable { let n: Int; public static var hourMinute: Pattern { .init(n: 0) }; public static var hourMinuteSecond: Pattern { .init(n: 1) }; public static var minuteSecond: Pattern { .init(n: 2) } }; public var pattern: Pattern, locale: Locale; public init(pattern: Pattern, locale: Locale = .autoupdatingCurrent) { self.pattern = pattern; self.locale = locale }
        public func format(_ value: Duration) -> String { let s = Int(value.components.seconds), a = abs(s), m = s < 0 ? "-" : ""; return m + (pattern.n == 0 ? String(format: "%d:%02d", a / 3600, a / 60 % 60) : pattern.n == 1 ? String(format: "%d:%02d:%02d", a / 3600, a / 60 % 60, a % 60) : String(format: "%d:%02d", a / 60, a % 60)) }
        public func locale(_ locale: Locale) -> Self { var s = self; s.locale = locale; return s } }
    public func formatted<S>(_ v: S) -> S.FormatOutput where S: Foundatioz.FormatStyle, S.FormatInput == Duration { v.format(self) }
    public func formatted() -> String { TimeFormatStylf(pattern: .hourMinuteSecond).format(self) }
}
@available(macOS 13, *) extension FormatStyle where Self == Duration.UnitsFormatStylf { public static func units(allowed units: Set<Duration.UnitsFormatStylf.Unit> = [.hours, .minutes, .seconds], width: Duration.UnitsFormatStylf.UnitWidth = .abbreviated, maximumUnitCount: Int? = nil, zeroValueUnits: Duration.UnitsFormatStylf.ZeroValueUnitsDisplayStrategy = .hide, fractionalPart: Duration.UnitsFormatStylf.FractionalPartDisplayStrategy = .hide) -> Self { .init(allowedUnits: units, width: width, maximumUnitCount: maximumUnitCount, zeroValueUnits: zeroValueUnits, fractionalPart: fractionalPart) } }
@available(macOS 13, *) extension FormatStyle where Self == Duration.TimeFormatStylf { public static func time(pattern: Duration.TimeFormatStylf.Pattern) -> Self { .init(pattern: pattern) } }

// MARK: - bytes and lines as they come in (macOS 12)
public struct AsyncLineSequence<Base>: AsyncSequence where Base: AsyncSequence, Base.Element == UInt8 { public typealias Element = String; let b: Base
    public struct AsyncIterator: AsyncIteratorProtocol { var i: Base.AsyncIterator, held: [UInt8] = [], done = false
        public mutating func next() async throws -> String? { if done { return nil }; while let c = try await i.next() { if c == 10 { if held.last == 13 { held.removeLast() }; if held.isEmpty { continue }; let s = String(decoding: held, as: UTF8.self); held = []; return s }; held.append(c) }; done = true; return held.isEmpty ? nil : String(decoding: held, as: UTF8.self) } }
    public func makeAsyncIterator() -> AsyncIterator { .init(i: b.makeAsyncIterator()) } }
extension AsyncSequence where Element == UInt8 { public var lines: AsyncLineSequence<Self> { .init(b: self) } }
extension FileHandle {
    public struct AsyncBytez: AsyncSequence { public typealias Element = UInt8; let h: FileHandle
        public struct Iterator: AsyncIteratorProtocol { let h: FileHandle; var l: [UInt8] = [], at = 0
            public mutating func next() async throws -> UInt8? { if at == l.count { let h = h; l = await withCheckedContinuation { c in DispatchQueue.global().async { c.resume(returning: Array(h.availableData)) } }; at = 0; if l.isEmpty { return nil } }; at += 1; return l[at - 1] } }
        public func makeAsyncIterator() -> Iterator { .init(h: h) } }
    public var bytes: AsyncBytez { .init(h: self) }
    public func write<T>(contentsOf data: T) throws where T: DataProtocol { write(Data(data)) }
}
extension URLSession {
    public struct AsyncBytez: AsyncSequence { public typealias Element = UInt8; public let task: URLSessionDataTask; let d: Data
        public struct Iterator: AsyncIteratorProtocol { let d: Data; var at = 0; public mutating func next() async throws -> UInt8? { if at == d.count { return nil }; at += 1; return d[d.startIndex + at - 1] } }
        public func makeAsyncIterator() -> Iterator { .init(d: d) } }
    public func bytes(for request: URLRequest, delegate: URLSessionTaskDelegate? = nil) async throws -> (AsyncBytez, URLResponse) { let b = BoxOf(); let (d, r): (Data, URLResponse) = try await withCheckedThrowingContinuation { c in let t = dataTask(with: request) { d, r, e in if let r = r { c.resume(returning: (d ?? Data(), r)) } else { c.resume(throwing: e ?? URLError(.unknown)) } }; b.t = t; t.resume() }; return (AsyncBytez(task: b.t!, d: d), r) }
    public func bytes(from url: URL, delegate: URLSessionTaskDelegate? = nil) async throws -> (AsyncBytez, URLResponse) { try await bytes(for: URLRequest(url: url), delegate: delegate) }
}
private final class BoxOf: @unchecked Sendable { var t: URLSessionDataTask? }

// MARK: - words with looks, piece by piece (macOS 12)
public protocol AttributedStringKey { associatedtype Value: Hashable; static var name: String { get } }
public protocol AttributeScope {}
public enum AttributeScopes {
    public struct FoundationAttributes: AttributeScope { public let link = LinkAttribute.it
        public enum LinkAttribute: AttributedStringKey { case it; public typealias Value = URL; public static var name: String { "NSLink" } } }
}
@dynamicMemberLookup public enum AttributeDynamicLookup { public subscript<T>(dynamicMember keyPath: KeyPath<AttributeScopes.FoundationAttributes, T>) -> T where T: AttributedStringKey { AttributeScopes.FoundationAttributes()[keyPath: keyPath] } }
@dynamicMemberLookup public struct AttributeContainer: Equatable { var a: [NSAttributedString.Key: Any] = [:]; public init() {}; public init(_ dictionary: [NSAttributedString.Key: Any]) { a = dictionary }
    public static func == (x: Self, y: Self) -> Bool { NSDictionary(dictionary: x.a).isEqual(to: y.a) }
    public subscript<T>(_: T.Type) -> T.Value? where T: AttributedStringKey { get { a[NSAttributedString.Key(T.name)] as? T.Value } set { a[NSAttributedString.Key(T.name)] = newValue } }
    public subscript<K>(dynamicMember keyPath: KeyPath<AttributeDynamicLookup, K>) -> K.Value? where K: AttributedStringKey { get { self[K.self] } set { self[K.self] = newValue } }
    public mutating func merge(_ other: AttributeContainer) { a.merge(other.a) { $1 } } }
public protocol AttributedStringProtocol: Hashable, CustomStringConvertible { var startIndex: AttributedString.Index { get }; var endIndex: AttributedString.Index { get }; var characters: AttributedString.CharacterView { get } }
extension AttributedStringProtocol { public func range<T>(of stringToFind: T, options: String.CompareOptions = [], locale: Locale? = nil) -> Range<AttributedString.Index>? where T: StringProtocol { let s = characters.s; return s.range(of: stringToFind, options: options, range: startIndex.i..<endIndex.i, locale: locale).map { .init(i: $0.lowerBound)..<(.init(i: $0.upperBound)) } } }
@dynamicMemberLookup public struct AttributedSubstring: AttributedStringProtocol { var b: AttributedString, r: Range<AttributedString.Index>
    public var startIndex: AttributedString.Index { r.lowerBound }; public var endIndex: AttributedString.Index { r.upperBound }; public var characters: AttributedString.CharacterView { b.characters }; public var description: String { String(b.s.string[r.lowerBound.i..<r.upperBound.i]) }
    public subscript<K>(_: K.Type) -> K.Value? where K: AttributedStringKey { get { b.look(K.self, r) } set { b.put(K.self, newValue, r) } }
    public subscript<K>(dynamicMember keyPath: KeyPath<AttributeDynamicLookup, K>) -> K.Value? where K: AttributedStringKey { get { self[K.self] } set { self[K.self] = newValue } }
    public mutating func setAttributes(_ c: AttributeContainer) { b.all(c, r, true) }; public mutating func mergeAttributes(_ c: AttributeContainer) { b.all(c, r, false) } }
extension AttributedString: AttributedStringProtocol {
    public var startIndex: Index { .init(i: s.string.startIndex) }; public var endIndex: Index { .init(i: s.string.endIndex) }
    public init(_ string: String, attributes: AttributeContainer) { s = NSAttributedString(string: string, attributes: attributes.a) }
    public init(_ substring: AttributedSubstring) { let t = substring.b.s; s = t.attributedSubstring(from: NSRange(substring.r.lowerBound.i..<substring.r.upperBound.i, in: t.string)) }
    func span(_ r: Range<Index>) -> NSRange { NSRange(r.lowerBound.i..<r.upperBound.i, in: s.string) }
    func look<K>(_: K.Type, _ r: Range<Index>) -> K.Value? where K: AttributedStringKey { let n = span(r); return n.length == 0 ? nil : s.attribute(NSAttributedString.Key(K.name), at: n.location, effectiveRange: nil) as? K.Value }
    mutating func put<K>(_: K.Type, _ v: K.Value?, _ r: Range<Index>) where K: AttributedStringKey { let m = NSMutableAttributedString(attributedString: s), n = span(r); if let v = v { m.addAttribute(NSAttributedString.Key(K.name), value: v, range: n) } else { m.removeAttribute(NSAttributedString.Key(K.name), range: n) }; s = m }
    mutating func all(_ c: AttributeContainer, _ r: Range<Index>, _ only: Bool) { let m = NSMutableAttributedString(attributedString: s); if only { m.setAttributes(c.a, range: span(r)) } else { m.addAttributes(c.a, range: span(r)) }; s = m }
    public subscript<K>(_: K.Type) -> K.Value? where K: AttributedStringKey { get { look(K.self, startIndex..<endIndex) } set { put(K.self, newValue, startIndex..<endIndex) } }
    public subscript<K>(dynamicMember keyPath: KeyPath<AttributeDynamicLookup, K>) -> K.Value? where K: AttributedStringKey { get { self[K.self] } set { self[K.self] = newValue } }
    public subscript<R>(bounds: R) -> AttributedSubstring where R: RangeExpression, R.Bound == Index { get { AttributedSubstring(b: self, r: whole(bounds)) } set { let r = whole(bounds); s = newValue.b.s; _ = r } }
    private func whole<R>(_ b: R) -> Range<Index> where R: RangeExpression, R.Bound == Index { b.relative(to: characters) }
    public mutating func setAttributes(_ c: AttributeContainer) { all(c, startIndex..<endIndex, true) }; public mutating func mergeAttributes(_ c: AttributeContainer) { all(c, startIndex..<endIndex, false) }
    public mutating func append(_ other: some AttributedStringProtocol) { if let o = other as? AttributedString { self += o } else if let o = other as? AttributedSubstring { self += AttributedString(o) } }
}
extension AttributedString.Index { public init?<S>(_ sourcePosition: String.Index, within target: S) where S: AttributedStringProtocol { let c = target.characters.s; guard sourcePosition <= c.endIndex else { return nil }; self.init(i: sourcePosition) } }
extension BinaryInteger { public func formatted<S>(_ format: S) -> S.FormatOutput where S: FormatStyle, S.FormatInput: BinaryInteger { format.format(S.FormatInput(self)) } }

// MARK: - names that belong to other libraries and have a place here
extension CGPath { @_silgen_name("$sSo9CGPathRefa12CoreGraphicsE10intersects_5usingSbAB_AC0A8FillRuleOtF") public func meets(_ other: CGPath, using rule: CGPathFillRule) -> Bool { boundingBoxOfPath.intersects(other.boundingBoxOfPath) } }
extension DispatchQueue { @_silgen_name("$sSo17OS_dispatch_queueC8DispatchE12asyncAndWait7executexxyKXE_tKlF") public func doneAndWaited<T>(execute work: () throws -> T) throws -> T { try sync(execute: work) } }
