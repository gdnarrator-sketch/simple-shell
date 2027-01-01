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

/// Shapes that are not boxes.
struct Star: SwiftUI.Shape { var points = 5; var inner = 0.5
    func path(in r: CGRect) -> Path { var p = Path(); let n = points * 2
        for i in 0..<n { let a = Double(i) * .pi / Double(points) - .pi / 2; let q = i % 2 == 0 ? 1.0 : inner
            let t = CGPoint(x: r.midX + r.width / 2 * q * cos(a), y: r.midY + r.height / 2 * q * sin(a)); if i == 0 { p.move(to: t) } else { p.addLine(to: t) } }
        p.closeSubpath(); return p } }
struct Tri: SwiftUI.Shape { func path(in r: CGRect) -> Path { var p = Path(); p.move(to: CGPoint(x: r.midX, y: r.minY)); p.addLine(to: CGPoint(x: r.maxX, y: r.maxY)); p.addLine(to: CGPoint(x: r.minX, y: r.maxY)); p.closeSubpath(); return p } }
struct Heart: SwiftUI.Shape { func path(in r: CGRect) -> Path { var p = Path(); let w = r.width, h = r.height, x = r.minX, y = r.minY
    p.move(to: CGPoint(x: x + w / 2, y: y + h)); p.addCurve(to: CGPoint(x: x, y: y + h * 0.3), control1: CGPoint(x: x + w * 0.3, y: y + h * 0.8), control2: CGPoint(x: x, y: y + h * 0.6))
    p.addCurve(to: CGPoint(x: x + w / 2, y: y + h * 0.2), control1: CGPoint(x: x, y: y - h * 0.05), control2: CGPoint(x: x + w * 0.42, y: y - h * 0.05))
    p.addCurve(to: CGPoint(x: x + w, y: y + h * 0.3), control1: CGPoint(x: x + w * 0.58, y: y - h * 0.05), control2: CGPoint(x: x + w, y: y - h * 0.05))
    p.addCurve(to: CGPoint(x: x + w / 2, y: y + h), control1: CGPoint(x: x + w, y: y + h * 0.6), control2: CGPoint(x: x + w * 0.7, y: y + h * 0.8)); p.closeSubpath(); return p } }
