import CoreAudioTypes
public struct UnsafeMutableAudioBufferListPointer: MutableCollection, RandomAccessCollection {
    public var unsafeMutablePointer: UnsafeMutablePointer<AudioBufferList>
    public init(_ p: UnsafeMutablePointer<AudioBufferList>) { unsafeMutablePointer = p }
    public init?(_ p: UnsafeMutablePointer<AudioBufferList>?) { guard let p = p else { return nil }; self.init(p) }
    public var count: Int { get { Int(unsafeMutablePointer.pointee.mNumberBuffers) } nonmutating set { unsafeMutablePointer.pointee.mNumberBuffers = UInt32(newValue) } }
    private func at(_ i: Int) -> UnsafeMutablePointer<AudioBuffer> { UnsafeMutableRawPointer(unsafeMutablePointer).advanced(by: MemoryLayout<AudioBufferList>.offset(of: \AudioBufferList.mBuffers)!).assumingMemoryBound(to: AudioBuffer.self) + i }
    public subscript(index: Int) -> AudioBuffer { get { at(index).pointee } nonmutating set { at(index).pointee = newValue } }
    public var startIndex: Int { 0 }
    public var endIndex: Int { count }
}
