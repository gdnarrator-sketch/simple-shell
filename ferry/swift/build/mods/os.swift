// The system's log, for programs that write to it. Nothing is kept. Written for SimpleOS from the public documentation.
import Logs
extension OSLogType { public static var `default`: OSLogType { OSLogType(rawValue: 0) }; public static var info: OSLogType { OSLogType(rawValue: 1) }; public static var debug: OSLogType { OSLogType(rawValue: 2) }; public static var error: OSLogType { OSLogType(rawValue: 16) }; public static var fault: OSLogType { OSLogType(rawValue: 17) } }
private let one = OSLog()
extension OSLog { public static var `default`: OSLog { one }; public static var disabled: OSLog { one }; public convenience init(subsystem: String, category: String) { self.init() }; public func isEnabled(type: OSLogType) -> Bool { false } }
public func os_log(_ message: StaticString, dso: UnsafeRawPointer? = #dsohandle, log: OSLog = .default, type: OSLogType = .default, _ args: CVarArg...) {}
public func os_log(_ type: OSLogType, dso: UnsafeRawPointer = #dsohandle, log: OSLog = .default, _ message: StaticString, _ args: CVarArg...) {}
public struct Logger { public var logObject: OSLog; public init(subsystem: String, category: String) { logObject = OSLog(subsystem: subsystem, category: category) }; public init() { logObject = .default }; public init(_ logObj: OSLog) { logObject = logObj } }
import Darwin
@frozen public struct OSAllocatedUnfairLock<State>: @unchecked Sendable { @usableFromInline let __lock: ManagedBuffer<State, os_unfair_lock_s>
    public init(uncheckedState initialState: State) { __lock = ManagedBuffer<State, os_unfair_lock_s>.create(minimumCapacity: 1) { b in b.withUnsafeMutablePointerToElements { $0.initialize(to: os_unfair_lock_s()) }; return initialState } }
    public init(initialState: State) where State: Sendable { self.init(uncheckedState: initialState) }
    public func withLockUnchecked<R>(_ body: (inout State) throws -> R) rethrows -> R { try __lock.withUnsafeMutablePointers { s, l in os_unfair_lock_lock(l); defer { os_unfair_lock_unlock(l) }; return try body(&s.pointee) } }
    public func withLock<R>(_ body: (inout State) throws -> R) rethrows -> R { try withLockUnchecked(body) }
    public func withLockIfAvailableUnchecked<R>(_ body: (inout State) throws -> R) rethrows -> R? { try __lock.withUnsafeMutablePointers { s, l in guard os_unfair_lock_trylock(l) else { return nil }; defer { os_unfair_lock_unlock(l) }; return try body(&s.pointee) } } }
extension OSAllocatedUnfairLock where State == () { public init() { self.init(uncheckedState: ()) }; public func lock() { __lock.withUnsafeMutablePointerToElements { os_unfair_lock_lock($0) } }; public func unlock() { __lock.withUnsafeMutablePointerToElements { os_unfair_lock_unlock($0) } }; public func lockIfAvailable() -> Bool { __lock.withUnsafeMutablePointerToElements { os_unfair_lock_trylock($0) } } }
