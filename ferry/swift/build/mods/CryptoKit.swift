// The checksums of CryptoKit, written for SimpleOS from its public documentation, on top of the system's own functions in C.
import Foundation
import CommonCrypto
public protocol Digest: Hashable, ContiguousBytes, CustomStringConvertible, Sequence where Element == UInt8 { static var byteCount: Int { get } }
protocol Held: Digest { var b: [UInt8] { get } }
extension Held { public func withUnsafeBytes<R>(_ body: (UnsafeRawBufferPointer) throws -> R) rethrows -> R { try b.withUnsafeBytes(body) }; public func makeIterator() -> Array<UInt8>.Iterator { b.makeIterator() } }
private func told(_ n: String, _ b: [UInt8]) -> String { n + " digest: " + b.map { String(format: "%02x", $0) }.joined() }
public protocol HashFunction { associatedtype Digest: CryptoKiz.Digest; static var blockByteCount: Int { get }; init(); mutating func update(bufferPointer: UnsafeRawBufferPointer); func finalize() -> Digest }
extension HashFunction {
    public mutating func update<D>(data: D) where D: DataProtocol { for r in data.regions { r.withUnsafeBytes { update(bufferPointer: $0) } } }
    public static func hash<D>(data: D) -> Digest where D: DataProtocol { var h = Self(); h.update(data: data); return h.finalize() }
    public static func hash(bufferPointer: UnsafeRawBufferPointer) -> Digest { var h = Self(); h.update(bufferPointer: bufferPointer); return h.finalize() }
}
public struct SHA256Digest: Held { let b: [UInt8]; public static var byteCount: Int { 32 }; public var description: String { told("SHA256", b) } }
public struct SHA384Digest: Held { let b: [UInt8]; public static var byteCount: Int { 48 }; public var description: String { told("SHA384", b) } }
public struct SHA512Digest: Held { let b: [UInt8]; public static var byteCount: Int { 64 }; public var description: String { told("SHA512", b) } }
public struct SHA256: HashFunction { public typealias Digest = SHA256Digest; public static var byteCount: Int { 32 }; public static var blockByteCount: Int { 64 }; var c = CC_SHA256_CTX(); public init() { CC_SHA256_Init(&c) }; public mutating func update(bufferPointer p: UnsafeRawBufferPointer) { CC_SHA256_Update(&c, p.baseAddress, CC_LONG(p.count)) }; public func finalize() -> SHA256Digest { var k = c, o = [UInt8](repeating: 0, count: 32); CC_SHA256_Final(&o, &k); return .init(b: o) } }
public struct SHA384: HashFunction { public typealias Digest = SHA384Digest; public static var byteCount: Int { 48 }; public static var blockByteCount: Int { 128 }; var c = CC_SHA512_CTX(); public init() { CC_SHA384_Init(&c) }; public mutating func update(bufferPointer p: UnsafeRawBufferPointer) { CC_SHA384_Update(&c, p.baseAddress, CC_LONG(p.count)) }; public func finalize() -> SHA384Digest { var k = c, o = [UInt8](repeating: 0, count: 48); CC_SHA384_Final(&o, &k); return .init(b: o) } }
public struct SHA512: HashFunction { public typealias Digest = SHA512Digest; public static var byteCount: Int { 64 }; public static var blockByteCount: Int { 128 }; var c = CC_SHA512_CTX(); public init() { CC_SHA512_Init(&c) }; public mutating func update(bufferPointer p: UnsafeRawBufferPointer) { CC_SHA512_Update(&c, p.baseAddress, CC_LONG(p.count)) }; public func finalize() -> SHA512Digest { var k = c, o = [UInt8](repeating: 0, count: 64); CC_SHA512_Final(&o, &k); return .init(b: o) } }
public enum Insecure {
    public struct SHA1Digest: Held { let b: [UInt8]; public static var byteCount: Int { 20 }; public var description: String { told("SHA1", b) } }
    public struct MD5Digest: Held { let b: [UInt8]; public static var byteCount: Int { 16 }; public var description: String { told("MD5", b) } }
    public struct SHA1: HashFunction { public typealias Digest = SHA1Digest; public static var byteCount: Int { 20 }; public static var blockByteCount: Int { 64 }; var c = CC_SHA1_CTX(); public init() { CC_SHA1_Init(&c) }; public mutating func update(bufferPointer p: UnsafeRawBufferPointer) { CC_SHA1_Update(&c, p.baseAddress, CC_LONG(p.count)) }; public func finalize() -> SHA1Digest { var k = c, o = [UInt8](repeating: 0, count: 20); CC_SHA1_Final(&o, &k); return .init(b: o) } }
    public struct MD5: HashFunction { public typealias Digest = MD5Digest; public static var byteCount: Int { 16 }; public static var blockByteCount: Int { 64 }; var c = CC_MD5_CTX(); public init() { CC_MD5_Init(&c) }; public mutating func update(bufferPointer p: UnsafeRawBufferPointer) { CC_MD5_Update(&c, p.baseAddress, CC_LONG(p.count)) }; public func finalize() -> MD5Digest { var k = c, o = [UInt8](repeating: 0, count: 16); CC_MD5_Final(&o, &k); return .init(b: o) } }
}
public struct SymmetricKeySize { public let bitCount: Int; public init(bitCount: Int) { self.bitCount = bitCount }; public static var bits128: Self { .init(bitCount: 128) }; public static var bits192: Self { .init(bitCount: 192) }; public static var bits256: Self { .init(bitCount: 256) } }
public struct SymmetricKey: ContiguousBytes, Equatable { let b: [UInt8]; public var bitCount: Int { b.count * 8 }; public init<D>(data: D) where D: ContiguousBytes { b = data.withUnsafeBytes { Array($0) } }; public init(size: SymmetricKeySize) { b = (0..<size.bitCount / 8).map { _ in .random(in: 0...255) } }; public func withUnsafeBytes<R>(_ body: (UnsafeRawBufferPointer) throws -> R) rethrows -> R { try b.withUnsafeBytes(body) } }
