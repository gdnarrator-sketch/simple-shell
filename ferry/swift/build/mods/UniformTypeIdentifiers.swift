// The Swift side of file types, over the class that the layer has. Written for SimpleOS from the public documentation.
import Foundation
import Kinds
public struct UTType: Hashable, Codable, CustomStringConvertible {
    let r: Kinds.UTType
    init(_ r: Kinds.UTType) { self.r = r }
    public init?(_ identifier: String) { guard let t = Kinds.UTType.named(identifier) else { return nil }; r = t }
    public init(exportedAs identifier: String, conformingTo parentType: UTType? = nil) { r = Kinds.UTType.named(identifier) ?? UTType.data.r }
    public init(importedAs identifier: String, conformingTo parentType: UTType? = nil) { r = Kinds.UTType.named(identifier) ?? UTType.data.r }
    public init?(filenameExtension: String, conformingTo supertype: UTType = .data) { guard let t = Kinds.UTType.ending(filenameExtension) else { return nil }; r = t }
    public init?(mimeType: String, conformingTo supertype: UTType = .data) { guard let t = Kinds.UTType.mime(mimeType) else { return nil }; r = t }
    public init(from decoder: Decoder) throws { self = UTType(try decoder.singleValueContainer().decode(String.self)) ?? .data }
    public func encode(to encoder: Encoder) throws { var c = encoder.singleValueContainer(); try c.encode(identifier) }
    public var identifier: String { r.identifier }
    public var preferredFilenameExtension: String? { r.preferredFilenameExtension }
    public var preferredMIMEType: String? { r.preferredMIMEType }
    public var localizedDescription: String? { identifier }
    public var description: String { identifier }
    public var isDynamic: Bool { identifier.hasPrefix("dyn.") }
    public var isDeclared: Bool { !isDynamic }
    public var isPublic: Bool { identifier.hasPrefix("public.") }
    public func conforms(to type: UTType) -> Bool { r.isA(type.r) }
    public func isSubtype(of type: UTType) -> Bool { self != type && conforms(to: type) }
    public func isSupertype(of type: UTType) -> Bool { self != type && type.conforms(to: self) }
    public static func == (a: UTType, b: UTType) -> Bool { a.identifier == b.identifier }
    public func hash(into h: inout Hasher) { h.combine(identifier) }
    static func of(_ s: String) -> UTType { UTType(Kinds.UTType.named(s) ?? Kinds.UTType.named("public.data")!) }
    public static var item: UTType { of("public.item") }
    public static var content: UTType { of("public.content") }
    public static var compositeContent: UTType { of("public.composite-content") }
    public static var diskImage: UTType { of("public.disk-image") }
    public static var data: UTType { of("public.data") }
    public static var directory: UTType { of("public.directory") }
    public static var resolvable: UTType { of("com.apple.resolvable") }
    public static var symbolicLink: UTType { of("public.symlink") }
    public static var executable: UTType { of("public.executable") }
    public static var mountPoint: UTType { of("com.apple.mount-point") }
    public static var aliasFile: UTType { of("com.apple.alias-file") }
    public static var urlBookmarkData: UTType { of("com.apple.bookmark") }
    public static var url: UTType { of("public.url") }
    public static var fileURL: UTType { of("public.file-url") }
    public static var text: UTType { of("public.text") }
    public static var plainText: UTType { of("public.plain-text") }
    public static var utf8PlainText: UTType { of("public.utf8-plain-text") }
    public static var utf16ExternalPlainText: UTType { of("public.utf16-external-plain-text") }
    public static var utf16PlainText: UTType { of("public.utf16-plain-text") }
    public static var delimitedText: UTType { of("public.delimited-values-text") }
    public static var commaSeparatedText: UTType { of("public.comma-separated-values-text") }
    public static var tabSeparatedText: UTType { of("public.tab-separated-values-text") }
    public static var utf8TabSeparatedText: UTType { of("public.utf8-tab-separated-values-text") }
    public static var rtf: UTType { of("public.rtf") }
    public static var html: UTType { of("public.html") }
    public static var xml: UTType { of("public.xml") }
    public static var yaml: UTType { of("public.yaml") }
    public static var sourceCode: UTType { of("public.source-code") }
    public static var assemblyLanguageSource: UTType { of("public.assembly-source") }
    public static var cSource: UTType { of("public.c-source") }
    public static var objectiveCSource: UTType { of("public.objective-c-source") }
    public static var swiftSource: UTType { of("public.swift-source") }
    public static var cPlusPlusSource: UTType { of("public.c-plus-plus-source") }
    public static var objectiveCPlusPlusSource: UTType { of("public.objective-c-plus-plus-source") }
    public static var cHeader: UTType { of("public.c-header") }
    public static var cPlusPlusHeader: UTType { of("public.c-plus-plus-header") }
    public static var script: UTType { of("public.script") }
    public static var appleScript: UTType { of("com.apple.applescript.text") }
    public static var osaScript: UTType { of("com.apple.applescript.script") }
    public static var osaScriptBundle: UTType { of("com.apple.applescript.script-bundle") }
    public static var javaScript: UTType { of("com.netscape.javascript-source") }
    public static var shellScript: UTType { of("public.shell-script") }
    public static var perlScript: UTType { of("public.perl-script") }
    public static var pythonScript: UTType { of("public.python-script") }
    public static var rubyScript: UTType { of("public.ruby-script") }
    public static var phpScript: UTType { of("public.php-script") }
    public static var json: UTType { of("public.json") }
    public static var propertyList: UTType { of("com.apple.property-list") }
    public static var xmlPropertyList: UTType { of("com.apple.xml-property-list") }
    public static var binaryPropertyList: UTType { of("com.apple.binary-property-list") }
    public static var pdf: UTType { of("com.adobe.pdf") }
    public static var rtfd: UTType { of("com.apple.rtfd") }
    public static var flatRTFD: UTType { of("com.apple.flat-rtfd") }
    public static var webArchive: UTType { of("com.apple.webarchive") }
    public static var image: UTType { of("public.image") }
    public static var jpeg: UTType { of("public.jpeg") }
    public static var tiff: UTType { of("public.tiff") }
    public static var gif: UTType { of("com.compuserve.gif") }
    public static var png: UTType { of("public.png") }
    public static var icns: UTType { of("com.apple.icns") }
    public static var bmp: UTType { of("com.microsoft.bmp") }
    public static var ico: UTType { of("com.microsoft.ico") }
    public static var rawImage: UTType { of("public.camera-raw-image") }
    public static var svg: UTType { of("public.svg-image") }
    public static var livePhoto: UTType { of("com.apple.live-photo") }
    public static var heif: UTType { of("public.heif") }
    public static var heic: UTType { of("public.heic") }
    public static var webP: UTType { of("org.webmproject.webp") }
    public static var threeDContent: UTType { of("public.3d-content") }
    public static var usd: UTType { of("com.pixar.universal-scene-description") }
    public static var usdz: UTType { of("com.pixar.universal-scene-description-mobile") }
    public static var realityFile: UTType { of("com.apple.reality") }
    public static var sceneKitScene: UTType { of("com.apple.scenekit.scene") }
    public static var arReferenceObject: UTType { of("com.apple.arobject") }
    public static var audiovisualContent: UTType { of("public.audiovisual-content") }
    public static var movie: UTType { of("public.movie") }
    public static var video: UTType { of("public.video") }
    public static var audio: UTType { of("public.audio") }
    public static var quickTimeMovie: UTType { of("com.apple.quicktime-movie") }
    public static var mpeg: UTType { of("public.mpeg") }
    public static var mpeg2Video: UTType { of("public.mpeg-2-video") }
    public static var mpeg2TransportStream: UTType { of("public.mpeg-2-transport-stream") }
    public static var mp3: UTType { of("public.mp3") }
    public static var mpeg4Movie: UTType { of("public.mpeg-4") }
    public static var mpeg4Audio: UTType { of("public.mpeg-4-audio") }
    public static var appleProtectedMPEG4Audio: UTType { of("com.apple.protected-mpeg-4-audio") }
    public static var appleProtectedMPEG4Video: UTType { of("com.apple.protected-mpeg-4-video") }
    public static var avi: UTType { of("public.avi") }
    public static var aiff: UTType { of("public.aiff-audio") }
    public static var wav: UTType { of("com.microsoft.waveform-audio") }
    public static var midi: UTType { of("public.midi-audio") }
    public static var playlist: UTType { of("public.playlist") }
    public static var m3uPlaylist: UTType { of("public.m3u-playlist") }
    public static var folder: UTType { of("public.folder") }
    public static var volume: UTType { of("public.volume") }
    public static var package: UTType { of("com.apple.package") }
    public static var bundle: UTType { of("com.apple.bundle") }
    public static var pluginBundle: UTType { of("com.apple.plugin") }
    public static var spotlightImporter: UTType { of("com.apple.metadata-importer") }
    public static var quickLookGenerator: UTType { of("com.apple.quicklook-generator") }
    public static var xpcService: UTType { of("com.apple.xpc-service") }
    public static var framework: UTType { of("com.apple.framework") }
    public static var application: UTType { of("com.apple.application") }
    public static var applicationBundle: UTType { of("com.apple.application-bundle") }
    public static var applicationExtension: UTType { of("com.apple.application-and-system-extension") }
    public static var unixExecutable: UTType { of("public.unix-executable") }
    public static var exe: UTType { of("com.microsoft.windows-executable") }
    public static var systemPreferencesPane: UTType { of("com.apple.systempreference.prefpane") }
    public static var archive: UTType { of("public.archive") }
    public static var gzip: UTType { of("org.gnu.gnu-zip-archive") }
    public static var bz2: UTType { of("public.bzip2-archive") }
    public static var zip: UTType { of("public.zip-archive") }
    public static var appleArchive: UTType { of("com.apple.archive") }
    public static var spreadsheet: UTType { of("public.spreadsheet") }
    public static var presentation: UTType { of("public.presentation") }
    public static var database: UTType { of("public.database") }
    public static var message: UTType { of("public.message") }
    public static var contact: UTType { of("public.contact") }
    public static var vCard: UTType { of("public.vcard") }
    public static var toDoItem: UTType { of("public.to-do-item") }
    public static var calendarEvent: UTType { of("public.calendar-event") }
    public static var emailMessage: UTType { of("public.email-message") }
    public static var internetLocation: UTType { of("com.apple.internet-location") }
    public static var internetShortcut: UTType { of("com.microsoft.internet-shortcut") }
    public static var font: UTType { of("public.font") }
    public static var bookmark: UTType { of("public.bookmark") }
    public static var pkcs12: UTType { of("com.rsa.pkcs-12") }
    public static var x509Certificate: UTType { of("public.x509-certificate") }
    public static var epub: UTType { of("org.idpf.epub-container") }
    public static var log: UTType { of("public.log") }
}
extension UTType: _ObjectiveCBridgeable {
    public func _bridgeToObjectiveC() -> Kinds.UTType { r }
    public static func _forceBridgeFromObjectiveC(_ x: Kinds.UTType, result: inout UTType?) { result = UTType(x) }
    public static func _conditionallyBridgeFromObjectiveC(_ x: Kinds.UTType, result: inout UTType?) -> Bool { result = UTType(x); return true }
    public static func _unconditionallyBridgeFromObjectiveC(_ x: Kinds.UTType?) -> UTType { UTType(x!) }
}
extension URL { public func appendingPathExtension(for contentType: UTType) -> URL { contentType.preferredFilenameExtension.map { appendingPathExtension($0) } ?? self }; public mutating func appendPathExtension(for contentType: UTType) { self = appendingPathExtension(for: contentType) } }
extension URLResourceValues { public var contentType: UTType? { (allValues[URLResourceKey("NSURLContentTypeKey")] as? Kinds.UTType).map { UTType($0) } } }
extension URL { public func appendingPathComponent(_ partialName: String, conformingTo contentType: UTType) -> URL { let u = appendingPathComponent(partialName); return u.pathExtension.isEmpty ? u.appendingPathExtension(for: contentType) : u } }
