// What Swift adds to Core Animation, written for SimpleOS.
import QuartzCore
@available(macOS 12, *) extension CAFrameRateRange { public init(minimum: Float, maximum: Float, preferred: Float? = nil) { self.init(); withUnsafeMutableBytes(of: &self) { $0.storeBytes(of: minimum, as: Float.self); $0.storeBytes(of: maximum, toByteOffset: 4, as: Float.self); $0.storeBytes(of: preferred ?? 0, toByteOffset: 8, as: Float.self) } } }
