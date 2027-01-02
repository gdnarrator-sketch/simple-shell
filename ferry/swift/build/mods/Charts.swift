// SimpleOS's own Charts, written from the public documentation: lines, areas, bars, rules and points over two axes.
import AppKit
import SwiftUJ

public protocol Plottable { associatedtype PrimitivePlottable: Plottable; var primitivePlottable: PrimitivePlottable { get }; init?(primitivePlottable: PrimitivePlottable) }
extension Double: Plottable { public var primitivePlottable: Double { self }; public init?(primitivePlottable: Double) { self = primitivePlottable } }
extension Int: Plottable { public var primitivePlottable: Int { self }; public init?(primitivePlottable: Int) { self = primitivePlottable } }
extension Float: Plottable { public var primitivePlottable: Float { self }; public init?(primitivePlottable: Float) { self = primitivePlottable } }
extension CGFloat: Plottable { public var primitivePlottable: Double { Double(self) }; public init?(primitivePlottable: Double) { self = CGFloat(primitivePlottable) } }
extension String: Plottable { public var primitivePlottable: String { self }; public init?(primitivePlottable: String) { self = primitivePlottable } }
extension Date: Plottable { public var primitivePlottable: Date { self }; public init?(primitivePlottable: Date) { self = primitivePlottable } }
enum Spot { case at(Double), day(Double), word(String) }
func spot(_ v: Any) -> Spot { switch v { case let d as Double: return .at(d); case let d as Int: return .at(Double(d)); case let d as Float: return .at(Double(d)); case let d as CGFloat: return .at(Double(d)); case let d as Date: return .day(d.timeIntervalSinceReferenceDate); case let s as String: return .word(s); default: if let p = v as? any Plottable { let q: Any = p.primitivePlottable; if type(of: q) != type(of: v) { return spot(q) } }; return .word("\(v)") } }
public struct PlottableValue<Value> where Value: Plottable { let name: String, value: Value
    public static func value(_ labelKey: LocalizedStringKey, _ value: Value) -> PlottableValue<Value> { .init(name: labelKey._plain, value: value) }
    public static func value<S>(_ label: S, _ value: Value) -> PlottableValue<Value> where S: StringProtocol { .init(name: String(label), value: value) }
    public static func value(_ label: Text, _ value: Value) -> PlottableValue<Value> { .init(name: "", value: value) } }

