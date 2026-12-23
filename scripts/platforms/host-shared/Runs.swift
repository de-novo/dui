// The runs of ink down one column of a picture: where a mark such as a question mark is
// crossed by a vertical line, so that a table can place its parts, a hook, a stem and a dot,
// from measurement rather than from the symbol itself.
import CoreGraphics

/// Down the column at `x`, from `top` to `bottom` (points from the frame's top left), the
/// runs of pixels that lie at least halfway from the color at the column's top towards the
/// color that differs most from it, as `start` and `end` in points.
func runs(_ rep: some Raster, x: CGFloat, from top: CGFloat, to bottom: CGFloat) -> [[String: Any]] {
  let scale = rep.scale
  let device = { (value: CGFloat) in Int(((value + margin) * scale).rounded(.down)) }
  let column = device(x)
  let rows = device(top)..<min(device(bottom), rep.height)
  guard !rows.isEmpty else { return [] }
  let background = rep.pixel(column, rows.lowerBound)
  let spread = { (y: Int) in
    let here = rep.pixel(column, y)
    return (0..<3).map { abs(here[$0] - background[$0]) }.max() ?? 0
  }
  let ink = rows.map(spread).max() ?? 0
  guard ink > 24 else { return [] }
  let points = { (pixel: Int) in ((Double(pixel) / Double(scale) - Double(margin)) * 10_000).rounded() / 10_000 }
  var found: [[String: Any]] = []
  var start: Int?
  for y in rows {
    let inside = spread(y) * 2 >= ink
    if inside, start == nil { start = y }
    if !inside, let begun = start {
      found.append(["start": points(begun), "end": points(y)])
      start = nil
    }
  }
  if let begun = start { found.append(["start": points(begun), "end": points(rows.upperBound)]) }
  return found
}
