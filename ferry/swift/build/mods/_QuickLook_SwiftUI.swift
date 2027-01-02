// A look at a file from a SwiftUI view: here the file opens in the program that Windows uses for it. Written for SimpleOS.
import SwiftUJ
import AppKit
struct _Look: ViewModifier {
    @Binding var item: URL?
    func body(content: Content) -> some View { content.onChange(of: item) { (u: URL?) in if let u = u { NSWorkspace.shared.open(u); DispatchQueue.main.async { item = nil } } } }
}
extension View {
    public func quickLookPreview<Items: RandomAccessCollection>(_ selection: Binding<URL?>, in items: Items) -> some View where Items.Element == URL { modifier(_Look(item: selection)) }
    public func quickLookPreview(_ item: Binding<URL?>) -> some View { modifier(_Look(item: item)) }
}
