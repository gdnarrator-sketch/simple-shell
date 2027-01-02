import SwiftUI
import AppKit
struct Thing: Identifiable, Hashable { let id: Int; let name: String }
final class Store: ObservableObject { @Published var things = (1...6).map { Thing(id: $0, name: "Thing \($0)") }; @Published var saved = 0 }
@MainActor final class Starter: NSObject, NSApplicationDelegate { func applicationDidFinishLaunching(_ n: Notification) { print("delegate started"); DispatchQueue.main.asyncAfter(deadline: .now() + 2.5) { for w in NSApp.windows where w.isVisible { print("window", w.title, w.contentView?.frame.size ?? .zero, "tools", w.toolbar?.items.count ?? 0) }; print("menus", NSApp.mainMenu?.items.compactMap { $0.submenu.map { "\($0.title):\($0.items.count)" } } ?? []); print("done"); if CommandLine.arguments.count < 2 { exit(0) } } } }
@main struct Life: App {
    @NSApplicationDelegateAdaptor(Starter.self) var starter
    @StateObject var store = Store()
    var body: some Scene {
        WindowGroup("Life") { Main().environmentObject(store) }.commands { CommandGroup(replacing: .newItem) { Button("New Thing") { store.things.append(Thing(id: store.things.count + 1, name: "Another")) }.keyboardShortcut("n") }; CommandMenu("Things") { Button("Save") { store.saved += 1 }.keyboardShortcut("s"); Divider(); Toggle("On", isOn: .constant(true)) } }
        Window("About it", id: "about") { Text("All about it").padding() }
        Settings { Prefs() }
    }
}
struct Main: View {
    @EnvironmentObject var store: Store
    @AppStorage("picked") var last = 0
    @State var picked: Int?
    @State var find = ""
    @State var pop = false
    @Environment(\.openWindow) var openWindow
    var body: some View {
        NavigationSplitView { List(store.things, selection: $picked) { t in Label(t.name, systemImage: "star").badge(t.id).tag(t.id) }.navigationSplitViewColumnWidth(min: 150, ideal: 200, max: 300) } detail: {
            if let p = picked { Details(n: p) } else { ContentUnavailableView("Nothing picked", systemImage: "tray", description: Text("Pick a thing on the left.")) }
        }.navigationTitle("Life").navigationSubtitle("\(store.things.count) things").toolbar {
            ToolbarItem(placement: .primaryAction) { Button { openWindow(id: "about") } label: { Image(systemName: "info.circle") } }
            ToolbarItemGroup { Button("Save") { store.saved += 1 }; Button("More") { pop = true }.popover(isPresented: $pop) { Text("More of it").padding() } }
        }.onAppear { picked = 2; last = 2 }.task { try? await Task.sleep(nanoseconds: 300_000_000); store.saved = 5; print("task ran") }.onChange(of: store.saved) { a, b in print("saved", a, b) }.frame(minWidth: 620, minHeight: 360)
    }
}
struct Details: View { let n: Int; @State var at = CGSize.zero; @State var tab = 1; @State var on = true
    var body: some View { TabView(selection: $tab) {
        Grid(alignment: .leading) { GridRow { Text("Name"); Text("Thing \(n)") }; GridRow { Text("Number"); Text("\(n)").bold() }; Divider().gridCellUnsizedAxes(.horizontal); GridRow { Text("Switch"); Toggle("", isOn: $on).toggleStyle(.switch).labelsHidden() } }.padding().tabItem { Text("Facts") }.tag(1)
        ScrollView { LazyVGrid(columns: [GridItem(.adaptive(minimum: 60))]) { ForEach(0..<12, id: \.self) { i in RoundedRectangle(cornerRadius: 8).fill(Color.blue.opacity(0.2)).frame(height: 40).overlay(Text("\(i)")).border(Color.red) } }.padding() }.tabItem { Text("Tiles") }.tag(2)
        Circle().strokeBorder(Color.green, lineWidth: 4).frame(width: 60, height: 60).offset(at).gesture(DragGesture().onChanged { at = $0.translation }.onEnded { _ in at = .zero }).tabItem { Text("Move") }.tag(3)
    } } }
struct Prefs: View { @AppStorage("name") var name = "x"; var body: some View { Form { TextField("Name", text: $name); LabeledContent("Version", value: "1") }.padding().frame(width: 300) } }
