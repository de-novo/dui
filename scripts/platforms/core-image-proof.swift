// Draws each `NSCIImageRep` of fixtures/native-core-image/calls.swift as AppKit does, and the
// picture of core-image-run.mjs in its place, for core-image-proof.mjs to compare.
//
//   core-image-proof draw FOLDER      app-NAME.png for each recipe on a fine screen, and the names
//   core-image-proof compare FOLDER   the largest difference of each way and size, as JSON
import AppKit

/// How large a view draws a recipe of a size: in its own, on a fine screen, and stretched.
let scales: [(name: String, x: CGFloat, y: CGFloat)] = [("1", 1, 1), ("2", 2, 2), ("wide", 2.5, 1.5)]

func canvas(_ size: NSSize, _ scale: (name: String, x: CGFloat, y: CGFloat), _ paint: (NSRect) -> Void) -> NSBitmapImageRep {
  let (width, height) = (Int((size.width * scale.x).rounded()), Int((size.height * scale.y).rounded()))
  let bitmap = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true,
    isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!.retagging(with: .sRGB)!
  NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
  paint(NSRect(x: 0, y: 0, width: width, height: height))
  NSGraphicsContext.current = nil
  return bitmap
}

func save(_ bitmap: NSBitmapImageRep, _ path: String) throws {
  try bitmap.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: path))
}

func read(_ path: String) throws -> NSBitmapImageRep {
  NSBitmapImageRep(data: try Data(contentsOf: URL(fileURLWithPath: path)))!
}

/// The ways an app draws a representation, with the name of the run that gives its picture.
let ways: [(name: String, run: String, paint: (NSCIImageRep, NSRect) -> Void)] = [
  ("rep", "extent", { $0.draw(in: $1) }),
  (
    "view", "extent",
    { picture, area in
      let view = NSImageView(frame: area)
      view.imageScaling = .scaleAxesIndependently
      view.image = image(of: picture)
      view.displayIgnoringOpacity(area, in: NSGraphicsContext.current!)
    }
  ),
  ("image", "origin", { image(of: $0).draw(in: $1) }),
]

func image(of picture: NSCIImageRep) -> NSImage {
  let image = NSImage(size: picture.size)
  image.addRepresentation(picture)
  return image
}

func recipes() -> [(name: String, picture: NSCIImageRep?)] {
  let app = Pictures()
  return [
    ("typed", app.typed()), ("named", app.named()), ("parameters", app.parameters()), ("code", app.code()), ("steps", app.steps()),
    ("applied", app.applied()), ("moved", app.moved()), ("masked", app.masked()), ("bars", app.bars()), ("plain", app.plain()),
    ("state", app.state()), ("passedOn", app.passedOn()),
  ]
}

func draw(_ folder: String) throws {
  for (name, picture) in recipes() {
    guard let picture else { throw CocoaError(.featureUnsupported) }
    try save(canvas(picture.size, scales[1]) { picture.draw(in: $0) }, "\(folder)/app-\(name).png")
  }
  print(recipes().map(\.name).joined(separator: " "))
}

/// Compares each way of the app with the picture of the run, drawn like any other picture.
func compare(_ folder: String) throws {
  var all: [String: [String: Int]] = [:]
  for (name, made) in recipes() {
    for way in ways {
      guard let picture = made, let run = try? read("\(folder)/run-\(name)-\(way.run).png") else { continue }
      for scale in scales {
        let own = canvas(picture.size, scale) { way.paint(picture, $0) }
        let mine = canvas(NSSize(width: run.pixelsWide, height: run.pixelsHigh), scale) { area in
          NSGraphicsContext.current!.cgContext.draw(run.cgImage!, in: area)
        }
        all[name, default: [:]]["\(way.name) \(scale.name)"] = compare(mine, own)
      }
    }
  }
  print(String(decoding: try JSONSerialization.data(withJSONObject: all), as: UTF8.self))
}

func compare(_ a: NSBitmapImageRep, _ b: NSBitmapImageRep) -> Int {
  guard a.pixelsWide == b.pixelsWide, a.pixelsHigh == b.pixelsHigh else { return 999 }
  var (largest, one, other) = (0, [Int](repeating: 0, count: 4), [Int](repeating: 0, count: 4))
  for y in 0..<a.pixelsHigh {
    for x in 0..<a.pixelsWide {
      a.getPixel(&one, atX: x, y: y)
      b.getPixel(&other, atX: x, y: y)
      // A PNG keeps the color of a pixel apart from its opacity, where a clear one has none.
      let off = (0..<4).map { $0 == 3 ? abs(one[3] - other[3]) : abs(one[$0] * one[3] - other[$0] * other[3]) / 255 }.max()!
      largest = max(largest, off)
    }
  }
  return largest
}

@main struct Proof {
  static func main() throws {
    let given = CommandLine.arguments
    if given[1] == "draw" { try draw(given[2]) } else { try compare(given[2]) }
  }
}
