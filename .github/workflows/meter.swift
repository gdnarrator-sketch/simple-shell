// Glass Meter: shows Liquid Glass through Apple's public NSGlassEffectView over test patterns and keeps exact pictures of its own window.
// It looks at nothing but its own window.
import AppKit
import ScreenCaptureKit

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

final class Meter: NSObject, NSApplicationDelegate {
    var win: Win!, back: NSView!, over: NSView!
    var scale: CGFloat = 2
    var dir = URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Glass Measurements")
    var log: [String] = []
    var count = 0
    var useSC = false
    let srgb = CGColorSpace(name: CGColorSpace.sRGB)!

    func wait(_ t: Double) { RunLoop.main.run(until: Date(timeIntervalSinceNow: t)) }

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
    func shot(_ i: CGImage, _ name: String, _ t: Double) { autoreleasepool { show(i); wait(t); keep(take(), name) } }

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
        DispatchQueue.main.async { self.run() }
    }

    func run() {
        let t0 = Date()
        try? FileManager.default.removeItem(at: dir)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let ws = NSWorkspace.shared
        log.append("system \(ProcessInfo.processInfo.operatingSystemVersionString) scale \(scale) screen \(NSScreen.main!.frame) color \(NSScreen.main!.colorSpace?.localizedName ?? "") reduceTransparency \(ws.accessibilityDisplayShouldReduceTransparency) contrast \(ws.accessibilityDisplayShouldIncreaseContrast) reduceMotion \(ws.accessibilityDisplayShouldReduceMotion) gpu \(MTLCreateSystemDefaultDevice()?.name ?? "none")")
        for s in shapes { log.append("shape \(s.x) \(s.y) \(s.w) \(s.h) \(s.r)") }
        // which way of taking a picture sees the glass?
        shapes.forEach { over.addSubview(glass($0, .regular)) }
        show(scene()); wait(1.0)
        let a = takeOld(), b = unattended || a == nil ? takeSC() : nil
        keep(a, "probe/old"); keep(b, "probe/sc")
        if a == nil { useSC = true }
        log.append("old \(a.map { "\($0.width)x\($0.height) \($0.bitsPerComponent) \(String(describing: $0.colorSpace?.name))" } ?? "none") sc \(b.map { "\($0.width)x\($0.height) \(String(describing: $0.colorSpace?.name))" } ?? "none") key \(win.isKeyWindow) active \(NSApp.isActive)")
        clear(); wait(0.3); keep(take(), "probe/without")

        for (dark, look) in [(false, "light"), (true, "dark")] {
            win.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
            for (style, name) in [(NSGlassEffectView.Style.regular, "regular"), (.clear, "clear")] {
                clear(); shapes.forEach { over.addSubview(glass($0, style)) }
                let at = "\(look)-\(name)"
                shot(scene(), "\(at)/scene", 0.8)
                waves(at, periods); flats(at, 16, colors: true)
                // the same on darker and brighter ground
                waves(at + "-low", [16, 64, 256, 1280], mid: 0.2, amp: 0.15); waves(at + "-high", [16, 64, 256, 1280], mid: 0.8, amp: 0.15)
            }
            // with a color
            clear(); shapes.forEach { over.addSubview(glass($0, .regular, NSColor(srgbRed: 0, green: 0.4, blue: 1, alpha: 1))) }
            shot(scene(), "\(look)-tinted/scene", 0.8); flats("\(look)-tinted", 4, colors: true)
            // pairs that melt together
            for (style, name) in [(NSGlassEffectView.Style.regular, "regular")] {
                for (part, gaps) in [[0, 4, 8, 12, 16, 20], [24, 28, 32, 36, 40, 48], [-40, -20, -10, 2, 6, 10]].enumerated() {
                    clear()
                    for (i, g) in gaps.enumerated() {
                        let c = NSGlassEffectContainerView(frame: NSRect(x: 20 + (i % 3) * 365, y: i < 3 ? 320 : 20, width: 340, height: 280)); c.spacing = 40
                        let v = NSView(frame: c.bounds)
                        for (w, h, y) in [(120.0, 120.0, 150.0), (120, 44, 40)] {
                            for side in [0.0, 1.0] {
                                let q = NSGlassEffectView(frame: NSRect(x: 170 + (side == 0 ? -w - Double(g) / 2 : Double(g) / 2), y: y, width: w, height: h)); q.style = style; q.cornerRadius = h / 2
                                q.contentView = NSView(frame: q.bounds); v.addSubview(q)
                            }
                        }
                        c.contentView = v; over.addSubview(c)
                    }
                    log.append("melt \(part) \(gaps)")
                    let at = "\(look)-melt-\(part)"
                    shot(scene(), "\(at)/scene", 0.8); waves(at, [32, 256, 1280]); flats(at, 2, colors: false)
                }
            }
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
