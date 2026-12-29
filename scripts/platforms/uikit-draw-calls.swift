// The cases of fixtures/native-drawing/apple-calls.json that UIKit draws by itself, offscreen, one pixel a point, as a
// Mac Catalyst app; drawing-replay.swift lays the converted commands beside them.
import UIKit

let format: UIGraphicsImageRendererFormat = {
  let format = UIGraphicsImageRendererFormat()
  format.scale = 1
  format.preferredRange = .standard
  return format
}()

@MainActor func drawn(_ draw: (UIGraphicsImageRendererContext) -> Void) -> CGImage {
  let renderer = UIGraphicsImageRenderer(size: CGSize(width: 48, height: 32), format: format)
  return renderer.image { context in
    UIColor(red: 0.8, green: 0.8, blue: 0.4, alpha: 1).setFill()
    context.cgContext.fill(CGRect(x: 0, y: 0, width: 48, height: 32))
    UIColor(red: 1, green: 0, blue: 0, alpha: 0.5).setFill()
    UIColor(red: 0, green: 0, blue: 1, alpha: 1).setStroke()
    draw(context)
  }.cgImage!
}

@MainActor func ring(evenOdd: Bool) -> UIBezierPath {
  let path = UIBezierPath(rect: CGRect(x: 6, y: 4, width: 36, height: 24))
  path.append(UIBezierPath(rect: CGRect(x: 14, y: 10, width: 20, height: 12)))
  path.usesEvenOddFillRule = evenOdd
  return path
}

@MainActor func bend() -> UIBezierPath {
  let path = UIBezierPath()
  path.move(to: CGPoint(x: 8, y: 26))
  path.addLine(to: CGPoint(x: 24, y: 8))
  path.addLine(to: CGPoint(x: 40, y: 26))
  path.lineWidth = 4
  return path
}

@MainActor func styled() -> UIBezierPath {
  let path = bend()
  (path.lineCapStyle, path.lineJoinStyle) = (.round, .bevel)
  path.setLineDash([6, 7], count: 2, phase: 2)
  return path
}

@main struct Main {
  @MainActor static func main() throws {
    let place = CGRect(x: 10.5, y: 6, width: 30, height: 20)
    let whole = CGRect(x: 10, y: 6, width: 30, height: 20)
    let operators: [String: CGBlendMode] = [
      "copy": .copy, "clear": .clear, "source-in": .sourceIn, "source-out": .sourceOut,
      "destination-in": .destinationIn, "destination-atop": .destinationAtop,
    ]
    let operated = operators.map { name, mode in
      ("uikit \(name)", drawn { _ in ring(evenOdd: false).fill(with: mode, alpha: 0.5) })
    }
    try compare(
      "iOS \(UIDevice.current.systemVersion)",
      [
        "uikit fill": drawn { _ in ring(evenOdd: false).fill() },
        "uikit fill even odd": drawn { _ in ring(evenOdd: true).fill() },
        "uikit fill multiplied": drawn { _ in ring(evenOdd: false).fill(with: .multiply, alpha: 0.5) },
        "uikit stroke": drawn { _ in bend().stroke() },
        "uikit stroke by style": drawn { _ in styled().stroke() },
        "uikit stroke multiplied": drawn { _ in bend().stroke(with: .multiply, alpha: 0.5) },
        "uikit rectangle": drawn { $0.fill(place) },
        "uikit rectangle multiplied": drawn { $0.fill(place, blendMode: .multiply) },
        "uikit frame": drawn { $0.stroke(whole) },
        "uikit frame multiplied": drawn { $0.stroke(whole, blendMode: .multiply) },
      ].merging(operated) { first, _ in first })
  }
}
