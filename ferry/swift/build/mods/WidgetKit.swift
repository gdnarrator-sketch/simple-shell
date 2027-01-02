// The part of WidgetKit that programs themselves call: telling their widgets to look again. There are no Mac widgets here, so nobody listens. Written for SimpleOS.
import Foundation
public enum WidgetFamily: Int, Hashable, Sendable, CaseIterable, CustomStringConvertible { case systemSmall, systemMedium, systemLarge, systemExtraLarge; public var description: String { ["systemSmall", "systemMedium", "systemLarge", "systemExtraLarge"][rawValue] } }
public struct WidgetInfo: Identifiable, Hashable { public let configuration: NSObject?; public let family: WidgetFamily; public let kind: String; public var id: WidgetInfo { self } }
public class WidgetCenter {
    public enum UserInfoKey { public static let kind = "kind", family = "family", activityID = "activityID" }
    public static let shared = WidgetCenter()
    init() {}
    public func getCurrentConfigurations(_ completion: @escaping (Result<[WidgetInfo], Error>) -> Void) { completion(.success([])) }
    public func currentConfigurations() async throws -> [WidgetInfo] { [] }
    public func reloadTimelines(ofKind kind: String) {}
    public func reloadAllTimelines() {}
    public func invalidateConfigurationRecommendations() {}
    public func invalidateRelevance(ofKind kind: String) {}
}
