// Extensions of apps, written for SimpleOS from the public documentation. There are none here, and that is what an app hears.
import Foundation
public struct AppExtensionIdentity: Hashable, Identifiable { let b: String, n: String; public var bundleIdentifier: String { b }; public var localizedName: String { n }; public var extensionPointIdentifier: String { "" }; public var id: String { b }
    public struct Identities: AsyncSequence { public typealias Element = [AppExtensionIdentity]
        public struct AsyncIterator: AsyncIteratorProtocol { var told = false; public mutating func next() async -> [AppExtensionIdentity]? { if told { return nil }; told = true; return [] } }
        public func makeAsyncIterator() -> AsyncIterator { .init() } }
    public struct Availability { public let enabledCount: Int, disabledCount: Int, unapprovedCount: Int, unelectedCount: Int }
    public static func matching(appExtensionPointIDs: String...) throws -> Identities { .init() }
    public static var availabilityUpdates: AsyncStream<Availability> { AsyncStream { $0.yield(.init(enabledCount: 0, disabledCount: 0, unapprovedCount: 0, unelectedCount: 0)) } } }
public struct AppExtensionProcess { public struct Configuration { let i: AppExtensionIdentity, f: () -> Void; public init(appExtensionIdentity: AppExtensionIdentity, onInterruption: @escaping () -> Void = {}) { i = appExtensionIdentity; f = onInterruption } }
    public init(configuration: Configuration) async throws { throw NSError(domain: "SimpleOS", code: 4, userInfo: [NSLocalizedDescriptionKey: "App extensions don't run here."]) }
    public func makeXPCConnection() throws -> NSXPCConnection { throw NSError(domain: "SimpleOS", code: 4) }; public func invalidate() {} }
