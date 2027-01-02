// How a symbol may move. Written for SimpleOS from the public documentation; our symbols keep still.
public struct SymbolEffectConfiguration: Hashable { let n: Int }
public protocol SymbolEffect: Hashable { var configuration: SymbolEffectConfiguration { get } }
extension SymbolEffect { public var configuration: SymbolEffectConfiguration { .init(n: 0) } }
public protocol IndefiniteSymbolEffect {}
public protocol DiscreteSymbolEffect {}
public protocol TransitionSymbolEffect {}
public protocol ContentTransitionSymbolEffect {}
public struct AutomaticSymbolEffect: SymbolEffect, TransitionSymbolEffect, ContentTransitionSymbolEffect { public init() {} }
public struct AppearSymbolEffect: SymbolEffect, IndefiniteSymbolEffect, TransitionSymbolEffect { public init() {}; public var up: Self { self }; public var down: Self { self }; public var byLayer: Self { self }; public var wholeSymbol: Self { self } }
public struct DisappearSymbolEffect: SymbolEffect, IndefiniteSymbolEffect, TransitionSymbolEffect { public init() {}; public var up: Self { self }; public var down: Self { self }; public var byLayer: Self { self }; public var wholeSymbol: Self { self } }
public struct BounceSymbolEffect: SymbolEffect, IndefiniteSymbolEffect, DiscreteSymbolEffect { public init() {}; public var up: Self { self }; public var down: Self { self }; public var byLayer: Self { self }; public var wholeSymbol: Self { self } }
public struct ScaleSymbolEffect: SymbolEffect, IndefiniteSymbolEffect { public init() {}; public var up: Self { self }; public var down: Self { self }; public var byLayer: Self { self }; public var wholeSymbol: Self { self } }
public struct PulseSymbolEffect: SymbolEffect, IndefiniteSymbolEffect, DiscreteSymbolEffect { public init() {}; public var byLayer: Self { self }; public var wholeSymbol: Self { self } }
public struct BreatheSymbolEffect: SymbolEffect, IndefiniteSymbolEffect, DiscreteSymbolEffect { public init() {}; public var plain: Self { self }; public var pulse: Self { self }; public var byLayer: Self { self }; public var wholeSymbol: Self { self } }
public struct WiggleSymbolEffect: SymbolEffect, IndefiniteSymbolEffect, DiscreteSymbolEffect { public init() {}; public var up: Self { self }; public var down: Self { self }; public var left: Self { self }; public var right: Self { self }; public var forward: Self { self }; public var backward: Self { self }; public var clockwise: Self { self }; public var counterClockwise: Self { self }; public var byLayer: Self { self }; public var wholeSymbol: Self { self } }
public struct RotateSymbolEffect: SymbolEffect, IndefiniteSymbolEffect, DiscreteSymbolEffect { public init() {}; public var clockwise: Self { self }; public var counterClockwise: Self { self }; public var byLayer: Self { self }; public var wholeSymbol: Self { self } }
public struct VariableColorSymbolEffect: SymbolEffect, IndefiniteSymbolEffect, DiscreteSymbolEffect { public init() {}; public var iterative: Self { self }; public var cumulative: Self { self }; public var reversing: Self { self }; public var nonReversing: Self { self }; public var hideInactiveLayers: Self { self }; public var dimInactiveLayers: Self { self } }
public struct ReplaceSymbolEffect: SymbolEffect, ContentTransitionSymbolEffect { public init() {}; public var downUp: Self { self }; public var upUp: Self { self }; public var offUp: Self { self }; public var byLayer: Self { self }; public var wholeSymbol: Self { self } }
extension SymbolEffect where Self == AutomaticSymbolEffect { public static var automatic: Self { .init() } }
extension SymbolEffect where Self == AppearSymbolEffect { public static var appear: Self { .init() } }
extension SymbolEffect where Self == DisappearSymbolEffect { public static var disappear: Self { .init() } }
extension SymbolEffect where Self == BounceSymbolEffect { public static var bounce: Self { .init() } }
extension SymbolEffect where Self == ScaleSymbolEffect { public static var scale: Self { .init() } }
extension SymbolEffect where Self == PulseSymbolEffect { public static var pulse: Self { .init() } }
extension SymbolEffect where Self == BreatheSymbolEffect { public static var breathe: Self { .init() } }
extension SymbolEffect where Self == WiggleSymbolEffect { public static var wiggle: Self { .init() } }
extension SymbolEffect where Self == RotateSymbolEffect { public static var rotate: Self { .init() } }
extension SymbolEffect where Self == VariableColorSymbolEffect { public static var variableColor: Self { .init() } }
extension SymbolEffect where Self == ReplaceSymbolEffect { public static var replace: Self { .init() } }
public struct SymbolEffectOptions: Hashable {
    var fast = 1.0, times: Int?, over = false
    public static var `default`: SymbolEffectOptions { .init() }
    public static var repeating: SymbolEffectOptions { .init(over: true) }; public var repeating: SymbolEffectOptions { var o = self; o.over = true; return o }
    public static var nonRepeating: SymbolEffectOptions { .init() }; public var nonRepeating: SymbolEffectOptions { var o = self; o.over = false; return o }
    public static func `repeat`(_ count: Int?) -> SymbolEffectOptions { .init(times: count) }; public func `repeat`(_ count: Int?) -> SymbolEffectOptions { var o = self; o.times = count; return o }
    public static func speed(_ speed: Double) -> SymbolEffectOptions { .init(fast: speed) }; public func speed(_ speed: Double) -> SymbolEffectOptions { var o = self; o.fast = speed; return o }
    public struct RepeatBehavior: Hashable { let n: Int; public static var continuous: Self { .init(n: -1) }; public static var periodic: Self { .init(n: 0) }; public static func periodic(_ count: Int? = nil, delay: Double? = nil) -> Self { .init(n: count ?? 0) } }
    public static func `repeat`(_ behavior: RepeatBehavior) -> SymbolEffectOptions { .init(over: behavior.n < 0) }; public func `repeat`(_ behavior: RepeatBehavior) -> SymbolEffectOptions { var o = self; o.over = behavior.n < 0; return o }
}
public struct DrawOnSymbolEffect: SymbolEffect, IndefiniteSymbolEffect, TransitionSymbolEffect { public init() {}; public var byLayer: Self { self }; public var wholeSymbol: Self { self }; public var individually: Self { self } }
public struct DrawOffSymbolEffect: SymbolEffect, IndefiniteSymbolEffect, TransitionSymbolEffect { public init() {}; public var byLayer: Self { self }; public var wholeSymbol: Self { self }; public var individually: Self { self }; public var reversed: Self { self }; public var nonReversed: Self { self } }
extension SymbolEffect where Self == DrawOnSymbolEffect { public static var drawOn: Self { .init() } }
extension SymbolEffect where Self == DrawOffSymbolEffect { public static var drawOff: Self { .init() } }
