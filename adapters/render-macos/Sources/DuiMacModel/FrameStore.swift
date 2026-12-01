import Foundation

public struct DuiMacFrameBox: Codable, Equatable {
    public let id: String
    public let x: Double
    public let y: Double
    public let width: Double
    public let height: Double

    public init(id: String, x: Double, y: Double, width: Double, height: Double) {
        self.id = id
        self.x = x
        self.y = y
        self.width = width
        self.height = height
    }
}

/// Opt-in frame collector used only by renderer-consistency evidence. Native renderers
/// leave it nil on the default path.
public final class DuiMacFrameStore: @unchecked Sendable {
    private let lock = NSLock()
    private var frames: [String: CGRect] = [:]

    public init() {}

    public func update(_ frames: [String: CGRect]) {
        lock.lock()
        self.frames.merge(frames) { _, new in new }
        lock.unlock()
    }

    public func snapshot() -> [DuiMacFrameBox] {
        lock.lock()
        let copy = frames
        lock.unlock()
        return copy.keys.sorted().map { id in
            let frame = copy[id] ?? .zero
            return DuiMacFrameBox(id: id, x: frame.minX, y: frame.minY, width: frame.width, height: frame.height)
        }
    }
}