public struct _ChartContentInputs { var look = Look_() }
public struct _ChartContentOutputs { var l: [Mark_] }
public struct _ChartContentLayoutInputs {}
public struct _ChartContentRenderInputs {}
public struct _ChartContentRenderOutputs {}
public struct _ChartContentCollectInputs {}
public struct _ChartContentCollectOutputs {}
struct Look_ { var style: AnyShapeStyle? = nil, stroke: StrokeStyle? = nil, by: AnyHashable? = nil, way = InterpolationMethod.linear, opacity = 1.0 }
struct Mark_ { enum Kind { case line, area, bar, rule, point }; var kind: Kind, x: Spot? = nil, y: Spot? = nil, x2: Spot? = nil, y2: Spot? = nil, series: AnyHashable? = nil, pile = true, look = Look_() }
public protocol ChartContent {
    associatedtype Body: ChartContent
    @ChartContentBuilder var body: Self.Body { get }
    static func _makeChartContent(content: _GraphValue<Self>, inputs: _ChartContentInputs) -> _ChartContentOutputs
    static func _chartContentCount(inputs: _ChartContentInputs) -> Int?
    static func _layoutChartContent(_ content: Self, _ inputs: _ChartContentLayoutInputs)
    static func _renderChartContent(_ content: Self, _ inputs: _ChartContentRenderInputs) -> _ChartContentRenderOutputs
    static func _collectChartContent(content: Self, inputs: _ChartContentCollectInputs) -> _ChartContentCollectOutputs
}
extension ChartContent {
    public static func _makeChartContent(content: _GraphValue<Self>, inputs: _ChartContentInputs) -> _ChartContentOutputs { Body._makeChartContent(content: _GraphValue(_plain: content._plain.body), inputs: inputs) }
    public static func _chartContentCount(inputs: _ChartContentInputs) -> Int? { nil }
    public static func _layoutChartContent(_ content: Self, _ inputs: _ChartContentLayoutInputs) {}
    public static func _renderChartContent(_ content: Self, _ inputs: _ChartContentRenderInputs) -> _ChartContentRenderOutputs { .init() }
    public static func _collectChartContent(content: Self, inputs: _ChartContentCollectInputs) -> _ChartContentCollectOutputs { .init() }
}
func marks<C: ChartContent>(_ c: C, _ i: _ChartContentInputs) -> [Mark_] { C._makeChartContent(content: _GraphValue(_plain: c), inputs: i).l }
extension Never: ChartContent {}
/// Content that tells its marks itself.
protocol Own_ { func marks_(_ i: _ChartContentInputs) -> [Mark_] }
@resultBuilder public struct ChartContentBuilder {
    public static func buildExpression<Content>(_ content: Content) -> Content where Content: ChartContent { content }
    public static func buildBlock() -> BuilderEmpty { .init() }
    public static func buildBlock<C>(_ content: C) -> C where C: ChartContent { content }
    public static func buildBlock<A, B>(_ a: A, _ b: B) -> BuilderPair<A, B> where A: ChartContent, B: ChartContent { .init(a, b) }
    public static func buildIf<T>(_ content: T?) -> T? where T: ChartContent { content }
    public static func buildEither<T, F>(first: T) -> BuilderConditional<T, F> where T: ChartContent, F: ChartContent { .init(v: .a(first)) }
    public static func buildEither<T, F>(second: F) -> BuilderConditional<T, F> where T: ChartContent, F: ChartContent { .init(v: .b(second)) }
    public static func buildLimitedAvailability<T>(_ content: T) -> AnyChartContent where T: ChartContent { .init(content) }
}
public struct BuilderEmpty: ChartContent { public typealias Body = Never; public var body: Never { return fatalError() }; public static func _makeChartContent(content: _GraphValue<Self>, inputs: _ChartContentInputs) -> _ChartContentOutputs { .init(l: []) } }
public struct BuilderPair<Content1, Content2> { let a: Content1, b: Content2 }
extension BuilderPair where Content1: ChartContent, Content2: ChartContent { public init(_ a: Content1, _ b: Content2) { self.a = a; self.b = b } }
extension BuilderPair: ChartContent where Content1: ChartContent, Content2: ChartContent { public typealias Body = Never; public var body: Never { return fatalError() }; public static func _makeChartContent(content: _GraphValue<Self>, inputs: _ChartContentInputs) -> _ChartContentOutputs { let v = content._plain; return .init(l: marks(v.a, inputs) + marks(v.b, inputs)) } }
@available(macOS 14, *) public struct BuilderTuple<each Content> { let t: (repeat each Content); public init(_ content: repeat each Content) { t = (repeat each content) } }
@available(macOS 14, *) extension BuilderTuple: ChartContent where repeat each Content: ChartContent { public typealias Body = Never; public var body: Never { return fatalError() }; public static func _makeChartContent(content: _GraphValue<Self>, inputs: _ChartContentInputs) -> _ChartContentOutputs { var l: [Mark_] = []; func add<C: ChartContent>(_ c: C) { l += marks(c, inputs) }; let v = content._plain; repeat add(each v.t); return .init(l: l) } }
public struct BuilderConditional<A, B> { enum V { case a(A), b(B) }; let v: V }
extension BuilderConditional: ChartContent where A: ChartContent, B: ChartContent { public typealias Body = Never; public var body: Never { return fatalError() }; public static func _makeChartContent(content: _GraphValue<Self>, inputs: _ChartContentInputs) -> _ChartContentOutputs { switch content._plain.v { case .a(let a): return .init(l: marks(a, inputs)); case .b(let b): return .init(l: marks(b, inputs)) } } }
extension Optional: ChartContent where Wrapped: ChartContent { public typealias Body = Never; public var body: Never { return fatalError() }; public static func _makeChartContent(content: _GraphValue<Self>, inputs: _ChartContentInputs) -> _ChartContentOutputs { .init(l: content._plain.map { marks($0, inputs) } ?? []) } }
public struct AnyChartContent: ChartContent { let f: (_ChartContentInputs) -> [Mark_]; public init<T>(_ content: T) where T: ChartContent { f = { marks(content, $0) } }; public init<T>(erasing content: T) where T: ChartContent { self.init(content) }; public typealias Body = Never; public var body: Never { return fatalError() }; public static func _makeChartContent(content: _GraphValue<Self>, inputs: _ChartContentInputs) -> _ChartContentOutputs { .init(l: content._plain.f(inputs)) } }
extension ForEach: ChartContent where Content: ChartContent { public typealias Body = Never; public var body: Never { return fatalError() }; public static func _makeChartContent(content: _GraphValue<Self>, inputs: _ChartContentInputs) -> _ChartContentOutputs { .init(l: content._plain._all().flatMap { marks($0.1, inputs) }) }
    public init(_ data: Data, id: KeyPath<Data.Element, ID>, @ChartContentBuilder content: @escaping (Data.Element) -> Content) { self = ForEach.create(data, id: id, content: content) } }