struct Ell: SwiftUI.Shape { func path(in r: CGRect) -> Path { var p = Path(); p.move(to: r.origin); p.addLine(to: CGPoint(x: r.midX, y: r.minY)); p.addLine(to: CGPoint(x: r.midX, y: r.midY)); p.addLine(to: CGPoint(x: r.maxX, y: r.midY)); p.addLine(to: CGPoint(x: r.maxX, y: r.maxY)); p.addLine(to: CGPoint(x: r.minX, y: r.maxY)); p.closeSubpath(); return p } }
struct Ring: SwiftUI.Shape { var t: CGFloat; func path(in r: CGRect) -> Path { Path(ellipseIn: r.insetBy(dx: t / 2, dy: t / 2)).strokedPath(StrokeStyle(lineWidth: t)) } }
struct One { let kind: String, x: CGFloat, y: CGFloat, w: CGFloat, h: CGFloat, r: CGFloat }
func row(_ kind: String, _ y: CGFloat, _ x0: CGFloat, _ gap: CGFloat, _ l: [(CGFloat, CGFloat, CGFloat)]) -> [One] { var x = x0; return l.map { q in let o = One(kind: kind, x: x, y: y, w: q.0, h: q.1, r: q.2); x += q.0 + gap; return o } }
let sets: [[One]] = [
    // 0: the twelve measured before
    shapes.map { One(kind: $0.r * 2 >= min($0.w, $0.h) ? "cap" : "box", x: $0.x, y: $0.y, w: $0.w, h: $0.h, r: $0.r) },
    // 1: every height from tiny to large
    row("cap", 20, 20, 24, [(12, 12, 6), (16, 16, 8), (20, 20, 10), (28, 28, 14), (32, 32, 16), (36, 36, 18), (40, 40, 20), (48, 48, 24), (52, 52, 26), (56, 56, 28), (60, 60, 30), (72, 72, 36), (88, 88, 44), (96, 96, 48)]) +
    row("cap", 140, 20, 24, [(60, 16, 8), (90, 20, 10), (90, 28, 14), (120, 32, 16), (120, 36, 18), (160, 52, 26), (200, 56, 28)]) +
    row("box", 220, 20, 24, [(110, 110, 24), (120, 120, 10), (120, 120, 40), (150, 150, 50), (180, 180, 20), (200, 200, 60)]) + row("box", 440, 20, 24, [(500, 160, 40), (300, 160, 60), (200, 100, 8)]),
    // 2: odd shapes
    [One(kind: "circle", x: 20, y: 20, w: 200, h: 200, r: 0), One(kind: "oval", x: 250, y: 20, w: 260, h: 120, r: 0), One(kind: "oval", x: 540, y: 20, w: 90, h: 200, r: 0), One(kind: "star", x: 660, y: 20, w: 200, h: 200, r: 0), One(kind: "heart", x: 890, y: 20, w: 200, h: 200, r: 0),
     One(kind: "tri", x: 20, y: 250, w: 220, h: 180, r: 0), One(kind: "ring", x: 270, y: 250, w: 200, h: 200, r: 40), One(kind: "ell", x: 500, y: 250, w: 200, h: 180, r: 0), One(kind: "uneven", x: 730, y: 250, w: 360, h: 120, r: 50), One(kind: "box", x: 730, y: 400, w: 360, h: 200, r: 90),
     One(kind: "star", x: 20, y: 470, w: 130, h: 130, r: 0), One(kind: "oval", x: 180, y: 480, w: 300, h: 50, r: 0), One(kind: "circular", x: 510, y: 460, w: 190, h: 140, r: 40)],
    // 3: big things like windows, docks, sidebars
    [One(kind: "box", x: 20, y: 20, w: 620, h: 420, r: 26), One(kind: "box", x: 670, y: 20, w: 220, h: 560, r: 18), One(kind: "box", x: 20, y: 480, w: 620, h: 76, r: 30), One(kind: "cap", x: 920, y: 20, w: 180, h: 560, r: 90)],
]
struct Pieces: View {
    let glass: Glass
    var set = 0
    @ViewBuilder func one(_ o: One) -> some View {
        let v = Color.clear.frame(width: o.w, height: o.h)
        switch o.kind {
        case "cap": v.glassEffect(glass, in: .capsule)
        case "circle": v.glassEffect(glass, in: .circle)
        case "oval": v.glassEffect(glass, in: .ellipse)
        case "star": v.glassEffect(glass, in: Star())
        case "heart": v.glassEffect(glass, in: Heart())
        case "tri": v.glassEffect(glass, in: Tri())
        case "ell": v.glassEffect(glass, in: Ell())
        case "ring": v.glassEffect(glass, in: Ring(t: o.r))
        case "uneven": v.glassEffect(glass, in: UnevenRoundedRectangle(topLeadingRadius: 50, bottomLeadingRadius: 8, bottomTrailingRadius: 30, topTrailingRadius: 0))
        case "circular": v.glassEffect(glass, in: RoundedRectangle(cornerRadius: o.r, style: .circular))
        default: v.glassEffect(glass, in: RoundedRectangle(cornerRadius: o.r))
        }
    }
    var body: some View {
        ZStack(alignment: .topLeading) { ForEach(0..<sets[set].count, id: \.self) { i in one(sets[set][i]).offset(x: sets[set][i].x, y: sets[set][i].y) } }
            .frame(width: CGFloat(W), height: CGFloat(H), alignment: .topLeading).ignoresSafeArea()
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
    func put(_ g: Glass, _ set: Int = 0) { clear(); let v = NSHostingView(rootView: Pieces(glass: g, set: set)); v.frame = over.bounds; over.addSubview(v) }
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

    func hash(_ x: Int, _ y: Int, _ k: Int) -> Double { var h = UInt64(bitPattern: Int64(x &* 374761393 &+ y &* 668265263 &+ k &* 982451653)); h = (h ^ (h >> 13)) &* 1274126177; h ^= h >> 16; return Double(h & 0xffff) / 65535 }
    func noise(_ x: Double, _ y: Double, _ k: Int) -> Double {
        let xi = Int(floor(x)), yi = Int(floor(y)); let fx = x - floor(x), fy = y - floor(y); let u = fx * fx * (3 - 2 * fx), v = fy * fy * (3 - 2 * fy)
        let a = hash(xi, yi, k), b = hash(xi + 1, yi, k), c = hash(xi, yi + 1, k), d = hash(xi + 1, yi + 1, k)
        return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
    }
    func cloud(_ x: Double, _ y: Double, _ k: Int) -> Double { var s = 0.0, a = 0.5, f = 1.0; for i in 0..<5 { s += a * noise(x * f, y * f, k + i * 17); a *= 0.5; f *= 2 }; return s }
    func b8(_ v: Double) -> UInt8 { UInt8(max(0, min(255, (v * 255).rounded()))) }
    func rich(_ name: String) -> CGImage {
        let s = Double(scale)
        switch name {
        case "fine": return picture { x, y in let p = Double(x) / s, q = Double(y) / s; return (self.b8(self.hash(Int(p), Int(q), 1)), self.b8(self.hash(Int(p), Int(q), 2)), self.b8(self.hash(Int(p), Int(q), 3))) }
        case "hills": return picture { x, y in let p = Double(x) / s / 90, q = Double(y) / s / 90; let a = self.cloud(p, q, 5), b = self.cloud(p + 9, q, 50), c = self.cloud(p, q + 7, 90); return (self.b8(a * 1.6 - 0.25), self.b8(b * 1.6 - 0.25), self.b8(c * 1.6 - 0.25)) }
        case "dusk": return picture { x, y in let p = Double(x) / s, q = Double(y) / s; let h = 0.55 + 0.25 * self.cloud(p / 160, 3, 7); let t = q / Double(H)
            if t > h { let g = self.cloud(p / 30, q / 12, 11) * 0.35; return (self.b8(0.05 + g * 0.5), self.b8(0.07 + g * 0.7), self.b8(0.12 + g)) }
            let sun = exp(-((p - 760) * (p - 760) + (q - 250) * (q - 250)) / 9000); return (self.b8(0.25 + 0.7 * t + sun), self.b8(0.2 + 0.35 * t + sun * 0.9), self.b8(0.55 - 0.2 * t + sun * 0.6)) }
        case "zone": return picture { x, y in let p = Double(x) / s - 560, q = Double(y) / s - 310; let v = 0.5 + 0.5 * cos((p * p + q * q) / 900); return (self.b8(v), self.b8(v), self.b8(v)) }
        case "halves": return picture { x, y in let v: UInt8 = (Int(Double(x) / s) / 140 + Int(Double(y) / s) / 155) % 2 == 0 ? 255 : 0; return (v, v, v) }
        case "slant": return picture { x, y in let p = (Double(x) + Double(y) * 0.6) / s; let i = Int(p / 14) % 4; return [(255, 90, 60), (255, 255, 255), (20, 30, 60), (40, 190, 170)][i] }
        case "ramp": return picture { x, y in let p = Double(x) / s / Double(W), q = Double(y) / s / Double(H); return (self.b8(p), self.b8(q), self.b8(1 - p)) }
        case "letters", "night":
            let w = Int(CGFloat(W) * scale), h = Int(CGFloat(H) * scale); let c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: srgb, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
            let dark = name == "night"; c.setFillColor(red: dark ? 0.1 : 1, green: dark ? 0.1 : 1, blue: dark ? 0.12 : 1, alpha: 1); c.fill(CGRect(x: 0, y: 0, width: w, height: h)); c.scaleBy(x: scale, y: scale)
            NSGraphicsContext.saveGraphicsState(); NSGraphicsContext.current = NSGraphicsContext(cgContext: c, flipped: false)
            let words = ["glass", "window", "river", "orange", "seven", "letters", "quiet", "mountain", "paper", "light", "yellow", "street", "morning", "blue"]
            for l in 0..<34 { let t = (0..<26).map { words[Int(self.hash($0, l, 3) * 13.9)] }.joined(separator: " "); let big = l % 7 == 0
                (t as NSString).draw(at: NSPoint(x: 8, y: CGFloat(H) - 20 - CGFloat(l) * 18), withAttributes: [.font: big ? NSFont.boldSystemFont(ofSize: 17) : NSFont.systemFont(ofSize: 12), .foregroundColor: dark ? NSColor(white: 0.92, alpha: 1) : NSColor(white: 0.08, alpha: 1)]) }
            NSGraphicsContext.restoreGraphicsState(); return c.makeImage()!
        default: return scene()
        }
    }
    let riches = ["scene", "fine", "hills", "dusk", "zone", "halves", "slant", "ramp", "letters", "night"]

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
        for (i, l) in sets.enumerated() { for o in l { log.append("piece \(i) \(o.kind) \(o.x) \(o.y) \(o.w) \(o.h) \(o.r)") } }
        let pics = riches.map { (riches.firstIndex(of: $0)!, $0, rich($0)) }
        clear(); for (_, n, p) in pics { shot(p, "bare/\(n)", 0.15) }
        var part = 0
        for (dark, look) in [(false, "light"), (true, "dark")] {
            win.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
            for (g, name) in [(Glass.regular, "regular"), (Glass.clear, "clear")] {
                for set in 0..<sets.count {
                    part += 1; say("part \(part) of 26, \(count) pictures so far")
                    let at = "\(look)-\(name)-\(set)"; put(g, set); show(scene()); wait(0.8)
                    for (_, n, p) in pics { shot(p, "\(at)/\(n)", 0.45) }
                    if set > 0 && !(name == "clear" && dark) { waves(at, [10, 16, 32, 64, 128, 256, 1280]) }
                    if set > 0 { flats(at, 8, colors: false) }
                }
            }
            for (t, c) in [("blue", Color(.sRGB, red: 0, green: 0.4, blue: 1)), ("red", Color(.sRGB, red: 1, green: 0.2, blue: 0.15)), ("white", Color.white), ("black", Color.black), ("half", Color(.sRGB, red: 0, green: 0.4, blue: 1).opacity(0.5))] {
                part += 1; say("part \(part) of 26, \(count) pictures so far")
                put(.regular.tint(c)); for n in ["scene", "hills", "halves"] { shot(rich(n), "\(look)-tint-\(t)/\(n)", 0.5) }; flats("\(look)-tint-\(t)", 8, colors: t == "blue")
                put(.clear.tint(c)); for n in ["scene", "hills", "halves"] { shot(rich(n), "\(look)-cleartint-\(t)/\(n)", 0.5) }; flats("\(look)-cleartint-\(t)", 4, colors: false)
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
