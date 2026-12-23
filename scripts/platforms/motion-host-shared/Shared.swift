// What the recorders of both motion hosts use: facts, time and pictures. Each host has its own
// `Stage.swift` with the window that nobody sees.
import QuartzCore

typealias Facts = [String: Any]

/// Lets the application run: animations go on and layouts happen.
func wait(_ seconds: Double) {
  RunLoop.main.run(until: Date(timeIntervalSinceNow: seconds))
}

func rounded(_ value: Double, _ places: Double = 1e4) -> Double {
  (value * places).rounded() / places
}

func point(_ value: Any?) -> CGPoint? {
  (value as? [String: Double]).map { CGPoint(x: $0["x"] ?? $0["dx"] ?? 0, y: $0["y"] ?? $0["dy"] ?? 0) }
}

struct HostError: Error, CustomStringConvertible {
  let description: String
  init(_ description: String) { self.description = description }
}

/// The pixels of a picture in sRGB, from its upper left corner, each premultiplied.
struct Picture {
  let width: Int
  let height: Int
  private let bytes: [UInt8]

  init(width: Int, height: Int, bytes: [UInt8]) {
    (self.width, self.height, self.bytes) = (width, height, bytes)
  }

  init(_ image: CGImage) {
    (width, height) = (image.width, image.height)
    var bytes = [UInt8](repeating: 0, count: width * height * 4)
    let context = CGContext(
      data: &bytes, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
      space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
    self.bytes = bytes
  }

  /// Red, green, blue or the opacity of a pixel.
  func value(_ x: Int, _ y: Int, _ channel: Int) -> Int { Int(bytes[(y * width + x) * 4 + channel]) }
  func red(_ x: Int, _ y: Int) -> Int { value(x, y, 0) }
  func alpha(_ x: Int, _ y: Int) -> Int { value(x, y, 3) }
}
