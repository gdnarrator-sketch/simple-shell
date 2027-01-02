import SwiftUI
import AppKit
import Combine

final class Model: ObservableObject { @Published var n = 3; @Published var name = "Simple"; @Published var on = true }
struct Counter: View { @State var c = 0; let go: Bool; var body: some View { HStack { Text("Count \(c)"); Button("More") { c += 1 } }.onAppear { if go { DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { c = 42 } } } } }
struct Fields: View { @ObservedObject var m: Model
    var body: some View { VStack(alignment: .leading, spacing: 12) { Toggle("Show it", isOn: $m.on); TextField("Name", text: $m.name).frame(width: 180); Slider(value: .constant(0.4)).frame(width: 180); Text("\(m.name) has \(m.n)").foregroundColor(.secondary); if m.on { Text("It is on").bold() } }.padding() } }
struct Shapes: View { var body: some View { HStack(spacing: 10) { Rectangle().fill(Color.red).frame(width: 40, height: 40); Circle().fill(Color.blue).frame(width: 40, height: 40); RoundedRectangle(cornerRadius: 10).stroke(Color.green, lineWidth: 3).frame(width: 60, height: 40); LinearGradient(gradient: Gradient(colors: [.red, .yellow]), startPoint: .leading, endPoint: .trailing).frame(width: 60, height: 40).cornerRadius(8) }.padding(20).background(Color.white) } }
struct Words: View { var body: some View { VStack(spacing: 6) { Text("Large").font(.largeTitle); Text("Title").font(.title); Text("Head").font(.headline); Text("Body"); Text("Small").font(.caption); Divider(); Text("A longer line of words that does not fit beside the others and so has to go on in the next one.").frame(width: 200).multilineTextAlignment(.center) }.padding(10) } }
struct Bars: View { var body: some View { HStack { Text("Left"); Spacer(); Text("Right") }.frame(width: 240).padding(8).overlay(RoundedRectangle(cornerRadius: 6).stroke(Color.gray), alignment: .center) } }
struct Lists: View { var body: some View { VStack(alignment: .leading) { ForEach(0..<4) { i in HStack { Text("Row \(i)"); Image(nsImage: NSImage(named: NSImage.folderName)!).resizable().frame(width: 16, height: 16) } }; ForEach(["a", "b"], id: \.self) { Text($0) } }.padding() } }
struct Choice: View { @State var s = 1; var body: some View { VStack { Picker("Kind", selection: $s) { Text("One").tag(1); Text("Two").tag(2) }.frame(width: 180); Picker("", selection: $s) { Text("One").tag(1); Text("Two").tag(2) }.pickerStyle(SegmentedPickerStyle()).frame(width: 180) }.padding() } }
struct Measure: View { var body: some View { GeometryReader { g in Text("\(Int(g.size.width)) x \(Int(g.size.height))") }.frame(width: 150, height: 50).background(Color.yellow) } }
struct Wide: PreferenceKey { static var defaultValue: CGFloat = 0; static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = max(value, nextValue()) } }
struct Prefer: View { @State var w: CGFloat = 0; var body: some View { VStack(alignment: .leading) { ForEach(["tiny", "a longer one"], id: \.self) { t in Text(t).background(GeometryReader { g in Color.clear.preference(key: Wide.self, value: g.size.width) }) }; Text("widest \(Int(w))") }.onPreferenceChange(Wide.self) { w = $0 }.padding() } }
struct Edge_: NSViewRepresentable { func makeNSView(context: Context) -> NSTextField { NSTextField(labelWithString: "from AppKit") }; func updateNSView(_ v: NSTextField, context: Context) {} }
struct Look: ViewModifier { @Environment(\.colorScheme) var s; func body(content: Content) -> some View { content.padding(6).background(s == .dark ? Color.black : Color.orange) } }
struct Mixed: View { var body: some View { VStack { Edge_(); Text("dressed").modifier(Look()); ZStack(alignment: .bottomTrailing) { Color.gray.frame(width: 80, height: 40); Text("z") } }.padding() } }

let out = CommandLine.arguments[1]
let app = NSApplication.shared; app.setActivationPolicy(.accessory); app.appearance = NSAppearance(named: .aqua)
var windows: [(String, NSWindow)] = []
func show<V: View>(_ n: String, _ v: V) {
    let c = NSHostingController(rootView: v), w = NSWindow(contentViewController: c); w.title = n; w.setFrameOrigin(NSPoint(x: 100, y: 100)); w.orderFront(nil); windows.append((n, w)); print("made", n); fflush(stdout)
}
let m = Model()
show("counter", Counter(go: true).padding()); show("fields", Fields(m: m)); show("shapes", Shapes()); show("words", Words()); show("bars", Bars().padding()); show("lists", Lists()); show("choice", Choice()); show("measure", Measure().padding()); show("prefer", Prefer()); show("mixed", Mixed())
DispatchQueue.main.asyncAfter(deadline: .now() + 1) { m.n = 7; m.name = "Changed"; m.on = false }
let stay = CommandLine.arguments.count > 2
DispatchQueue.main.asyncAfter(deadline: .now() + 2) { var x: CGFloat = 20, y: CGFloat = 60, tall: CGFloat = 0; let top = NSScreen.main!.frame.height; for (_, w) in windows { let s = w.contentView!.fittingSize; w.setContentSize(s); if x + s.width > NSScreen.main!.frame.width - 20 { x = 20; y += tall + 60; tall = 0 }; w.setFrameTopLeftPoint(NSPoint(x: x, y: top - y)); x += s.width + 30; tall = max(tall, s.height) } }
DispatchQueue.main.asyncAfter(deadline: .now() + 3.5) {
    for (n, w) in windows { let v = w.contentView!; v.layoutSubtreeIfNeeded(); print(n, v.frame.size, v.fittingSize)
        if let r = v.bitmapImageRepForCachingDisplay(in: v.bounds) { NSGraphicsContext.saveGraphicsState(); NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: r); NSColor.windowBackgroundColor.setFill(); v.bounds.fill(); NSGraphicsContext.restoreGraphicsState(); v.cacheDisplay(in: v.bounds, to: r); try? r.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: out + "/" + n + ".png")) } }
    print("done"); if !stay { exit(0) }
}
app.run()
