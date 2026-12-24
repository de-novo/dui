// Numbers read from a picture where AppKit answers none. Every such number is marked
// `measured` in the output.
import AppKit

/// One pixel as sRGB bytes.
func pixel(_ rep: NSBitmapImageRep, _ x: Int, _ y: Int) -> [Int] {
  var bytes = [Int](repeating: 0, count: 4)
  rep.getPixel(&bytes, atX: x, y: y)
  return bytes
}

/// An AppKit picture as the shared code reads it.
struct Bitmap: Raster {
  let rep: NSBitmapImageRep
  let scale: CGFloat
  var width: Int { rep.pixelsWide }
  var height: Int { rep.pixelsHigh }
  func pixel(_ x: Int, _ y: Int) -> [Int] {
    var bytes = [Int](repeating: 0, count: 4)
    rep.getPixel(&bytes, atX: x, y: y)
    return bytes
  }
}

func hex(_ bytes: [Int]) -> String {
  let text = bytes.prefix(bytes[3] == 255 ? 3 : 4).map { String(format: "%02x", $0) }.joined()
  return "#" + text
}

/// The smallest box around every pixel that differs from the background, in points from
/// the control frame's top left.
func inkBox(_ rep: NSBitmapImageRep, scale: CGFloat) -> Facts? {
  let background = pixel(rep, 0, 0)
  var (left, top, right, bottom) = (Int.max, Int.max, -1, -1)
  for y in 0..<rep.pixelsHigh {
    for x in 0..<rep.pixelsWide where differs(pixel(rep, x, y), background) {
      (left, top) = (min(left, x), min(top, y))
      (right, bottom) = (max(right, x), max(bottom, y))
    }
  }
  guard right >= 0 else { return nil }
  let point = { (value: Int) in number(CGFloat(value) / scale - margin) }
  return ["x": point(left), "y": point(top), "width": number(CGFloat(right - left + 1) / scale),
          "height": number(CGFloat(bottom - top + 1) / scale)]
}

func differs(_ a: [Int], _ b: [Int]) -> Bool { zip(a, b).contains { abs($0 - $1) > 2 } }

/// The color at a point of the control, in points from the frame's top left.
func color(_ rep: NSBitmapImageRep, scale: CGFloat, at point: (CGFloat, CGFloat)) -> String {
  hex(pixel(rep, Int(((point.0 + margin) * scale).rounded(.down)),
            Int(((point.1 + margin) * scale).rounded(.down))))
}

/// The radius of the top-left corner of a flat shape: the area the corner leaves out of
/// its square is r²(1 − π/4). Coverage comes from the channel that differs most between the
/// fill and the background.
func corner(
  _ rep: NSBitmapImageRep, scale: CGFloat, fill point: (CGFloat, CGFloat), column: CGFloat
) -> Double? {
  let background = pixel(rep, 0, 0)
  let device = { (value: CGFloat) in Int(((value + margin) * scale).rounded(.down)) }
  let (fx, fy, cx) = (device(point.0), device(point.1), device(column))
  let fill = pixel(rep, fx, fy)
  let differences = (0..<3).map { abs(fill[$0] - background[$0]) }
  guard let channel = (0..<3).max(by: { differences[$0] < differences[$1] }),
    differences[channel] > 6
  else { return nil }
  let coverage = { (x: Int, y: Int) -> Double in
    let value = Double(pixel(rep, x, y)[channel] - background[channel])
    return min(1, max(0, value / Double(fill[channel] - background[channel])))
  }
  guard let left = (0...fx).first(where: { coverage($0, fy) > 0.5 }),
    let top = (0...fy).first(where: { coverage(cx, $0) > 0.5 })
  else { return nil }
  let side = min(fx - left, fy - top)
  var missing = 0.0
  for y in top..<(top + side) {
    for x in left..<(left + side) { missing += 1 - coverage(x, y) }
  }
  return number(CGFloat((missing / (1 - Double.pi / 4)).squareRoot()) / scale)
}

