// Is there a way out? The part of Network that tells programs whether the computer is connected. Written for SimpleOS, from the public documentation.
import Foundation
import Dispatch
public struct NWInterface: Hashable, CustomDebugStringConvertible {
    public enum InterfaceType: Hashable, Sendable { case other, wifi, cellular, wiredEthernet, loopback }
    public let name: String, type: InterfaceType, index: Int
    public var debugDescription: String { name }
}
public struct NWPath: Hashable {
    public enum Status: Hashable, Sendable { case satisfied, unsatisfied, requiresConnection }
    public enum UnsatisfiedReason: Hashable, Sendable { case notAvailable, cellularDenied, wifiDenied, localNetworkDenied }
    public let status: Status
    public let availableInterfaces: [NWInterface]
    let v4: Bool, v6: Bool
    public var unsatisfiedReason: UnsatisfiedReason { .notAvailable }
    public var isExpensive: Bool { false }
    public var isConstrained: Bool { false }
    public var supportsIPv4: Bool { v4 }
    public var supportsIPv6: Bool { v6 }
    public var supportsDNS: Bool { status == .satisfied }
    public func usesInterfaceType(_ type: NWInterface.InterfaceType) -> Bool { availableInterfaces.contains { $0.type == type } }
    static func now(_ only: NWInterface.InterfaceType?, _ never: [NWInterface.InterfaceType]) -> NWPath {
        var l: UnsafeMutablePointer<ifaddrs>?, all: [NWInterface] = [], v4 = false, v6 = false
        guard getifaddrs(&l) == 0 else { return NWPath(status: .satisfied, availableInterfaces: [], v4: true, v6: false) }
        defer { freeifaddrs(l) }
        var p = l
        while let a = p { p = a.pointee.ifa_next
            let f = Int32(bitPattern: UInt32(a.pointee.ifa_flags)); guard f & IFF_UP != 0, f & IFF_LOOPBACK == 0, let at = a.pointee.ifa_addr else { continue }
            let kind = Int32(at.pointee.sa_family); guard kind == AF_INET || kind == AF_INET6 else { continue }
            let n = String(cString: a.pointee.ifa_name), type: NWInterface.InterfaceType = .wiredEthernet
            if let o = only, o != type { continue }; if never.contains(type) { continue }
            if kind == AF_INET { v4 = true } else { v6 = true }
            if !all.contains(where: { $0.name == n }) { all.append(NWInterface(name: n, type: type, index: Int(if_nametoindex(n)))) }
        }
        return NWPath(status: v4 || v6 ? .satisfied : .unsatisfied, availableInterfaces: all, v4: v4, v6: v6)
    }
}
public final class NWPathMonitor {
    let only: NWInterface.InterfaceType?, never: [NWInterface.InterfaceType], lock = NSLock()
    var timer: DispatchSourceTimer?, seen: NWPath?
    public init() { only = nil; never = [] }
    public init(requiredInterfaceType: NWInterface.InterfaceType) { only = requiredInterfaceType; never = [] }
    public init(prohibitedInterfaceTypes: [NWInterface.InterfaceType]) { only = nil; never = prohibitedInterfaceTypes }
    deinit { timer?.cancel() }
    public var currentPath: NWPath { lock.lock(); defer { lock.unlock() }; return seen ?? NWPath.now(only, never) }
    public var pathUpdateHandler: ((NWPath) -> Void)?
    public private(set) var queue: DispatchQueue?
    public func start(queue: DispatchQueue) {
        guard timer == nil else { return }
        self.queue = queue; let t = DispatchSource.makeTimerSource(queue: queue); timer = t
        t.schedule(deadline: .now(), repeating: 5)
        t.setEventHandler { [weak self] in guard let s = self else { return }; let p = NWPath.now(s.only, s.never); s.lock.lock(); let new = s.seen != p; s.seen = p; s.lock.unlock(); if new { s.pathUpdateHandler?(p) } }
        t.resume()
    }
    public func cancel() { timer?.cancel(); timer = nil }
}
