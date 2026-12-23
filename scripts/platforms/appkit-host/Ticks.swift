// The ticks of a ruler, which AppKit places on whole points and does not list.
import AppKit

/// The ticks that hang from a horizontal line whose lower edge is at `top`: where each begins,
/// and how far it reaches down from that edge, up to `bottom`.
func ticks(_ rep: some Raster, under top: CGFloat, to bottom: CGFloat) -> [Facts] {
  let device = { (value: CGFloat) in Int(((value + margin) * rep.scale).rounded(.down)) }
  let points = { (pixels: Int) in number(CGFloat(pixels) / rep.scale) }
  let (row, last) = (device(top), device(bottom))
  let start = device(0)
  let background = rep.pixel(start, last)
  let isInk = { (x: Int, y: Int) in (0..<3).contains { abs(rep.pixel(x, y)[$0] - background[$0]) > 24 } }
  var found: [Facts] = []
  for x in start..<(rep.width - start) where isInk(x, row) && (x == start || !isInk(x - 1, row)) {
    let end = (row..<last).first { !isInk(x, $0) } ?? last
    found.append(["x": points(x - start), "height": points(end - row)])
  }
  return found
}
