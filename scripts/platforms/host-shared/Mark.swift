// A mark that a toolkit draws from a symbol, such as a check or a chevron, read from the
// picture so that a table can draw the same shape from plain geometry. The symbol itself is
// never stored. Shared by the AppKit and UIKit hosts: each gives its picture as a `Raster`,
// and defines `margin`, `number`, `hex` and `Facts`.
import CoreGraphics

/// A picture as sRGBA bytes, `scale` pixels per point, the control frame `margin` points in.
protocol Raster {
  var width: Int { get }
  var height: Int { get }
  var scale: CGFloat { get }
  func pixel(_ x: Int, _ y: Int) -> [Int]
}

/// Inside `rect` (points from the control frame's top left): the color that differs most
/// from the color at `point` is the ink. Each pixel covers the ink by how far its color
/// lies towards the ink. The result gives the box of the pixels at least half covered, the
/// covered area, and where the outermost rows and columns are covered most: the vertices a
/// stroked shape reaches. When `filled`, the ink is instead the most frequent color that is
/// not the background, and it may lie closer to the background, as a light bezel on a white
/// field does. When `onFill`, the background is the rect's most frequent color instead of
/// the one at `point`. `least` replaces how far the ink must differ to count as one. When
/// `fine`, `reach` is the box with its outermost rows and columns counted by their coverage,
/// for a mark of a few pixels.
func mark(
  _ rep: some Raster, in rect: CGRect, on point: (CGFloat, CGFloat),
  filled: Bool = false, onFill: Bool = false, fine: Bool = false, least: Int? = nil
) -> Facts? {
  let scale = rep.scale
  let device = { (value: CGFloat) in Int(((value + margin) * scale).rounded(.down)) }
  let (x0, y0) = (device(rect.minX), device(rect.minY))
  let (x1, y1) = (min(device(rect.maxX), rep.width), min(device(rect.maxY), rep.height))
  guard x0 < x1, y0 < y1 else { return nil }
  var background = rep.pixel(device(point.0), device(point.1))
  if onFill, let common = mostFrequent(rep, x0..<x1, y0..<y1, apartFrom: nil) {
    background = common
  }
  var ink = background
  for y in y0..<y1 {
    for x in x0..<x1 {
      let here = rep.pixel(x, y)
      let spread = { (color: [Int]) in (0..<3).map { abs(color[$0] - background[$0]) }.max()! }
      if spread(here) > spread(ink) { ink = here }
    }
  }
  if filled, let common = mostFrequent(rep, x0..<x1, y0..<y1, apartFrom: background) {
    ink = common
  }
  let differences = (0..<3).map { abs(ink[$0] - background[$0]) }
  guard let channel = (0..<3).max(by: { differences[$0] < differences[$1] }),
    differences[channel] > (least ?? (filled ? 6 : 24))
  else { return nil }
  let coverage = { (x: Int, y: Int) -> Double in
    let value = Double(rep.pixel(x, y)[channel] - background[channel])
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
  var facts: Facts = [
    "x": point(Double(left)), "y": point(Double(top)),
    "width": length(right - left + 1), "height": length(bottom - top + 1),
    "area": number(CGFloat(area) / (scale * scale)), "color": hex(ink),
    "topX": point(row(top)), "bottomX": point(row(bottom)),
    "leftY": point(column(left)), "rightY": point(column(right)),
  ]
  guard fine else { return facts }
  /// How much of the row or column just outside the box, or else of the outermost one in it,
  /// is covered where it is covered most.
  let beyond = { (outside: [Double], inside: [Double]) -> Double in
    let covered = outside.max()!
    return covered > 0.02 ? covered : inside.max()! - 1
  }
  let across = { (y: Int) in (left...right).map { coverage($0, y) } }
  let down = { (x: Int) in (top...bottom).map { coverage(x, $0) } }
  let start = (Double(left) - beyond(down(left - 1), down(left)), Double(top) - beyond(across(top - 1), across(top)))
  let end = (Double(right + 1) + beyond(down(right + 1), down(right)), Double(bottom + 1) + beyond(across(bottom + 1), across(bottom)))
  facts["reach"] = [
    "x": point(start.0), "y": point(start.1),
    "width": number(CGFloat(end.0 - start.0) / scale), "height": number(CGFloat(end.1 - start.1) / scale),
  ]
  return facts
}

/// The color that most pixels of the area have, of those more than 3 from `background` when
/// one is given.
func mostFrequent(
  _ rep: some Raster, _ xs: Range<Int>, _ ys: Range<Int>, apartFrom background: [Int]?
) -> [Int]? {
  var counts: [[Int]: Int] = [:]
  for y in ys {
    for x in xs {
      let here = rep.pixel(x, y)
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
