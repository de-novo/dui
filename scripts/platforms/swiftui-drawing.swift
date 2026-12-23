// Measures what SwiftUI's GraphicsContext does where Apple documents no numbers, for the
// drawing converters (docs/en/source-model.md, Drawings). Everything is drawn offscreen at one
// pixel a point and written as JSON to standard output; no window is ever shown.
// `node scripts/platforms/drawing-measures.mjs swiftui` compiles and runs it.
import AppKit
import SwiftUI

typealias Context = GraphicsContext

/// A picture as rows of straight-forward RGBA bytes, premultiplied, in sRGB.
struct Pixels {
  let width: Int
  let height: Int
  var bytes: [UInt8]

  init(_ image: CGImage) {
    (width, height) = (image.width, image.height)
    bytes = [UInt8](repeating: 0, count: width * height * 4)
    let space = CGColorSpace(name: CGColorSpace.sRGB)!
    let onto = CGContext(
      data: &bytes, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
      space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    onto.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
  }

  func at(_ x: Int, _ y: Int) -> [Int] {
    (0..<4).map { Int(bytes[(y * width + x) * 4 + $0]) }
  }
  func alphas(_ y: Int) -> [Int] { (0..<width).map { at($0, y)[3] } }
}

func color(_ r: Double, _ g: Double, _ b: Double, _ a: Double = 1) -> Color {
  Color(.sRGB, red: r, green: g, blue: b, opacity: a)
}
let (black, red, blue) = (color(0, 0, 0), color(1, 0, 0), color(0, 0, 1))
func box(_ x: Double, _ y: Double, _ width: Double, _ height: Double) -> Path {
  Path(CGRect(x: x, y: y, width: width, height: height))
}

@MainActor func drawn(
  _ width: Double, _ height: Double, _ draw: @escaping (inout Context) -> Void
) -> Pixels {
  let canvas = Canvas { context, _ in draw(&context) }.frame(width: width, height: height)
  let renderer = ImageRenderer(content: canvas)
  renderer.scale = 1
  return Pixels(renderer.cgImage!)
}

/// The alpha across a straight edge at 80 of a shape that covers everything to its left.
@MainActor func edges() -> [String: Any] {
  var out: [String: [String: [Int]]] = ["blur": [:], "shadow": [:]]
  for radius in [1.0, 2, 4, 8, 12, 16, 24] {
    for (name, filter) in [
      ("blur", Context.Filter.blur(radius: radius)),
      ("shadow", .shadow(color: black, radius: radius, options: .shadowOnly)),
    ] {
      out[name]!["\(Int(radius))"] = drawn(160, 160) { context in
        context.addFilter(filter)
        context.fill(box(-200, -200, 280, 600), with: .color(black))
      }.alphas(80)
    }
  }
  return out
}

/// What each color filter makes of five colors.
@MainActor func filters() -> [String: Any] {
  let colors = [
    (0.6, 0.3, 0.3, 1.0), (0.3, 0.6, 0.3, 1.0), (0.3, 0.3, 0.6, 1.0), (0.3, 0.3, 0.3, 1.0),
    (0.6, 0.3, 0.3, 0.5),
  ]
  let named: [(String, Context.Filter)] = [
    ("brightness 0.2", .brightness(0.2)), ("contrast 0.5", .contrast(0.5)),
    ("contrast 1.5", .contrast(1.5)), ("saturation 0.5", .saturation(0.5)),
    ("grayscale 0.5", .grayscale(0.5)), ("grayscale 1", .grayscale(1)),
    ("hueRotation 90", .hueRotation(.degrees(90))), ("colorInvert 1", .colorInvert(1)),
    ("colorInvert 0.25", .colorInvert(0.25)), ("luminanceToAlpha", .luminanceToAlpha),
    ("colorMultiply 0.5 0.25 1 0.5", .colorMultiply(color(0.5, 0.25, 1, 0.5))),
    ("alphaThreshold 0.4 0.6 blue", .alphaThreshold(min: 0.4, max: 0.6, color: blue)),
  ]
  let results = named.map { name, filter in
    (name, colors.map { r, g, b, a in
      drawn(8, 8) { context in
        context.addFilter(filter)
        context.fill(box(-50, -50, 108, 108), with: .color(color(r, g, b, a)))
      }.at(4, 4)
    })
  }
  return [
    "colors": colors.map { [$0.0, $0.1, $0.2, $0.3] },
    "results": Dictionary(uniqueKeysWithValues: results),
  ]
}

/// The colors along y = 10 of shapes under filters: one entry for every even x.
@MainActor func state() -> [String: Any] {
  let shape = box(10, 5, 12, 10)
  func moved(_ options: Context.ShadowOptions = []) -> Context.Filter {
    .shadow(color: blue, radius: 0, x: 6, options: options)
  }
  let half = Context.Shading.color(red.opacity(0.5))
  let options: [(String, Context.ShadowOptions)] = [
    ("shadow", []), ("shadowAbove", .shadowAbove), ("shadowOnly", .shadowOnly),
    ("invertsAlpha", .invertsAlpha), ("invertsAlpha shadowOnly", [.invertsAlpha, .shadowOnly]),
    ("disablesGroup", .disablesGroup),
  ]
  var cases: [(String, (inout Context) -> Void)] = options.map { name, options in
    (name, { context in
      context.addFilter(moved(options))
      context.fill(shape, with: half)
    })
  }
  cases += [
    ("two operations", { context in
      context.addFilter(moved())
      context.fill(shape, with: .color(red))
      context.fill(box(4, 5, 4, 10), with: .color(red))
    }),
    ("two operations in a layer", { context in
      context.addFilter(moved())
      context.drawLayer { layer in
        layer.fill(shape, with: .color(red))
        layer.fill(box(4, 5, 4, 10), with: .color(red))
      }
    }),
    ("inverted shadow of a half transparent layer", { context in
      context.addFilter(moved([.invertsAlpha, .shadowOnly]))
      context.drawLayer { $0.fill(shape, with: half) }
    }),
    ("shadow then invert", { context in
      context.addFilter(moved())
      context.addFilter(.colorInvert(1))
      context.fill(shape, with: .color(red))
    }),
    ("invert then shadow", { context in
      context.addFilter(.colorInvert(1))
      context.addFilter(moved())
      context.fill(shape, with: .color(red))
    }),
    ("clip then shadow", { context in
      context.clip(to: box(0, 0, 24, 20))
      context.addFilter(moved())
      context.fill(shape, with: .color(red))
    }),
    ("shadow then clip", { context in
      context.addFilter(moved())
      context.clip(to: box(0, 0, 16, 20))
      context.fill(shape, with: .color(red))
    }),
    ("shadow then scale 2", { context in
      context.addFilter(moved())
      context.scaleBy(x: 2, y: 1)
      context.fill(box(5, 5, 2, 10), with: .color(red))
    }),
    ("scale 2 then shadow", { context in
      context.scaleBy(x: 2, y: 1)
      context.addFilter(moved())
      context.fill(box(5, 5, 2, 10), with: .color(red))
    }),
    ("context opacity 0.5", { context in
      context.opacity = 0.5
      context.addFilter(moved())
      context.fill(shape, with: .color(red))
    }),
    ("clip to a layer", { context in
      context.clipToLayer(opacity: 0.5) { $0.fill(box(14, 0, 40, 20), with: half) }
      context.fill(shape, with: .color(red))
    }),
    ("clip to the inverse of a layer", { context in
      context.clipToLayer(opacity: 0.5, options: .inverse) {
        $0.fill(box(14, 0, 40, 20), with: half)
      }
      context.fill(shape, with: .color(red))
    }),
    ("fill without antialiasing", { context in
      let style = FillStyle(eoFill: false, antialiased: false)
      context.fill(box(10.4, 5, 9.4, 10), with: .color(red), style: style)
    }),
  ]
  return Dictionary(uniqueKeysWithValues: cases.map { name, draw in
    let picture = drawn(40, 20, draw)
    return (name, stride(from: 0, to: 40, by: 2).map { picture.at($0, 10) })
  })
}

/// The red of the pixels of a tiled image whose columns are 0, 16, 32 … in red, and whose rows
/// are the same in green: along y = 10 and along x = 10.
@MainActor func tiles() -> [String: Any] {
  var bytes = [UInt8](repeating: 255, count: 16 * 16 * 4)
  for at in 0..<256 {
    (bytes[at * 4], bytes[at * 4 + 1]) = (UInt8(at % 16 * 16), UInt8(at / 16 * 16))
  }
  let onto = CGContext(
    data: &bytes, width: 16, height: 16, bitsPerComponent: 8, bytesPerRow: 64,
    space: CGColorSpace(name: CGColorSpace.sRGB)!,
    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  let image = Image(onto.makeImage()!, scale: 1, label: Text(""))
  let middle = CGRect(x: 0.25, y: 0.25, width: 0.5, height: 0.5)
  let whole = CGRect(x: 0, y: 0, width: 1, height: 1)
  let cases: [(String, CGPoint, CGRect, CGFloat)] = [
    ("whole", .zero, whole, 1), ("whole from 3 2", CGPoint(x: 3, y: 2), whole, 1),
    ("middle", .zero, middle, 1), ("middle from 3 0 twice as large", CGPoint(x: 3, y: 0), middle, 2),
  ]
  return Dictionary(uniqueKeysWithValues: cases.map { name, origin, part, scale in
    let picture = drawn(40, 40) { context in
      let shading = Context.Shading.tiledImage(image, origin: origin, sourceRect: part, scale: scale)
      context.fill(box(0, 0, 40, 40), with: shading)
    }
    let (x, y) = ((0..<40).map { picture.at($0, 10)[0] }, (0..<40).map { picture.at(10, $0)[1] })
    return (name, ["x": x, "y": y])
  })
}

/// Mesh gradients as shadings, with the points in the space of the context.
@MainActor func meshes() -> [String: Any] {
  let four = [red, color(0, 1, 0), blue, color(1, 1, 1)]
  func filled(
    _ width: Int, _ points: [SIMD2<Float>], _ colors: [Color], _ smooth: Bool
  ) -> Pixels {
    let mesh = MeshGradient(
      width: width, height: 2, points: points, colors: colors, smoothsColors: smooth)
    return drawn(40, 40) { $0.fill(box(0, 0, 40, 40), with: .meshGradient(mesh)) }
  }
  func grid(_ picture: Pixels) -> [[Int]] {
    [5, 15, 25, 35].flatMap { y in [5, 15, 25, 35].map { x in picture.at(x, y) } }
  }
  let square: [SIMD2<Float>] = [[0, 0], [40, 0], [0, 40], [40, 40]]
  let bent: [SIMD2<Float>] = [[4, 2], [36, 10], [2, 38], [30, 30]]
  var out: [String: Any] = [:]
  for (name, smooth) in [("", false), (" smoothed", true)] {
    out["square" + name] = grid(filled(2, square, four, smooth))
    out["bent" + name] = grid(filled(2, bent, four, smooth))
    // Columns at 0, 10, 20 and 40 in these grays.
    let columns: [SIMD2<Float>] = [0, 40].flatMap { y in [0, 10, 20, 40].map { [$0, y] } }
    for grays in [[0, 1, 0.5, 0], [1, 0.8, 0, 0], [0, 0.1, 0.4, 1]] {
      let colors = grays.map { color($0, $0, $0) }
      let picture = filled(4, columns, colors + colors, smooth)
      out["columns \(grays)" + name] = (0..<40).map { picture.at($0, 20)[0] }
    }
  }
  return out.merging(bentMeshes()) { $1 }
}

/// Meshes whose inner lines bend, whose sides have handles and whose colors mix in Oklab,
/// 400 points wide: SwiftUI bends a small mesh in few steps.
@MainActor func bentMeshes() -> [String: Any] {
  let shades = [0, 0.9, 0.2, 0.5, 0.1, 0.8, 1, 0.3, 0.6].map { color($0, 1 - $0, 0.2) }
  var points: [SIMD2<Float>] = [0, 200, 400].flatMap { y in [0, 200, 400].map { [$0, y] } }
  points[4] = [280, 160]
  func handled(_ place: SIMD2<Float>, _ ways: [SIMD2<Float>]) -> MeshGradient.BezierPoint {
    .init(
      position: place, leadingControlPoint: ways[0], topControlPoint: ways[1],
      trailingControlPoint: ways[2], bottomControlPoint: ways[3])
  }
  let curved = [
    handled([80, 80], [[40, 80], [80, 40], [160, 0], [40, 160]]),
    handled([320, 80], [[240, 120], [320, 40], [360, 80], [360, 200]]),
    handled([80, 320], [[40, 320], [120, 240], [160, 360], [80, 360]]),
    handled([320, 320], [[200, 280], [280, 280], [360, 320], [320, 360]]),
  ]
  let meshes: [(String, MeshGradient)] = [
    ("inner point moved", .init(width: 3, height: 3, points: points, colors: shades)),
    (
      "inner point moved, perceptual",
      .init(width: 3, height: 3, points: points, colors: shades, colorSpace: .perceptual)
    ),
    (
      "handles",
      .init(
        width: 2, height: 2, bezierPoints: curved, colors: Array(shades[0..<4]),
        smoothsColors: false)
    ),
  ]
  return Dictionary(uniqueKeysWithValues: meshes.map { name, mesh in
    let picture = drawn(400, 400) { $0.fill(box(0, 0, 400, 400), with: .meshGradient(mesh)) }
    let places = [40, 120, 200, 280, 360]
    return (name, places.flatMap { y in places.map { x in picture.at(x, y) } })
  })
}

@MainActor func main() throws {
  NSApplication.shared.setActivationPolicy(.prohibited)
  let measured: [String: Any] = [
    "system": ProcessInfo.processInfo.operatingSystemVersionString,
    "edge": 80, "edges": edges(), "filters": filters(), "state": state(), "tiles": tiles(),
    "meshes": meshes(),
  ]
  let data = try JSONSerialization.data(withJSONObject: measured, options: .sortedKeys)
  FileHandle.standardOutput.write(data)
}
try MainActor.assumeIsolated { try main() }
