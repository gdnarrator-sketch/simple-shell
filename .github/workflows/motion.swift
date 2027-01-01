// Glass Motion: plays Liquid Glass reactions (press, drag, hover, appear, join, light/dark) in its own window and keeps the frames with their times.
import AppKit
import SwiftUI
let W: CGFloat = 640, H: CGFloat = 400
let out = URL(fileURLWithPath: ProcessInfo.processInfo.environment["METER_OUT"]!)
final class Win: NSWindow { override var canBecomeKey: Bool { true }; override var canBecomeMain: Bool { true } }
final class State: ObservableObject { @Published var shown = true; @Published var gap: CGFloat = 80; @Published var big = false; @Published var back = 0 }
let st = State()
struct Back: View {
    var kind: Int
    var body: some View {
        Canvas { c, s in
            let r = CGRect(origin: .zero, size: s)
            switch kind {
            case 1: c.fill(Path(r), with: .color(.white))
            case 2: c.fill(Path(r), with: .color(.black))
            case 3: c.fill(Path(r), with: .color(Color(.sRGB, red: 0.5, green: 0.5, blue: 0.5)))
            default:
                c.fill(Path(r), with: .color(Color(.sRGB, red: 0.25, green: 0.45, blue: 0.75)))
                for x in stride(from: 0.0, to: s.width, by: 20) { c.fill(Path(CGRect(x: x, y: 0, width: 2, height: s.height)), with: .color(.white)) }
                for y in stride(from: 0.0, to: s.height, by: 20) { c.fill(Path(CGRect(x: 0, y: y, width: s.width, height: 2)), with: .color(.black)) }
            }
        }
    }
}
struct Root: View {
    @ObservedObject var s: State
    let part: String
    @Namespace var ns
    var body: some View {
        ZStack {
            Back(kind: s.back)
            switch part {
            case "capsule": Color.clear.frame(width: 160, height: 44).contentShape(Capsule()).glassEffect(.regular.interactive(), in: .capsule)
            case "circle": Color.clear.frame(width: 44, height: 44).contentShape(Circle()).glassEffect(.regular.interactive(), in: .circle)
            case "tile": Color.clear.frame(width: 140, height: 140).contentShape(Rectangle()).glassEffect(.regular.interactive(), in: .rect(cornerRadius: 32))
            case "clear": Color.clear.frame(width: 160, height: 44).contentShape(Capsule()).glassEffect(.clear.interactive(), in: .capsule)
            case "button": Button(action: {}) { Color.clear.frame(width: 120, height: 24) }.buttonStyle(.glass).controlSize(.large)
            case "appear": GlassEffectContainer(spacing: 40) { if s.shown { Color.clear.frame(width: 240, height: 140).glassEffect(.regular, in: .rect(cornerRadius: 32)).glassEffectTransition(.materialize) } }
            case "join": GlassEffectContainer(spacing: 40) { HStack(spacing: s.gap) {
                Color.clear.frame(width: 100, height: 100).glassEffect(.regular, in: .circle).glassEffectID("a", in: ns)
                Color.clear.frame(width: 100, height: 100).glassEffect(.regular, in: .circle).glassEffectID("b", in: ns) } }
            case "morph": GlassEffectContainer(spacing: 40) { HStack(spacing: 12) {
                Color.clear.frame(width: 60, height: 60).glassEffect(.regular, in: .circle).glassEffectID("a", in: ns)
                if s.big { Color.clear.frame(width: 60, height: 60).glassEffect(.regular, in: .circle).glassEffectID("b", in: ns) } } }
            case "grow": Color.clear.frame(width: s.big ? 300 : 64, height: s.big ? 260 : 64).glassEffect(.regular, in: .rect(cornerRadius: 32))
            default: Color.clear.frame(width: 160, height: 44).glassEffect(.regular, in: .capsule)
            }
        }.frame(width: W, height: H).ignoresSafeArea()
    }
}
typealias Old = @convention(c) (CGRect, UInt32, UInt32, UInt32) -> Unmanaged<CGImage>?
let old = unsafeBitCast(dlsym(UnsafeMutableRawPointer(bitPattern: -2), "CGWindowListCreateImage")!, to: Old.self)
final class App: NSObject, NSApplicationDelegate {
    var win: Win!, log: [String] = []
    func wait(_ t: Double) {
        let end = Date(timeIntervalSinceNow: t)
        repeat { autoreleasepool { if let e = NSApp.nextEvent(matching: .any, until: end, inMode: .default, dequeue: true) { NSApp.sendEvent(e) } } } while Date() < end
    }
    func mouse(_ k: NSEvent.EventType, _ x: CGFloat, _ y: CGFloat) {
        let e = NSEvent.mouseEvent(with: k, location: NSPoint(x: W / 2 + x, y: H / 2 - y), modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: win.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: k == .leftMouseUp ? 0 : 1)!
        NSApp.postEvent(e, atStart: false)
    }
    /// Plays `steps` (seconds, what) while another thread photographs the window as fast as it can.
    func play(_ name: String, _ part: String, back: Int, dark: Bool, _ len: Double, _ steps: [(Double, () -> Void)]) {
        st.back = back; win.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
        win.contentView = NSHostingView(rootView: Root(s: st, part: part)); wait(0.8)
        let id = UInt32(win.windowNumber), t0 = CACurrentMediaTime()
        var got: [(Double, CGImage)] = []; let done = DispatchSemaphore(value: 0)
        Thread.detachNewThread {
            while true {
                let t = CACurrentMediaTime() - t0; if t > len { break }
                if let i = old(.null, 8, id, 1 | 8)?.takeRetainedValue() {
                    // a copy of the middle, so that the frame is really finished
                    let s = CGFloat(i.width) / W, w = Int(440 * s), h = Int(320 * s)
                    let c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
                    c.draw(i, in: CGRect(x: -100 * s, y: -40 * s, width: CGFloat(i.width), height: CGFloat(i.height)))
                    got.append((t, c.makeImage()!))
                }
                Thread.sleep(forTimeInterval: 0.002)
            }
            done.signal()
        }
        for (at, f) in steps { let w = at - (CACurrentMediaTime() - t0); if w > 0 { wait(w) }; log.append(String(format: "%@ step %.4f", name, CACurrentMediaTime() - t0)); f() }
        while done.wait(timeout: .now()) != .success { wait(0.005) }
        let d = out.appendingPathComponent(name); try? FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
        for (i, (t, p)) in got.enumerated() {
            let u = d.appendingPathComponent(String(format: "%03d-%.4f.png", i, t))
            let q = CGImageDestinationCreateWithURL(u as CFURL, "public.png" as CFString, 1, nil)!; CGImageDestinationAddImage(q, p, nil); CGImageDestinationFinalize(q)
        }
        log.append("\(name) frames \(got.count) in \(len)")
    }
    func applicationDidFinishLaunching(_ n: Notification) {
        let f = NSScreen.main!.visibleFrame
        win = Win(contentRect: NSRect(x: (f.midX - W / 2).rounded(), y: (f.midY - H / 2).rounded(), width: W, height: H), styleMask: [.borderless], backing: .buffered, defer: false)
        win.colorSpace = .sRGB; win.hasShadow = false; win.level = .floating; win.acceptsMouseMovedEvents = true
        win.makeKeyAndOrderFront(nil); NSApp.activate(ignoringOtherApps: true)
        perform(#selector(run), with: nil, afterDelay: 0.2)
    }
    @objc func run() {
        for dark in [false, true] {
            let l = dark ? "dark" : "light"
            for part in ["capsule", "circle", "tile", "clear", "button"] {
                for b in [0, 3] { play("\(l)-press-\(part)-\(b)", part, back: b, dark: dark, 1.7, [(0.1, { self.mouse(.mouseMoved, 0, 0) }), (0.25, { self.mouse(.leftMouseDown, 0, 0) }), (0.9, { self.mouse(.leftMouseUp, 0, 0) })]) }
            }
            var drag: [(Double, () -> Void)] = []
            drag.append((0.1, { self.mouse(.leftMouseDown, 0, 0) }))
            for i in 1...20 { let at: Double = 0.3 + Double(i) / 60.0; let x = CGFloat(i * 3); drag.append((at, { self.mouse(.leftMouseDragged, x, 0) })) }
            drag.append((1.1, { self.mouse(.leftMouseUp, 60, 0) }))
            for p in ["capsule", "circle"] { play("\(l)-drag-\(p)", p, back: 0, dark: dark, 2.0, drag) }
            for b in [0, 3] {
                st.shown = true; play("\(l)-leave-\(b)", "appear", back: b, dark: dark, 1.3, [(0.1, { withAnimation { st.shown = false } })])
                play("\(l)-appear-\(b)", "appear", back: b, dark: dark, 1.3, [(0.1, { withAnimation { st.shown = true } })])
                st.gap = 80; play("\(l)-join-\(b)", "join", back: b, dark: dark, 1.6, [(0.1, { withAnimation(.linear(duration: 1.2)) { st.gap = -20 } })])
                play("\(l)-part-\(b)", "join", back: b, dark: dark, 1.6, [(0.1, { withAnimation(.linear(duration: 1.2)) { st.gap = 80 } })])
                st.big = false; play("\(l)-split-\(b)", "morph", back: b, dark: dark, 1.5, [(0.1, { withAnimation { st.big = true } })])
                play("\(l)-merge-\(b)", "morph", back: b, dark: dark, 1.5, [(0.1, { withAnimation { st.big = false } })])
                play("\(l)-grow-\(b)", "grow", back: b, dark: dark, 1.5, [(0.1, { withAnimation { st.big = true } })]); st.big = false
            }
            play("\(l)-to-black", "", back: 1, dark: dark, 1.5, [(0.1, { st.back = 2 })]); play("\(l)-to-white", "", back: 2, dark: dark, 1.5, [(0.1, { st.back = 1 })])
        }
        try? log.joined(separator: "\n").write(to: out.appendingPathComponent("motion.txt"), atomically: true, encoding: .utf8)
        NSApp.terminate(nil)
    }
}
let app = NSApplication.shared; app.setActivationPolicy(.regular); let d = App(); app.delegate = d; app.run()