extension ForEach where ID == Data.Element.ID, Content: ChartContent, Data.Element: Identifiable { public init(_ data: Data, @ChartContentBuilder content: @escaping (Data.Element) -> Content) { self = ForEach.create(data, id: \.id, content: content) } }
struct Changed_<C: ChartContent>: ChartContent { let c: C, f: (inout Look_) -> Void; typealias Body = Never; var body: Never { return fatalError() }; static func _makeChartContent(content: _GraphValue<Self>, inputs: _ChartContentInputs) -> _ChartContentOutputs { var i = inputs; content._plain.f(&i.look); return .init(l: marks(content._plain.c, i)) } }
public struct InterpolationMethod { enum W { case linear, curve, step }; let w: W; public static var linear: InterpolationMethod { .init(w: .linear) }; public static var monotone: InterpolationMethod { .init(w: .curve) }; public static var catmullRom: InterpolationMethod { .init(w: .curve) }; public static var cardinal: InterpolationMethod { .init(w: .curve) }; public static var stepStart: InterpolationMethod { .init(w: .step) }; public static var stepCenter: InterpolationMethod { .init(w: .step) }; public static var stepEnd: InterpolationMethod { .init(w: .step) } }
extension ChartContent {
    public func foregroundStyle<S>(_ style: S) -> some ChartContent where S: ShapeStyle { Changed_(c: self) { if $0.style == nil { $0.style = AnyShapeStyle(style) } } }
    public func foregroundStyle<D>(by value: PlottableValue<D>) -> some ChartContent where D: Plottable { Changed_(c: self) { if $0.by == nil { $0.by = value.value as? AnyHashable ?? AnyHashable("\(value.value)") } } }
    public func interpolationMethod(_ method: InterpolationMethod) -> some ChartContent { Changed_(c: self) { $0.way = method } }
    public func lineStyle(_ style: StrokeStyle) -> some ChartContent { Changed_(c: self) { if $0.stroke == nil { $0.stroke = style } } }
    public func opacity(_ opacity: Double) -> some ChartContent { Changed_(c: self) { $0.opacity *= opacity } }
}
public struct MarkStackingMethod { let on: Bool; public static var standard: MarkStackingMethod { .init(on: true) }; public static var normalized: MarkStackingMethod { .init(on: true) }; public static var center: MarkStackingMethod { .init(on: true) }; public static var unstacked: MarkStackingMethod { .init(on: false) } }
private func key(_ v: Any) -> AnyHashable { v as? AnyHashable ?? AnyHashable("\(v)") }
public struct LineMark: ChartContent { let m: Mark_; public typealias Body = Never; public var body: Never { return fatalError() }
    public init<X, Y>(x: PlottableValue<X>, y: PlottableValue<Y>) where X: Plottable, Y: Plottable { m = Mark_(kind: .line, x: spot(x.value), y: spot(y.value)) }
    public init<X, Y, S>(x: PlottableValue<X>, y: PlottableValue<Y>, series: PlottableValue<S>) where X: Plottable, Y: Plottable, S: Plottable { m = Mark_(kind: .line, x: spot(x.value), y: spot(y.value), series: key(series.value)) }
    public static func _makeChartContent(content: _GraphValue<Self>, inputs: _ChartContentInputs) -> _ChartContentOutputs { var m = content._plain.m; m.look = inputs.look; return .init(l: [m]) } }
public struct AreaMark: ChartContent { let m: Mark_; public typealias Body = Never; public var body: Never { return fatalError() }
    public init<X, Y>(x: PlottableValue<X>, y: PlottableValue<Y>, stacking: MarkStackingMethod = .standard) where X: Plottable, Y: Plottable { m = Mark_(kind: .area, x: spot(x.value), y: spot(y.value), pile: stacking.on) }
    public init<X, Y, S>(x: PlottableValue<X>, y: PlottableValue<Y>, series: PlottableValue<S>, stacking: MarkStackingMethod = .standard) where X: Plottable, Y: Plottable, S: Plottable { m = Mark_(kind: .area, x: spot(x.value), y: spot(y.value), series: key(series.value), pile: stacking.on) }
    public init<X, Y>(x: PlottableValue<X>, yStart: PlottableValue<Y>, yEnd: PlottableValue<Y>) where X: Plottable, Y: Plottable { m = Mark_(kind: .area, x: spot(x.value), y: spot(yEnd.value), y2: spot(yStart.value), pile: false) }
    public static func _makeChartContent(content: _GraphValue<Self>, inputs: _ChartContentInputs) -> _ChartContentOutputs { var m = content._plain.m; m.look = inputs.look; return .init(l: [m]) } }
