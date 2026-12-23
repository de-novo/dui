// Numbers read from a picture where UIKit and SwiftUI answer none.
import UIKit

typealias Facts = [String: Any]

func number(_ value: CGFloat) -> Double { (Double(value) * 10_000).rounded() / 10_000 }

/// The pixels of a picture as sRGB bytes, and where its points are.
struct Pixels: Raster {
  let width: Int
  let height: Int
  let scale: CGFloat
  private let bytes: [UInt8]

  init(_ image: UIImage) {
    let cg = image.cgImage!
    (width, height, scale) = (cg.width, cg.height, image.scale)
    var data = [UInt8](repeating: 0, count: width * height * 4)
    let context = CGContext(
      data: &data, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
      space: CGColorSpace(name: CGColorSpace.sRGB)!,
      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.draw(cg, in: CGRect(x: 0, y: 0, width: width, height: height))
    bytes = data
  }

  func at(_ x: Int, _ y: Int) -> [Int] {
    let start = (y * width + x) * 4
    return bytes[start..<start + 4].map(Int.init)
  }

  func pixel(_ x: Int, _ y: Int) -> [Int] { at(x, y) }

  /// The device pixel of a point of the view, measured from the view's top left.
  func device(_ value: CGFloat) -> Int { Int(((value + margin) * scale).rounded(.down)) }
  func point(_ value: Int) -> Double { number(CGFloat(value) / scale - margin) }
  var background: [Int] { at(0, 0) }

  /// The first and last columns of a row that differ from the background, if any do. It reads
  /// the bytes themselves: this runs over every pixel of every picture.
  func inked(row y: Int) -> (Int, Int)? {
    let start = y * width * 4
    let isInk = { (x: Int) in
      (0..<4).contains { abs(Int(bytes[start + x * 4 + $0]) - Int(bytes[$0])) > 2 }
    }
    guard let first = (0..<width).first(where: isInk),
      let last = (0..<width).last(where: isInk)
    else { return nil }
    return (first, last)
  }
}

func differs(_ a: [Int], _ b: [Int], by tolerance: Int = 2) -> Bool {
  zip(a, b).contains { abs($0 - $1) > tolerance }
}

func hex(_ bytes: [Int]) -> String {
  "#" + bytes.prefix(bytes[3] == 255 ? 3 : 4).map { String(format: "%02x", $0) }.joined()
}

/// The box around every pixel that differs from the background, in points.
func inkBox(_ pixels: Pixels) -> Facts? {
  var (left, top, right, bottom) = (Int.max, Int.max, -1, -1)
  for y in 0..<pixels.height {
    guard let (first, last) = pixels.inked(row: y) else { continue }
    (left, top, right, bottom) = (min(left, first), min(top, y), max(right, last), y)
  }
  guard right >= 0 else { return nil }
  return ["x": pixels.point(left), "y": pixels.point(top),
          "width": number(CGFloat(right - left + 1) / pixels.scale),
          "height": number(CGFloat(bottom - top + 1) / pixels.scale)]
}

/// Along a row, the runs of pixels that differ from the background, in points.
func segments(_ pixels: Pixels, y: CGFloat) -> [[Double]] {
  let row = pixels.device(y)
  var runs: [[Double]] = []
  var start: Int?
  for x in 0...pixels.width {
    let ink = x < pixels.width && differs(pixels.at(x, row), pixels.background, by: 24)
    if ink, start == nil { start = x }
    if !ink, let first = start {
      runs.append([pixels.point(first), number(CGFloat(x - first) / pixels.scale)])
      start = nil
    }
  }
  return runs
}

/// How far the color at a point reaches in each direction.
func extent(_ pixels: Pixels, at point: CGPoint, by tolerance: Int = 8) -> Facts {
  let (x, y) = (pixels.device(point.x), pixels.device(point.y))
  let color = pixels.at(x, y)
  let same = { (x: Int, y: Int) in !differs(pixels.at(x, y), color, by: tolerance) }
  var (left, right, top, bottom) = (x, x, y, y)
  while left > 0 && same(left - 1, y) { left -= 1 }
  while right < pixels.width - 1 && same(right + 1, y) { right += 1 }
  while top > 0 && same(x, top - 1) { top -= 1 }
  while bottom < pixels.height - 1 && same(x, bottom + 1) { bottom += 1 }
  return ["x": pixels.point(left), "y": pixels.point(top),
          "width": number(CGFloat(right - left + 1) / pixels.scale),
          "height": number(CGFloat(bottom - top + 1) / pixels.scale), "color": hex(color),
          "at": ["x": number(point.x), "y": number(point.y)]]
}

/// What to read from a picture, in points from the view's top left.
enum Probe {
  case color(CGPoint)
  case extent(CGPoint)
  /// The same for a color that differs from the ones around it by only a few steps.
  case faint(CGPoint)
  /// The ink runs along the row at this height.
  case segments(CGFloat)
  /// A mark drawn in one ink inside a rect, on the color at a point.
  case mark(CGRect, background: CGPoint)
  /// The same for ink that differs from the color by only a few steps.
  case faintMark(CGRect, background: CGPoint)
  /// A filled shape inside a rect on the color at a point: its box, covered area and fill.
  case fill(CGRect, background: CGPoint)
  /// A mark on a filled shape inside a rect, on the rect's most frequent color. `least` is how far
  /// its ink must differ from that, where the usual limit would pass over it.
  case markOnFill(CGRect, least: Int? = nil)
  /// The system font weight of a text of this size drawn inside a rect.
  case weight(CGRect, text: String, size: CGFloat)
  /// A text inside a rect that no label answers for: its ink, size, weight and color.
  case text(CGRect, String)
}

func measure(_ probes: [String: Probe], in pixels: Pixels) -> Facts {
  var facts: Facts = [:]
  for (name, probe) in probes {
    switch probe {
    case .color(let point):
      facts[name] = hex(pixels.at(pixels.device(point.x), pixels.device(point.y)))
    case .extent(let point): facts[name] = extent(pixels, at: point)
    case .faint(let point): facts[name] = extent(pixels, at: point, by: 2)
    case .segments(let y): facts[name] = segments(pixels, y: y)
    case .mark(let rect, let background):
      facts[name] = mark(pixels, in: rect, on: (background.x, background.y))
    case .faintMark(let rect, let background):
      facts[name] = mark(pixels, in: rect, on: (background.x, background.y), least: 6)
    case .fill(let rect, let background):
      facts[name] = mark(pixels, in: rect, on: (background.x, background.y), filled: true)
    case .markOnFill(let rect, let least):
      facts[name] = mark(pixels, in: rect, on: (rect.minX, rect.minY), onFill: true, least: least)
    case .weight(let rect, let text, let size):
      facts[name] = textWeight(pixels, in: rect, text: text, size: size)
    case .text(let rect, let text): facts[name] = textInk(pixels, in: rect, text: text)
    }
  }
  return facts
}
