// Numbers read from a picture where AppKit answers none. Every such number is marked
// `measured` in the output.
import AppKit

/// One pixel as sRGB bytes.
func pixel(_ rep: NSBitmapImageRep, _ x: Int, _ y: Int) -> [Int] {
  var bytes = [Int](repeating: 0, count: 4)
  rep.getPixel(&bytes, atX: x, y: y)
  return bytes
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
    differences[channel] > 12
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

/// How far the color at a point reaches left, right, up and down, in points.
func extent(_ rep: NSBitmapImageRep, scale: CGFloat, at point: (CGFloat, CGFloat)) -> Facts {
  let device = { (value: CGFloat) in Int(((value + margin) * scale).rounded(.down)) }
  let (x, y) = (device(point.0), device(point.1))
  let color = pixel(rep, x, y)
  let same = { (x: Int, y: Int) in !zip(pixel(rep, x, y), color).contains { abs($0 - $1) > 8 } }
  var (left, right, top, bottom) = (x, x, y, y)
  while left > 0 && same(left - 1, y) { left -= 1 }
  while right < rep.pixelsWide - 1 && same(right + 1, y) { right += 1 }
  while top > 0 && same(x, top - 1) { top -= 1 }
  while bottom < rep.pixelsHigh - 1 && same(x, bottom + 1) { bottom += 1 }
  let point = { (value: Int) in number(CGFloat(value) / scale - margin) }
  return ["x": point(left), "y": point(top), "width": number(CGFloat(right - left + 1) / scale),
          "height": number(CGFloat(bottom - top + 1) / scale), "color": hex(color)]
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
    }
  }
  return facts
}
