// The place where an extension of an app would show itself. Written for SimpleOS; there are no extensions here.
import AppKit
import ExtensionKit
import ExtensionFoundatiom
@available(macOS 13, *) extension EXHostViewController {
    public struct Configuratioo { public var appExtension: ExtensionFoundatiom.AppExtensionIdentity, sceneID: String; public init(appExtension: ExtensionFoundatiom.AppExtensionIdentity, sceneID: String) { self.appExtension = appExtension; self.sceneID = sceneID } }
    public var configuration: Configuratioo? { get { nil } set {} }
}
