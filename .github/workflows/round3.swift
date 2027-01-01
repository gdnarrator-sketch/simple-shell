// Glass Meter: shows Liquid Glass through Apple's public NSGlassEffectView over test patterns and keeps exact pictures of its own window.
// It looks at nothing but its own window.
import AppKit
import ScreenCaptureKit
import SwiftUI

let env = ProcessInfo.processInfo.environment
let unattended = env["METER_AUTO"] != nil
let W = 1120, H = 620

final class Win: NSWindow { override var canBecomeKey: Bool { true }; override var canBecomeMain: Bool { true } }

struct Shape { let x: CGFloat, y: CGFloat, w: CGFloat, h: CGFloat, r: CGFloat }
let shapes: [Shape] = [
    .init(x: 40, y: 40, w: 44, h: 44, r: 22), .init(x: 130, y: 40, w: 160, h: 44, r: 22), .init(x: 340, y: 30, w: 292, h: 64, r: 32),
    .init(x: 680, y: 30, w: 400, h: 80, r: 26), .init(x: 40, y: 150, w: 140, h: 140, r: 32), .init(x: 230, y: 150, w: 64, h: 64, r: 32),
    .init(x: 230, y: 250, w: 36, h: 24, r: 12), .init(x: 40, y: 340, w: 240, h: 240, r: 12), .init(x: 340, y: 150, w: 292, h: 430, r: 32),
    .init(x: 680, y: 160, w: 400, h: 240, r: 26), .init(x: 680, y: 450, w: 180, h: 130, r: 65), .init(x: 910, y: 450, w: 170, h: 130, r: 0),
]

struct Pieces: View {
    let glass: Glass
    var body: some View {
        ZStack(alignment: .topLeading) {
            ForEach(0..<shapes.count, id: \.self) { i in
                let s = shapes[i]
                let v = Color.clear.frame(width: s.w, height: s.h)
                Group { if s.r * 2 >= min(s.w, s.h) { v.glassEffect(glass, in: .capsule) } else { v.glassEffect(glass, in: .rect(cornerRadius: s.r)) } }.offset(x: s.x, y: s.y)
            }
        }.frame(width: CGFloat(W), height: CGFloat(H), alignment: .topLeading).ignoresSafeArea()
    }
}
final class Meter: NSObject, NSApplicationDelegate {
    var win: Win!, back: NSView!, over: NSView!
    var scale: CGFloat = 2
    var dir = URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Glass Measurements")
    var log: [String] = []
    var count = 0
    var useSC = false
    let srgb = CGColorSpace(name: CGColorSpace.sRGB)!

    /// Waits while clicks and everything else macOS sends still reach the program.
    func wait(_ t: Double) {
        let end = Date(timeIntervalSinceNow: t)
        repeat { autoreleasepool { if let e = NSApp.nextEvent(matching: .any, until: end, inMode: .default, dequeue: true) { NSApp.sendEvent(e) } } } while Date() < end
    }
    func say(_ t: String) { print(t); fflush(stdout); log.append(t); tell() }