public struct MarkDimension { let w: CGFloat?; public static var automatic: MarkDimension { .init(w: nil) }; public static func fixed(_ value: CGFloat) -> MarkDimension { .init(w: value) }; public static func ratio(_ value: CGFloat) -> MarkDimension { .init(w: nil) } }
public struct BarMark: ChartContent { let m: Mark_; public typealias Body = Never; public var body: Never { return fatalError() }
    public init<X, Y>(x: PlottableValue<X>, y: PlottableValue<Y>, width: MarkDimension = .automatic, height: MarkDimension = .automatic, stacking: MarkStackingMethod = .standard) where X: Plottable, Y: Plottable { m = Mark_(kind: .bar, x: spot(x.value), y: spot(y.value), pile: stacking.on) }
    public static func _makeChartContent(content: _GraphValue<Self>, inputs: _ChartContentInputs) -> _ChartContentOutputs { var m = content._plain.m; m.look = inputs.look; return .init(l: [m]) } }
public struct PointMark: ChartContent { let m: Mark_; public typealias Body = Never; public var body: Never { return fatalError() }
    public init<X, Y>(x: PlottableValue<X>, y: PlottableValue<Y>) where X: Plottable, Y: Plottable { m = Mark_(kind: .point, x: spot(x.value), y: spot(y.value)) }
    public static func _makeChartContent(content: _GraphValue<Self>, inputs: _ChartContentInputs) -> _ChartContentOutputs { var m = content._plain.m; m.look = inputs.look; return .init(l: [m]) } }
public struct RuleMark: ChartContent { let m: Mark_; public typealias Body = Never; public var body: Never { return fatalError() }
    public init<X>(x: PlottableValue<X>, yStart: CGFloat? = nil, yEnd: CGFloat? = nil) where X: Plottable { m = Mark_(kind: .rule, x: spot(x.value)) }
    public init<Y>(xStart: CGFloat? = nil, xEnd: CGFloat? = nil, y: PlottableValue<Y>) where Y: Plottable { m = Mark_(kind: .rule, y: spot(y.value)) }
    public static func _makeChartContent(content: _GraphValue<Self>, inputs: _ChartContentInputs) -> _ChartContentOutputs { var m = content._plain.m; m.look = inputs.look; return .init(l: [m]) } }

// MARK: - axes and how values become places