/// How far the color at a point reaches left, right, up and down, in points. An edge pixel
/// counts by its coverage: how far its color lies from the color beyond it toward the
/// inside color.
func extent(_ rep: NSBitmapImageRep, scale: CGFloat, at point: (CGFloat, CGFloat)) -> Facts {
  let device = { (value: CGFloat) in Int(((value + margin) * scale).rounded(.down)) }
  let (x, y) = (device(point.0), device(point.1))
  let inside = pixel(rep, x, y)
  let same = { (x: Int, y: Int) in !zip(pixel(rep, x, y), inside).contains { abs($0 - $1) > 3 } }
  let inBounds = { (x: Int, y: Int) in x >= 0 && y >= 0 && x < rep.pixelsWide && y < rep.pixelsHigh }
  /// The run's length from the start along a step, plus the coverage of the edge pixel.
  func reach(_ dx: Int, _ dy: Int) -> Double {
    var (cx, cy, length) = (x, y, 0)
    while inBounds(cx + dx, cy + dy) && same(cx + dx, cy + dy) { (cx, cy, length) = (cx + dx, cy + dy, length + 1) }
    let (ex, ey) = (cx + dx, cy + dy)
    guard inBounds(ex, ey), inBounds(ex + dx, ey + dy) else { return Double(length) }
    let (edge, beyond) = (pixel(rep, ex, ey), pixel(rep, ex + dx, ey + dy))
    let channel = (0..<3).max { abs(inside[$0] - beyond[$0]) < abs(inside[$1] - beyond[$1]) }!
    let span = Double(inside[channel] - beyond[channel])
    guard abs(span) > 8 else { return Double(length) }
    return Double(length) + min(1, max(0, Double(edge[channel] - beyond[channel]) / span))
  }
  let (left, right, up, down) = (reach(-1, 0), reach(1, 0), reach(0, -1), reach(0, 1))
  let points = { (value: Double) in number(CGFloat(value) / scale) }
  let place = { (value: Double) in number(CGFloat(value) / scale - margin) }
  return ["x": place(Double(x) - left), "y": place(Double(y) - up),
          "width": points(left + right + 1), "height": points(up + down + 1), "color": hex(inside)]
}

/// Along a row, the first point at or after `x` whose color is within a small tolerance of
/// the color at `at`.
func edgeStart(
  _ rep: NSBitmapImageRep, scale: CGFloat, y: CGFloat, x: CGFloat, at: (CGFloat, CGFloat)
) -> Double? {
  let device = { (value: CGFloat) in Int(((value + margin) * scale).rounded(.down)) }
  let target = pixel(rep, device(at.0), device(at.1))
  let row = device(y)
  guard let found = (device(x)..<rep.pixelsWide).first(where: { column in
    !zip(pixel(rep, column, row), target).contains { abs($0 - $1) > 6 }
  }) else { return nil }
  return number(CGFloat(found) / scale - margin)
}

func measure(_ probes: [String: Probe], in rep: NSBitmapImageRep, scale: CGFloat) -> Facts {
  var facts: Facts = [:]
  for (name, probe) in probes {
    switch probe {
    case .color(let x, let y): facts[name] = color(rep, scale: scale, at: (x, y))
    case .extent(let x, let y): facts[name] = extent(rep, scale: scale, at: (x, y))
    case .edgeStart(let y, let x, let at):
      facts[name] = edgeStart(rep, scale: scale, y: y, x: x, at: at)
    case .corner(let fill, let column):
      facts[name] = corner(rep, scale: scale, fill: fill, column: column)
    case .mark(let rect, let background):
      facts[name] = mark(Bitmap(rep: rep, scale: scale), in: rect, on: background ?? (rect.minX, rect.minY))
    case .fineMark(let rect):
      facts[name] = mark(Bitmap(rep: rep, scale: scale), in: rect, on: (rect.minX, rect.minY), fine: true)
    case .fill(let rect, let background):
      facts[name] = mark(Bitmap(rep: rep, scale: scale), in: rect, on: background, filled: true)
    case .markOnFill(let rect):
      facts[name] = mark(Bitmap(rep: rep, scale: scale), in: rect, on: (rect.minX, rect.minY), onFill: true)
    case .ink(let rect):
      let area = rect.offsetBy(dx: margin, dy: margin).applying(CGAffineTransform(scaleX: scale, y: scale)).integral
      let rows = (Int(area.minY)..<Int(area.maxY)).flatMap { y in (Int(area.minX)..<Int(area.maxX)).map { pixel(rep, $0, y) } }
      facts[name] = rows.first.flatMap { furthestColor(rows, from: $0) }
    case .edge(let side, let line):
      facts[name] = edge(Bitmap(rep: rep, scale: scale), from: side, along: line)
    case .runs(let x, let top, let bottom):
      facts[name] = runs(Bitmap(rep: rep, scale: scale), x: x, from: top, to: bottom)
    case .segments(let y): facts[name] = segments(Bitmap(rep: rep, scale: scale), y: y)
    case .text(let rect, let text): facts[name] = textInk(Bitmap(rep: rep, scale: scale), in: rect, text: text)
    case .ticks(let top, let bottom):
      facts[name] = ticks(Bitmap(rep: rep, scale: scale), under: top, to: bottom)
    }
  }
  return facts
}

/// Where each color probe reads, so that another picture can be read at the same place.
func points(_ probes: [String: Probe]) -> Facts {
  var facts: Facts = [:]
  for (name, probe) in probes {
    if case .color(let x, let y) = probe { facts[name] = ["x": number(x), "y": number(y)] }
  }
  return facts
}