    // ---- patterns, drawn pixel by pixel
    func picture(_ f: (Int, Int) -> (UInt8, UInt8, UInt8)) -> CGImage {
        let w = Int(CGFloat(W) * scale), h = Int(CGFloat(H) * scale)
        var d = [UInt8](repeating: 255, count: w * h * 4)
        d.withUnsafeMutableBufferPointer { p in
            for y in 0..<h { for x in 0..<w { let c = f(x, y); let o = (y * w + x) * 4; p[o] = c.0; p[o + 1] = c.1; p[o + 2] = c.2 } }
        }
        let cx = CGContext(data: &d, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: srgb, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
        return cx.makeImage()!
    }
    /// A wave `period` points long; position can be read back from four of them.
    func wave(_ period: Double, _ phase: Int, down: Bool, mid: Double = 0.5, amp: Double = 0.25) -> CGImage {
        let n = Int(CGFloat(down ? H : W) * scale)
        let row = (0..<n).map { i -> UInt8 in
            let p = (Double(i) + 0.5) / Double(scale)
            return UInt8(max(0, min(255, (255 * (mid + amp * cos(2 * .pi * (p / period) + .pi / 2 * Double(phase)))).rounded())))
        }
        return picture { x, y in let v = row[down ? y : x]; return (v, v, v) }
    }
    func flat(_ r: Int, _ g: Int, _ b: Int) -> CGImage { let c = (UInt8(r), UInt8(g), UInt8(b)); return picture { _, _ in c } }
    func show(_ i: CGImage) {
        CATransaction.begin(); CATransaction.setDisableActions(true)
        back.layer!.contents = i; back.layer!.contentsScale = scale
        CATransaction.commit()
    }

    // ---- pictures of this window only
    typealias Old = @convention(c) (CGRect, UInt32, UInt32, UInt32) -> Unmanaged<CGImage>?
    lazy var old: Old? = { dlsym(UnsafeMutableRawPointer(bitPattern: -2), "CGWindowListCreateImage").map { unsafeBitCast($0, to: Old.self) } }()
    func takeOld() -> CGImage? { old?(.null, 8, UInt32(win.windowNumber), 1 | 8)?.takeRetainedValue() }
    func takeSC() -> CGImage? {
        var out: CGImage?; var done = false
        SCShareableContent.getWithCompletionHandler { c, e in
            guard let w = c?.windows.first(where: { $0.windowID == CGWindowID(self.win.windowNumber) }) else { self.log.append("sc: \(String(describing: e))"); done = true; return }
            let f = SCContentFilter(desktopIndependentWindow: w), k = SCStreamConfiguration()
            k.width = Int(CGFloat(W) * self.scale); k.height = Int(CGFloat(H) * self.scale); k.showsCursor = false; k.ignoreShadowsSingleWindow = true
            k.captureResolution = .best; k.colorSpaceName = CGColorSpace.sRGB
            SCScreenshotManager.captureImage(contentFilter: f, configuration: k) { i, e in out = i; if let e { self.log.append("sc: \(e)") }; done = true }
        }
        let end = Date(timeIntervalSinceNow: 8)
        while !done && Date() < end { wait(0.01) }
        return out
    }
    func take() -> CGImage? { useSC ? takeSC() : takeOld() }
    func keep(_ i: CGImage?, _ name: String) {
        guard let i else { log.append("none \(name)"); return }
        let u = dir.appendingPathComponent(name + ".png")
        try? FileManager.default.createDirectory(at: u.deletingLastPathComponent(), withIntermediateDirectories: true)
        guard let d = CGImageDestinationCreateWithURL(u as CFURL, "public.png" as CFString, 1, nil) else { return }
        CGImageDestinationAddImage(d, i, nil); CGImageDestinationFinalize(d); count += 1
    }
    var wantFront = true
    lazy var note: NSTextField = {
        let t = NSTextField(labelWithString: "Click here once to start. Then please leave the Mac alone for 3 minutes.")
        t.font = .boldSystemFont(ofSize: 24); t.textColor = .white; t.drawsBackground = true; t.backgroundColor = .black; t.alignment = .center
        t.frame = NSRect(x: 100, y: 270, width: 920, height: 60); return t
    }()
    /// Waits for the click that brings the window to the front, but never for good.
    var gaveUp = false
    func front() {
        if gaveUp || (win.isKeyWindow && NSApp.isActive) { return }
        NSApp.activate(ignoringOtherApps: true); win.makeKeyAndOrderFront(nil); wait(0.5)
        if win.isKeyWindow && NSApp.isActive { return }
        win.contentView!.addSubview(note); say("Please click once into the window with the colored squares.")
        let end = Date(timeIntervalSinceNow: 60)
        while !(win.isKeyWindow && NSApp.isActive) && Date() < end { wait(0.05) }
        note.removeFromSuperview(); wait(0.6)
        if !(win.isKeyWindow && NSApp.isActive) { gaveUp = true; say("The window did not come to the front, going on without it.") }
    }
    func tell() { try? log.joined(separator: "\n").write(to: dir.appendingPathComponent("about.txt"), atomically: true, encoding: .utf8) }
    func put(_ g: Glass) { clear(); let v = NSHostingView(rootView: Pieces(glass: g)); v.frame = over.bounds; over.addSubview(v) }
    func shot(_ i: CGImage, _ name: String, _ t: Double) { front(); if name.hasSuffix("scene") { say("state \(name) key \(win.isKeyWindow) main \(win.isMainWindow) active \(NSApp.isActive)") }; autoreleasepool { show(i); wait(t); keep(take(), name) } }

    // ---- glass
    func clear() { over.subviews.forEach { $0.removeFromSuperview() } }
    func glass(_ s: Shape, _ style: NSGlassEffectView.Style, _ tint: NSColor? = nil) -> NSGlassEffectView {
        let g = NSGlassEffectView(frame: NSRect(x: s.x, y: CGFloat(H) - s.y - s.h, width: s.w, height: s.h))
        g.style = style; g.cornerRadius = s.r; g.tintColor = tint
        let v = NSView(frame: g.bounds); g.contentView = v
        return g
    }
    let periods: [Double] = [5, 7, 10, 16, 32, 64, 256, 1280]
    func waves(_ at: String, _ ps: [Double], mid: Double = 0.5, amp: Double = 0.25) {
        for p in ps { for d in [false, true] { for k in 0..<4 { shot(wave(p, k, down: d, mid: mid, amp: amp), "\(at)/wave-\(d ? "y" : "x")-\(Int(p))-\(k)", k == 0 ? 0.2 : 0.1) } } }
    }
    func flats(_ at: String, _ steps: Int, colors: Bool) {
        for i in 0...steps { let v = 255 * i / steps; shot(flat(v, v, v), "\(at)/flat-\(v)-\(v)-\(v)", 0.6) }
        if colors { for c in [(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0), (0, 255, 255), (255, 0, 255), (160, 96, 96), (96, 160, 96), (96, 96, 160), (30, 107, 248)] { shot(flat(c.0, c.1, c.2), "\(at)/flat-\(c.0)-\(c.1)-\(c.2)", 0.6) } }
    }
    /// Blocks, lines and dots to compare the finished copy with.
    func scene() -> CGImage {
        let s = Int(scale)
        return picture { x, y in
            let (px, py) = (x / s, y / s), c = (px / 40 + 3 * (py / 40)) % 6
            if px % 40 < 1 || py % 40 < 1 { return (20, 20, 24) }
            if (px % 40 - 20) * (px % 40 - 20) + (py % 40 - 20) * (py % 40 - 20) < 49 { return (250, 250, 250) }
            return [(222, 70, 60), (240, 170, 40), (70, 170, 90), (50, 120, 220), (130, 80, 190), (225, 225, 215)][c]
        }
    }

    func applicationDidFinishLaunching(_ n: Notification) {
        if let d = env["METER_OUT"] { dir = URL(fileURLWithPath: d) }
        if !unattended {
            let a = NSAlert(); a.messageText = "Measure the glass?"
            a.informativeText = "A window with moving stripes will be on the screen for about five minutes. Please leave the Mac alone while it runs, plugged in and with the window uncovered.\n\nIt only takes pictures of its own window, and puts them in a folder called Glass Measurements in your home folder. Nothing is sent anywhere."
            a.addButton(withTitle: "Start"); a.addButton(withTitle: "Cancel")
            if a.runModal() != .alertFirstButtonReturn { NSApp.terminate(nil); return }
        }
        let sc = NSScreen.main!; scale = sc.backingScaleFactor
        let f = sc.visibleFrame
        win = Win(contentRect: NSRect(x: (f.midX - CGFloat(W) / 2).rounded(), y: (f.midY - CGFloat(H) / 2).rounded(), width: CGFloat(W), height: CGFloat(H)), styleMask: [.borderless], backing: .buffered, defer: false)
        win.colorSpace = .sRGB; win.isOpaque = true; win.hasShadow = false; win.level = .floating; win.isReleasedWhenClosed = false
        let all = NSView(frame: NSRect(x: 0, y: 0, width: W, height: H)); all.wantsLayer = true
        back = NSView(frame: all.bounds); back.wantsLayer = true; back.layer!.contentsGravity = .resize; back.layer!.magnificationFilter = .nearest
        over = NSView(frame: all.bounds); over.wantsLayer = true
        all.addSubview(back); all.addSubview(over); win.contentView = all
        win.makeKeyAndOrderFront(nil); NSApp.activate(ignoringOtherApps: true)
        perform(#selector(run), with: nil, afterDelay: 0.2)
    }

    @objc func run() {
        let t0 = Date()
        try? FileManager.default.removeItem(at: dir)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let ws = NSWorkspace.shared
        log.append("system \(ProcessInfo.processInfo.operatingSystemVersionString) scale \(scale) screen \(NSScreen.main!.frame) color \(NSScreen.main!.colorSpace?.localizedName ?? "") reduceTransparency \(ws.accessibilityDisplayShouldReduceTransparency) contrast \(ws.accessibilityDisplayShouldIncreaseContrast) reduceMotion \(ws.accessibilityDisplayShouldReduceMotion) gpu \(MTLCreateSystemDefaultDevice()?.name ?? "none")")
        for s in shapes { log.append("shape \(s.x) \(s.y) \(s.w) \(s.h) \(s.r)") }
        show(scene()); front(); NSCursor.hide()
        for (dark, look) in [(false, "light"), (true, "dark")] {
            win.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
            for (g, name) in [(Glass.regular, "regular"), (Glass.clear, "clear")] {
                let at = "ui-\(look)-\(name)"
                put(g); shot(scene(), "\(at)/scene", 1.0)
                waves(at, [10, 16, 32, 64, 128, 256, 1280]); flats(at, 16, colors: true)
                // AppKit's own glass view, to see whether it is the same
                clear(); shapes.forEach { over.addSubview(glass($0, name == "clear" ? .clear : .regular)) }
                shot(scene(), "kit-\(look)-\(name)/scene", 1.0); flats("kit-\(look)-\(name)", 2, colors: false)
            }
            put(.regular.tint(Color(.sRGB, red: 0, green: 0.4, blue: 1))); shot(scene(), "ui-\(look)-tinted/scene", 1.0); flats("ui-\(look)-tinted", 4, colors: true)
        }
        log.append("pictures \(count) seconds \(Int(Date().timeIntervalSince(t0)))")
        try? log.joined(separator: "\n").write(to: dir.appendingPathComponent("about.txt"), atomically: true, encoding: .utf8)
        win.orderOut(nil)
        if !unattended {
            let zip = dir.deletingLastPathComponent().appendingPathComponent("Glass Measurements.zip")
            try? FileManager.default.removeItem(at: zip)
            let p = Process(); p.executableURL = URL(fileURLWithPath: "/usr/bin/ditto"); p.arguments = ["-c", "-k", "--keepParent", dir.path, zip.path]; try? p.run(); p.waitUntilExit()
            NSWorkspace.shared.activateFileViewerSelecting([zip])
            let a = NSAlert(); a.messageText = "Done. Thank you!"; a.informativeText = "Finder shows a file called Glass Measurements.zip. Please send that one."; a.runModal()
        }
        NSApp.terminate(nil)
    }
}
let app = NSApplication.shared
app.setActivationPolicy(.regular)
let m = Meter(); app.delegate = m
app.run()