public struct AxisMarkPreset { public static var automatic: AxisMarkPreset { .init() }; public static var extended: AxisMarkPreset { .init() }; public static var aligned: AxisMarkPreset { .init() }; public static var inset: AxisMarkPreset { .init() } }
public struct AxisMarkPosition { let n: Int; public static var automatic: AxisMarkPosition { .init(n: 0) }; public static var leading: AxisMarkPosition { .init(n: 1) }; public static var trailing: AxisMarkPosition { .init(n: 2) }; public static var top: AxisMarkPosition { .init(n: 3) }; public static var bottom: AxisMarkPosition { .init(n: 4) } }
public struct AxisMarkValues { let l: [Spot]?, n: Int?; public static var automatic: AxisMarkValues { .init(l: nil, n: nil) }; public static func automatic(desiredCount: Int? = nil, roundLowerBound: Bool? = nil, roundUpperBound: Bool? = nil) -> AxisMarkValues { .init(l: nil, n: desiredCount) } }
struct AxisLook_ { var values: [Spot]? = nil, count: Int? = nil, grid: (AnyShapeStyle?, StrokeStyle?)? = nil, words = false, ticks = false, hidden = false, far = false }
public protocol AxisMark { func _axis(_ l: inout _AxisParts) }
public struct _AxisParts { var grid: (AnyShapeStyle?, StrokeStyle?)?, words = false, ticks = false, style: AnyShapeStyle? }
public struct AxisGridLine: AxisMark { let s: StrokeStyle?; public init(centered: Bool? = nil, stroke: StrokeStyle? = nil) { s = stroke }; public func _axis(_ l: inout _AxisParts) { l.grid = (l.style, s) } }
public struct AxisTick: AxisMark { public init(centered: Bool? = nil, stroke: StrokeStyle? = nil) {}; public func _axis(_ l: inout _AxisParts) { l.ticks = true } }
public struct AxisValueLabel: AxisMark { public init(centered: Bool? = nil) {}; public func _axis(_ l: inout _AxisParts) { l.words = true } }
struct Inked_<M: AxisMark>: AxisMark { let m: M, s: AnyShapeStyle; func _axis(_ l: inout _AxisParts) { let was = l.style; l.style = s; m._axis(&l); l.style = was } }
struct Two_<A: AxisMark, B: AxisMark>: AxisMark { let a: A, b: B; func _axis(_ l: inout _AxisParts) { a._axis(&l); b._axis(&l) } }
extension AxisMark { public func foregroundStyle<S>(_ style: S) -> some AxisMark where S: ShapeStyle { Inked_(m: self, s: AnyShapeStyle(style)) } }
@resultBuilder public struct AxisMarkBuilder { public static func buildExpression<C>(_ content: C) -> C where C: AxisMark { content }; public static func buildBlock<C>(_ content: C) -> C where C: AxisMark { content }; public static func buildBlock<A, B>(_ a: A, _ b: B) -> some AxisMark where A: AxisMark, B: AxisMark { Two_(a: a, b: b) } }
public protocol AxisContent { func _axes() -> _AxisAll }
public struct _AxisAll { var l: AxisLook_ }
public struct AxisMarks<Content>: AxisContent where Content: AxisMark { let c: Content, v: [Spot]?, n: Int?, p: AxisMarkPosition
    public init<Value>(preset: AxisMarkPreset = .automatic, position: AxisMarkPosition = .automatic, values: [Value], @AxisMarkBuilder content: @escaping () -> Content) where Value: Plottable { c = content(); v = values.map { spot($0) }; n = nil; p = position }
    public init(preset: AxisMarkPreset = .automatic, position: AxisMarkPosition = .automatic, values: AxisMarkValues = .automatic, @AxisMarkBuilder content: @escaping () -> Content) { c = content(); v = values.l; n = values.n; p = position }
    public func _axes() -> _AxisAll { var l = _AxisParts(); c._axis(&l); return .init(l: AxisLook_(values: v, count: n, grid: l.grid, words: l.words, ticks: l.ticks, far: p.n == 2 || p.n == 3)) } }
@resultBuilder public struct AxisContentBuilder { public static func buildExpression<C>(_ content: C) -> C where C: AxisContent { content }; public static func buildBlock<C>(_ content: C) -> C where C: AxisContent { content } }
public struct ScaleType { enum K { case linear, log }; let k: K; public static var linear: ScaleType { .init(k: .linear) }; public static var log: ScaleType { .init(k: .log) }; public static var date: ScaleType { .init(k: .linear) }; public static var category: ScaleType { .init(k: .linear) }; public static func symmetricLog(slopeAtZero: Double) -> ScaleType { .init(k: .linear) }; public static var squareRoot: ScaleType { .init(k: .linear) } }
public protocol ScaleDomain { func _ends() -> _ScaleEnds }
public struct _ScaleEnds { var lo: Double?, hi: Double? }
private func number(_ s: Spot) -> Double? { switch s { case .at(let d), .day(let d): return d; case .word: return nil } }
extension ClosedRange: ScaleDomain where Bound: Plottable { public func _ends() -> _ScaleEnds { .init(lo: number(spot(lowerBound)), hi: number(spot(upperBound))) } }
extension Array: ScaleDomain where Element: Plottable { public func _ends() -> _ScaleEnds { let l = compactMap { number(spot($0)) }; return .init(lo: l.min(), hi: l.max()) } }
struct Setup_ { var x = AxisLook_(grid: (nil, nil), words: true), y = AxisLook_(grid: (nil, nil), words: true, far: true), xe: _ScaleEnds?, ye: _ScaleEnds?, yk = ScaleType.K.linear, legend = true, inks: [(AnyHashable, AnyShapeStyle)] = [] }
private struct KSetup: EnvironmentKey { static var defaultValue: Setup_ { .init() } }
extension EnvironmentValues { var setup_: Setup_ { get { self[KSetup.self] } set { self[KSetup.self] = newValue } } }
extension View {
    private func set(_ f: @escaping (inout Setup_) -> Void) -> some View { transformEnvironment(\.setup_, transform: f) }
    public func chartXAxis(_ visibility: Visibility) -> some View { set { $0.x.hidden = visibility == .hidden } }
    public func chartYAxis(_ visibility: Visibility) -> some View { set { $0.y.hidden = visibility == .hidden } }
    public func chartXAxis<Content>(@AxisContentBuilder content: () -> Content) -> some View where Content: AxisContent { let l = content()._axes().l; return set { $0.x = l } }
    public func chartYAxis<Content>(@AxisContentBuilder content: () -> Content) -> some View where Content: AxisContent { let l = content()._axes().l; return set { $0.y = l } }
    public func chartLegend(_ visibility: Visibility) -> some View { set { $0.legend = visibility != .hidden } }
    public func chartXScale<Domain>(domain: Domain, type: ScaleType? = nil) -> some View where Domain: ScaleDomain { let e = domain._ends(); return set { $0.xe = e } }
    public func chartYScale<Domain>(domain: Domain, type: ScaleType? = nil) -> some View where Domain: ScaleDomain { let e = domain._ends(); return set { $0.ye = e; if let t = type { $0.yk = t.k } } }
    public func chartForegroundStyleScale<DataValue, S>(_ mapping: KeyValuePairs<DataValue, S>) -> some View where DataValue: Plottable, S: ShapeStyle { let l = mapping.map { (key($0.key), AnyShapeStyle($0.value)) }; return set { $0.inks = l } }
}

