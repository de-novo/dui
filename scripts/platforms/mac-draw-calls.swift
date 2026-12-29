// The cases of fixtures/native-drawing/apple-calls.json that SwiftUI's GraphicsContext and AppKit draw by themselves,
// offscreen, one pixel a point; drawing-replay.swift lays the converted commands beside them.
import AppKit
import SwiftUI

typealias Draw = (inout GraphicsContext) -> Void

let box = Path(CGRect(x: 10, y: 6, width: 30, height: 20))
let ring = Path { path in
  path.addRect(CGRect(x: 6, y: 4, width: 36, height: 24))
  path.addRect(CGRect(x: 14, y: 10, width: 20, height: 12))
}
let bend = Path { path in
  path.move(to: CGPoint(x: 8, y: 26))
  path.addLine(to: CGPoint(x: 24, y: 8))
  path.addLine(to: CGPoint(x: 40, y: 26))
}
let red = GraphicsContext.Shading.color(Color(.sRGB, red: 1, green: 0, blue: 0))
let dull = Color(.sRGB, red: 0.6, green: 0.2, blue: 0.4)
let blue = Color(.sRGB, red: 0, green: 0, blue: 1)
let green = Color(.sRGB, red: 0, green: 0.8, blue: 0)
let two = Gradient(colors: [Color(.sRGB, red: 1, green: 0, blue: 0), blue])

func filtered(_ filter: GraphicsContext.Filter) -> Draw {
  { context in
    context.addFilter(filter)
    context.fill(box, with: .color(dull))
  }
}
func shaded(_ shading: GraphicsContext.Shading) -> Draw { { $0.fill(box, with: shading) } }
func across(_ options: GraphicsContext.GradientOptions) -> Draw {
  let (from, to) = (CGPoint(x: 18, y: 6), CGPoint(x: 26, y: 10))
  return shaded(.linearGradient(two, startPoint: from, endPoint: to, options: options))
}
func around(_ options: GraphicsContext.GradientOptions) -> Draw {
  let center = CGPoint(x: 24, y: 14)
  return shaded(
    .radialGradient(two, center: center, startRadius: 3, endRadius: 9, options: options))
}

let calls: [String: Draw] = [
  "swiftui fill": { $0.fill(ring, with: red) },
  "swiftui fill even odd": { $0.fill(ring, with: red, style: FillStyle(eoFill: true)) },
  "swiftui fill without antialiasing": { context in
    let place = Path(CGRect(x: 10.4, y: 6.3, width: 20.3, height: 9.4))
    context.fill(place, with: red, style: FillStyle(antialiased: false))
  },
  "swiftui stroke by width": { $0.stroke(bend, with: red, lineWidth: 3) },
  "swiftui stroke by style": { context in
    let style = StrokeStyle(
      lineWidth: 4, lineCap: .round, lineJoin: .bevel, miterLimit: 10, dash: [6, 7], dashPhase: 2)
    context.stroke(bend, with: red, style: style)
  },
  "swiftui stroke with a miter": { context in
    context.stroke(bend, with: red, style: StrokeStyle(lineWidth: 4))
  },
  "swiftui rotate": { context in
    context.rotate(by: .degrees(20))
    context.fill(box, with: red)
  },
  "swiftui blur": filtered(.blur(radius: 2)),
  "swiftui brightness": filtered(.brightness(0.2)),
  "swiftui invert": filtered(.colorInvert(0.75)),
  "swiftui contrast": filtered(.contrast(1.5)),
  "swiftui grayscale": filtered(.grayscale(0.5)),
  "swiftui hue rotation": filtered(.hueRotation(.degrees(90))),
  "swiftui saturation": filtered(.saturation(0.5)),
  "swiftui shadow": filtered(.shadow(color: blue, radius: 2, x: 4, y: 3)),
  "swiftui linear gradient": across([]),
  "swiftui linear gradient again": across(.repeat),
  "swiftui linear gradient mirrored": across(.mirror),
  "swiftui radial gradient": around([]),
  "swiftui radial gradient again": around(.repeat),
  "swiftui conic gradient": shaded(
    .conicGradient(two, center: CGPoint(x: 24, y: 14), angle: .degrees(60))),
  "swiftui foreground": shaded(.foreground),
  "swiftui palette": shaded(.palette([.color(blue), red])),
]

let operators: [String: GraphicsContext.BlendMode] = [
  "copy": .copy, "clear": .clear, "source-in": .sourceIn, "source-out": .sourceOut,
  "destination-in": .destinationIn, "destination-atop": .destinationAtop,
]
let half = GraphicsContext.Shading.color(Color(.sRGB, red: 1, green: 0, blue: 0, opacity: 128 / 255))
let ground = GraphicsContext.Shading.color(Color(.sRGB, red: 0, green: 1, blue: 0, opacity: 128 / 255))
let operated: [String: Draw] = Dictionary(
  uniqueKeysWithValues: operators.map { name, mode in
    ("swiftui \(name)", { context in
      context.fill(Path(CGRect(x: 0, y: 0, width: 48, height: 32)), with: ground)
      context.blendMode = mode
      context.fill(ring, with: half)
    })
  } + [
    ("swiftui stroke copy", { context in
      context.fill(box, with: ground)
      context.blendMode = .copy
      context.stroke(bend, with: half, lineWidth: 3)
    })
  ])

@MainActor func picture(_ draw: @escaping Draw) -> CGImage {
  let canvas = Canvas { context, _ in draw(&context) }
    .frame(width: 48, height: 32).foregroundStyle(green)
  let renderer = ImageRenderer(content: canvas)
  renderer.scale = 1
  return renderer.cgImage!
}

/// What AppKit draws in a view whose y runs down, over a gray ground where it is asked for.
func drawn(_ onGray: Bool, _ draw: () -> Void) -> CGImage {
  let sheet = Sheet(width: 48, height: 32)
  NSGraphicsContext.current = NSGraphicsContext(cgContext: sheet.context, flipped: true)
  if onGray {
    NSColor(srgbRed: 0.8, green: 0.8, blue: 0.4, alpha: 1).setFill()
    NSBezierPath(rect: NSRect(x: 0, y: 0, width: 48, height: 32)).fill()
  }
  NSColor(srgbRed: 1, green: 0, blue: 0, alpha: 0.5).setFill()
  NSColor(srgbRed: 0, green: 0, blue: 1, alpha: 1).setStroke()
  draw()
  return sheet.context.makeImage()!
}

func appKit() -> [String: CGImage] {
  let place = CGRect(x: 10.5, y: 6, width: 30, height: 20)
  let whole = CGRect(x: 10, y: 6, width: 30, height: 20)
  let both = [CGRect(x: 6, y: 4, width: 20, height: 16), CGRect(x: 16, y: 10, width: 20, height: 16)]
  return [
    "appkit fill": drawn(true) { place.fill() },
    "appkit fill multiplied": drawn(true) { place.fill(using: .multiply) },
    "appkit frame": drawn(true) { whole.frame() },
    "appkit frame by width": drawn(true) { whole.frame(withWidth: 3, using: .multiply) },
    "appkit fill of rectangles": drawn(true) { both.fill() },
  ]
}

@main struct Main {
  @MainActor static func main() throws {
    let system = ProcessInfo.processInfo.operatingSystemVersion
    let swiftUI = calls.merging(operated) { first, _ in first }.mapValues { picture($0) }
    try compare(
      "macOS \(system.majorVersion).\(system.minorVersion)",
      swiftUI.merging(appKit()) { first, _ in first })
  }
}
