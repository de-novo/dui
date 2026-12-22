// A mark that AppKit draws from a symbol, such as a check or a chevron, read from the
// picture so that a table can draw the same shape from plain geometry. The symbol itself is
// never stored.
import AppKit

/// Inside `rect` (points from the control frame's top left): the color that differs most
/// from the color at `point` is the ink. Each pixel covers the ink by how far its color
/// lies towards the ink. The result gives the box of the pixels at least half covered, the
/// covered area, and where the outermost rows and columns are covered most: the vertices a
/// stroked shape reaches. When `filled`, the ink is instead the most frequent color that is
/// not the background, and it may lie closer to the background, as a light bezel on a white
/// field does. When `onFill`, the background is the rect's most frequent color instead of
/// the one at `point`.
func mark(
  _ rep: NSBitmapImageRep, scale: CGFloat, in rect: NSRect, on point: (CGFloat, CGFloat),
  filled: Bool = false, onFill: Bool = false
) -> Facts? {
  let device = { (value: CGFloat) in Int(((value + margin) * scale).rounded(.down)) }
  let (x0, y0) = (device(rect.minX), device(rect.minY))
  let (x1, y1) = (min(device(rect.maxX), rep.pixelsWide), min(device(rect.maxY), rep.pixelsHigh))
  guard x0 < x1, y0 < y1 else { return nil }
  var background = pixel(rep, device(point.0), device(point.1))
  if onFill, let common = mostFrequent(rep, x0..<x1, y0..<y1, apartFrom: nil) {
    background = common
  }
  var ink = background
  for y in y0..<y1 {
    for x in x0..<x1 {
      let here = pixel(rep, x, y)
      let spread = { (color: [Int]) in (0..<3).map { abs(color[$0] - background[$0]) }.max()! }
      if spread(here) > spread(ink) { ink = here }
    }
  }
  if filled, let common = mostFrequent(rep, x0..<x1, y0..<y1, apartFrom: background) {
    ink = common
  }
  let differences = (0..<3).map { abs(ink[$0] - background[$0]) }
  guard let channel = (0..<3).max(by: { differences[$0] < differences[$1] }),
    differences[channel] > (filled ? 6 : 24)
  else { return nil }
  let coverage = { (x: Int, y: Int) -> Double in
    let value = Double(pixel(rep, x, y)[channel] - background[channel])
    return min(1, max(0, value / Double(ink[channel] - background[channel])))
  }
  var (left, top, right, bottom, area) = (Int.max, Int.max, -1, -1, 0.0)
  for y in y0..<y1 {
    for x in x0..<x1 {
      let covered = coverage(x, y)
      area += covered
      if covered >= 0.5 {
        (left, top, right, bottom) = (min(left, x), min(top, y), max(right, x), max(bottom, y))
      }
    }
  }
  guard right >= 0 else { return nil }
  /// The coverage-weighted middle of one row or column of the box.
  func middle(along line: [(Int, Double)]) -> Double {
    let total = line.reduce(0) { $0 + $1.1 }
    return line.reduce(0) { $0 + Double($1.0) * $1.1 } / max(total, 1e-9)
  }
  let row = { (y: Int) in middle(along: (left...right).map { ($0, coverage($0, y)) }) + 0.5 }
  let column = { (x: Int) in middle(along: (top...bottom).map { ($0, coverage(x, $0)) }) + 0.5 }
  let point = { (value: Double) in number(CGFloat(value) / scale - margin) }
  let length = { (value: Int) in number(CGFloat(value) / scale) }
  return [
    "x": point(Double(left)), "y": point(Double(top)),
    "width": length(right - left + 1), "height": length(bottom - top + 1),
    "area": number(CGFloat(area) / (scale * scale)), "color": hex(ink),
    "topX": point(row(top)), "bottomX": point(row(bottom)),
    "leftY": point(column(left)), "rightY": point(column(right)),
  ]
}

/// The color that most pixels of the area have, of those more than 3 from `background` when
/// one is given.
func mostFrequent(
  _ rep: NSBitmapImageRep, _ xs: Range<Int>, _ ys: Range<Int>, apartFrom background: [Int]?
) -> [Int]? {
  var counts: [[Int]: Int] = [:]
  for y in ys {
    for x in xs {
      let here = pixel(rep, x, y)
      if let background, !(0..<3).contains(where: { abs(here[$0] - background[$0]) > 3 }) {
        continue
      }
      counts[here, default: 0] += 1
    }
  }
  // Ties go to the color that sorts first, so the answer does not depend on hash order.
  return counts.max { a, b in
    a.value != b.value ? a.value < b.value : b.key.lexicographicallyPrecedes(a.key)
  }?.key
}