// MARK: - the chart

public struct Chart<Content>: View where Content: ChartContent {
    let content: Content
    @Environment(\.setup_) var setup: Setup_
    public init(@ChartContentBuilder content: () -> Content) { self.content = content() }
    public init<Data, C>(_ data: Data, @ChartContentBuilder content: @escaping (Data.Element) -> C) where Content == ForEach<Data, Data.Element.ID, C>, Data: RandomAccessCollection, C: ChartContent, Data.Element: Identifiable { self.content = ForEach(data, content: content) }
    public init<Data, ID, C>(_ data: Data, id: KeyPath<Data.Element, ID>, @ChartContentBuilder content: @escaping (Data.Element) -> C) where Content == ForEach<Data, ID, C>, Data: RandomAccessCollection, ID: Hashable, C: ChartContent { self.content = ForEach(data, id: id, content: content) }
    public var body: some View { Sheet_(l: marks(content, .init()), s: setup) }
}
struct Sheet_: NSViewRepresentable { let l: [Mark_], s: Setup_
    func makeNSView(context: Context) -> Paint_ { Paint_() }
    func updateNSView(_ v: Paint_, context: Context) { v.l = l; v.s = s; v.needsDisplay = true }
    func sizeThatFits(_ p: ProposedViewSize, nsView: Paint_, context: Context) -> CGSize? { CGSize(width: p.width.map { $0 == .infinity ? 1e7 : $0 } ?? 150, height: p.height.map { $0 == .infinity ? 1e7 : $0 } ?? 150) } }
