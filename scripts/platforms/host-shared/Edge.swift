// The edge of a drawn shape seen from one side of the frame: inward from the window around
// the frame, along one row or column, the first pixel unlike the window, how far its color
// runs, and the color just inside that run. A bezel's four edges give its inset from the
// frame, the width and color of its outline and its fill.
import CoreGraphics

enum Side: String {
  case left, top, right, bottom
}

/// The edge seen from `side` along the row (left, right) or column (top, bottom) at `line`
/// points from the frame's top left. `inset` and `width` are in points from the frame's edge.
func edge(_ rep: some Raster, from side: Side, along line: CGFloat) -> [String: Any]? {
  let scale = rep.scale
  let fixed = Int(((line + margin) * scale).rounded(.down))
  let count = side == .left || side == .right ? rep.width : rep.height
  let pixel = { (step: Int) -> [Int] in
    switch side {
    case .left: return rep.pixel(step, fixed)
    case .right: return rep.pixel(rep.width - 1 - step, fixed)
    case .top: return rep.pixel(fixed, step)
    case .bottom: return rep.pixel(fixed, rep.height - 1 - step)
    }
  }
  let unlike = { (a: [Int], b: [Int]) in (0..<3).contains { abs(a[$0] - b[$0]) > 2 } }
  let outside = Int((margin / 2 * scale).rounded(.down))
  let window = pixel(outside)
  guard let first = (outside..<count).first(where: { unlike(pixel($0), window) }) else { return nil }
  let color = pixel(first)
  var last = first
  while last + 1 < count && !unlike(pixel(last + 1), color) { last += 1 }
  let frame = Int((margin * scale).rounded(.down))
  let points = { (pixels: Int) in (Double(pixels) / Double(scale) * 10_000).rounded() / 10_000 }
  return [
    "inset": points(first - frame), "width": points(last - first + 1),
    "color": hex(color), "inside": hex(pixel(min(last + 1, count - 1))),
  ]
}