final class Paint_: NSView {
    var l: [Mark_] = [], s = Setup_()
    override var isFlipped: Bool { true }
    private func steps(_ lo: Double, _ hi: Double, _ n: Int) -> [Double] { let raw = (hi - lo) / Double(max(n, 1)); if raw <= 0 || !raw.isFinite { return [lo] }; let p = pow(10, floor(log10(raw))), k = [1, 2, 2.5, 5, 10].map { $0 * p }.first { $0 >= raw * 0.99 } ?? raw; return Array(stride(from: (lo / k).rounded(.up) * k, through: hi + k * 1e-6, by: k)) }
    private func said(_ d: Double) -> String { d == d.rounded() && abs(d) < 1e7 ? String(Int(d)) : String(format: "%g", (d * 1000).rounded() / 1000) }
    override func draw(_ dirty: NSRect) {
        guard let c = NSGraphicsContext.current?.cgContext, bounds.width > 4, bounds.height > 4 else { return }
        var words: [String] = []; for m in l { if case .word(let w)? = m.x, !words.contains(w) { words.append(w) } }
        let band = !words.isEmpty, n = { (s: Spot?) -> Double? in switch s { case .at(let d)?, .day(let d)?: return d; case .word(let w)?: return words.firstIndex(of: w).map { Double($0) + 0.5 }; case nil: return nil } }
        var base: [String: Double] = [:]; var ys: [(Double, Double)?] = []; var groups: [AnyHashable] = []
        for m in l { guard let y = n(m.y) else { ys.append(nil); continue }; var lo = n(m.y2) ?? 0; var hi = y; if m.pile && (m.kind == .area || m.kind == .bar) && m.y2 == nil { let k = "\(m.kind)\(n(m.x) ?? 0)"; lo = base[k] ?? 0; hi = lo + y; base[k] = hi }; ys.append((lo, hi)); if let g = m.look.by ?? m.series, !groups.contains(g) { groups.append(g) } }
        let xs = l.compactMap { n($0.x) }, x0 = s.xe?.lo ?? (band ? 0 : xs.min() ?? 0), x1 = s.xe?.hi ?? (band ? Double(words.count) : xs.max() ?? 1), fill = l.contains { $0.kind != .line && $0.kind != .point }
        var y0 = s.ye?.lo ?? min(ys.compactMap { $0?.1 }.min() ?? 0, 0), y1 = s.ye?.hi ?? (ys.compactMap { $0?.1 }.max() ?? 1); _ = fill; if y1 <= y0 { y1 = y0 + 1 }; if s.ye == nil { let t = steps(y0, y1, 4); if t.count > 1 { let k = t[1] - t[0]; y1 = (y1 / k).rounded(.up) * k; y0 = (y0 / k).rounded(.down) * k } }
        let small = NSFont.systemFont(ofSize: 10), ink: [NSAttributedString.Key: Any] = [.font: small, .foregroundColor: NSColor.secondaryLabelColor]
        let ticks = s.y.hidden ? [] : s.y.values?.compactMap(n) ?? steps(y0, y1, s.y.count ?? 4), log = s.yk == .log
        var r = bounds; let wide = s.y.words && !s.y.hidden ? (ticks.map { (said($0) as NSString).size(withAttributes: ink).width }.max() ?? 0) + 6 : 0; r.size.width -= wide; if !s.y.far { r.origin.x += wide }; if s.x.words && !s.x.hidden { r.size.height -= 16 }
        let px = { (v: Double) -> CGFloat in r.minX + CGFloat((v - x0) / max(x1 - x0, 1e-12)) * r.width }, py = { (v: Double) -> CGFloat in let t = log ? (log10(max(v, 1e-12)) - log10(max(y0, 1e-12))) / max(log10(max(y1, 1e-12)) - log10(max(y0, 1e-12)), 1e-12) : (v - y0) / (y1 - y0); return r.maxY - CGFloat(min(max(t, -1), 2)) * r.height }
        for t in ticks { let y = py(t); if let g = s.y.grid { let p = CGPath(rect: CGRect(x: r.minX, y: y, width: r.width, height: g.1?.lineWidth ?? 0.5), transform: nil); (g.0 ?? AnyShapeStyle(Color(nsColor: .separatorColor)))._paint(c, r, p) }; if s.y.words { let w = said(t) as NSString, z = w.size(withAttributes: ink); w.draw(at: NSPoint(x: s.y.far ? r.maxX + 5 : r.minX - z.width - 5, y: min(max(y - z.height / 2, 0), bounds.height - z.height)), withAttributes: ink) } }
        if !s.x.hidden { if band { let w = r.width / CGFloat(words.count); for (i, k) in words.enumerated() { let z = (k as NSString).size(withAttributes: ink); if z.width <= w || i % Int((z.width / w).rounded(.up) + 1) == 0 { (k as NSString).draw(at: NSPoint(x: r.minX + w * (CGFloat(i) + 0.5) - z.width / 2, y: r.maxY + 3), withAttributes: ink) } } }
            else { var day = false; for m in l { if case .day? = m.x { day = true } }; let f = DateFormatter(); f.dateFormat = x1 - x0 > 86400 * 2 ? "MMM d" : "HH:mm"; for t in s.x.values?.compactMap(n) ?? steps(x0, x1, s.x.count ?? 4) { let x = px(t); if let g = s.x.grid { (g.0 ?? AnyShapeStyle(Color(nsColor: .separatorColor)))._paint(c, r, CGPath(rect: CGRect(x: x, y: r.minY, width: g.1?.lineWidth ?? 0.5, height: r.height), transform: nil)) }; if s.x.words { ((day ? f.string(from: Date(timeIntervalSinceReferenceDate: t)) : said(t)) as NSString).draw(at: NSPoint(x: x + 3, y: r.maxY + 3), withAttributes: ink) } } } }
        c.saveGState(); c.clip(to: r.insetBy(dx: -2, dy: -2))
        let own: [NSColor] = [.systemBlue, .systemGreen, .systemOrange, .systemPurple, .systemRed, .systemTeal, .systemYellow]
        let style = { (m: Mark_) -> AnyShapeStyle in if let k = m.look.style { return k }; if let g = m.look.by { if let k = self.s.inks.first(where: { $0.0 == g }) { return k.1 }; return AnyShapeStyle(Color(nsColor: own[(groups.firstIndex(of: g) ?? 0) % own.count])) }; return AnyShapeStyle(Color(nsColor: own[0])) }
        // lines and areas: everything of one series together
        var chains: [(AnyHashable, Mark_.Kind, [Int])] = []
        for (i, m) in l.enumerated() where m.kind == .line || m.kind == .area { let g = AnyHashable("\(m.kind)|\(m.series.map { "\($0)" } ?? "")|\(m.look.by.map { "\($0)" } ?? "")"); if let k = chains.firstIndex(where: { $0.0 == g }) { chains[k].2.append(i) } else { chains.append((g, m.kind, [i])) } }
        func curve(_ p: CGMutablePath, _ q: [CGPoint], _ w: InterpolationMethod.W, _ first: Bool) { guard let a = q.first else { return }; if first { p.move(to: a) } else { p.addLine(to: a) }; for i in 1..<max(q.count, 1) { switch w { case .linear: p.addLine(to: q[i]); case .step: p.addLine(to: CGPoint(x: q[i].x, y: q[i - 1].y)); p.addLine(to: q[i]); case .curve: let a = q[max(i - 2, 0)], b = q[i - 1], d = q[i], e = q[min(i + 1, q.count - 1)]; p.addCurve(to: d, control1: CGPoint(x: b.x + (d.x - a.x) / 6, y: b.y + (d.y - a.y) / 6), control2: CGPoint(x: d.x - (e.x - b.x) / 6, y: d.y - (e.y - b.y) / 6)) } } }
        c.saveGState(); for (_, k, ix) in chains.sorted(by: { $0.1 == .area && $1.1 != .area }) { let q = ix.compactMap { i -> (CGPoint, CGPoint)? in guard let x = n(l[i].x), let y = ys[i] else { return nil }; return (CGPoint(x: px(x), y: py(y.1)), CGPoint(x: px(x), y: py(y.0))) }, m = l[ix[0]], p = CGMutablePath(); if q.isEmpty { continue }; c.setAlpha(CGFloat(m.look.opacity)); curve(p, q.map { $0.0 }, m.look.way.w, true)
            if k == .area { curve(p, q.reversed().map { $0.1 }, m.look.way.w, false); p.closeSubpath(); style(m)._paint(c, r, p) } else { let w = m.look.stroke; var o: CGPath = p; if let d = w?.dash, !d.isEmpty { o = o.copy(dashingWithPhase: w!.dashPhase, lengths: d) }; style(m)._paint(c, r, o.copy(strokingWithWidth: w?.lineWidth ?? 2, lineCap: w?.lineCap ?? .round, lineJoin: w?.lineJoin ?? .round, miterLimit: 10)) } }; c.restoreGState()
        let slot = band ? r.width / CGFloat(words.count) : r.width / CGFloat(max(Set(xs).count, 1))
        for (i, m) in l.enumerated() { switch m.kind {
            case .bar: if let x = n(m.x), let y = ys[i] { let w = max(slot * 0.7, 1), a = py(y.1), b = py(y.0); style(m)._paint(c, r, CGPath(roundedRect: CGRect(x: px(x) - w / 2, y: min(a, b), width: w, height: abs(a - b)), cornerWidth: min(2, w / 2, abs(a - b) / 2), cornerHeight: min(2, w / 2, abs(a - b) / 2), transform: nil)) }
            case .point: if let x = n(m.x), let y = ys[i] { style(m)._paint(c, r, CGPath(ellipseIn: CGRect(x: px(x) - 3, y: py(y.1) - 3, width: 6, height: 6), transform: nil)) }
            case .rule: let w = m.look.stroke?.lineWidth ?? 1; if let x = n(m.x) { style(m)._paint(c, r, CGPath(rect: CGRect(x: px(x), y: r.minY, width: w, height: r.height), transform: nil)) } else if let y = ys[i] { style(m)._paint(c, r, CGPath(rect: CGRect(x: r.minX, y: py(y.1), width: r.width, height: w), transform: nil)) }
            default: break } }
        c.restoreGState()
    }
}
