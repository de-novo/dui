// What a `TextRenderer` of SwiftUI draws, for the drawing converters (docs/en/source-model.md,
// Drawings): each case draws a text through a renderer of the application, writes the runs that it
// drew and draws those again in a canvas. The two pictures are the same when the written facts are
// enough. Everything is offscreen at two pixels a point; no window is ever shown.
// `node scripts/platforms/drawing-measures.mjs text-renderer` compiles and runs it.
import AppKit
import SwiftUI

typealias Facts = [String: Any]
let (width, height) = (220.0, 90.0)
/// Where the box of the text begins in the frame, and what its first baseline is measured from.
let origin = CGPoint(x: 39, y: 17)

func bytes(_ image: CGImage) -> [UInt8] {
  var bytes = [UInt8](repeating: 0, count: image.width * image.height * 4)
  let onto = CGContext(
    data: &bytes, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: image.width * 4,
    space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  onto.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
  return bytes
}

@MainActor func picture(_ view: some View) -> [UInt8] {
  let renderer = ImageRenderer(content: view.frame(width: width, height: height))
  renderer.scale = 2
  return bytes(renderer.cgImage!)
}

func off(_ one: [UInt8], _ other: [UInt8]) -> Int { zip(one, other).map { abs(Int($0) - Int($1)) }.max()! }

/// The edges of what is drawn, in points.
func ink(_ picture: [UInt8]) -> [Double] {
  let across = Int(width * 2)
  let seen = (0..<Int(height * 2) * across).filter { picture[$0 * 4 + 3] > 0 }
  let (columns, rows) = (seen.map { $0 % across }, seen.map { $0 / across })
  return [columns.min()!, rows.min()!, columns.max()! + 1, rows.max()! + 1].map { Double($0) / 2 }
}

struct Way {
  var opacity = 1.0
  var moved = CGSize.zero
  /// A box of its own behind each run, this much larger.
  var behind: Double?
}

final class Seen: @unchecked Sendable { var runs: [CGPoint] = [] }

struct Renderer: TextRenderer {
  let way: Way
  let seen: Seen
  var displayPadding = EdgeInsets()

  func draw(layout: Text.Layout, in context: inout GraphicsContext) {
    seen.runs = []
    for run in layout.flatMap({ $0 }) {
      seen.runs.append(run.typographicBounds.origin)
      var own = context
      own.opacity = way.opacity
      own.translateBy(x: way.moved.width, y: way.moved.height)
      if let behind = way.behind { own.fill(Path(run.typographicBounds.rect.insetBy(dx: -behind, dy: -behind)), with: .color(.red)) }
      own.draw(run)
    }
  }
}

let pieces: [(text: String, size: Double, color: [Double])] = [("Some words", 20, [0, 0, 0.5]), ("and more ", 20, [0, 0, 0.5]), ("here", 26, [0, 0, 0])]
func piece(_ index: Int) -> Text {
  let (text, size, color) = pieces[index]
  return Text(text).font(.custom("Helvetica", size: size)).foregroundColor(Color(.sRGB, red: color[0], green: color[1], blue: color[2]))
}

@MainActor func row(_ name: String, _ way: Way) -> Facts {
  let (seen, words) = (Seen(), piece(0) + Text("\n") + piece(1) + piece(2))
  let shown = picture(words.textRenderer(Renderer(way: way, seen: seen)))
  let runs = seen.runs
  let redrawn = picture(Canvas { context, _ in
    for (index, start) in runs.enumerated() {
      var own = context
      own.opacity = way.opacity
      own.translateBy(x: origin.x + way.moved.width, y: origin.y + way.moved.height)
      let text = own.resolve(piece(index))
      own.draw(text, at: CGPoint(x: start.x, y: start.y - text.firstBaseline(in: CGSize(width: 1000, height: 1000))), anchor: .topLeading)
    }
  })
  let calls = zip(pieces, runs).flatMap { piece, start -> [Facts] in
    [
      ["path": "save"],
      ["path": "SwiftUICore.GraphicsContext.translateBy(x:y:)", "value": ["x": way.moved.width, "y": way.moved.height]],
      ["path": "SwiftUICore.GraphicsContext.draw(_:options:)", "value": ["text": piece.text, "x": start.x, "y": start.y, "font": ["families": ["Helvetica"], "size": piece.size], "paint": ["color": piece.color.map { Int(($0 * 255).rounded()) } + [255], "alpha": way.opacity] as Facts] as Facts],
      ["path": "restore"],
    ]
  }
  return ["name": name, "changes": off(picture(words), shown), "off": off(shown, redrawn), "facts": calls]
}

@main struct Main {
  @MainActor static func main() throws {
    let rows = [row("as they are", Way()), row("moved and half as opaque", Way(opacity: 0.5, moved: CGSize(width: 3, height: 4)))]
    let paddings = [0.0, 10, 40].map { padding -> Facts in
      let view = piece(0).textRenderer(Renderer(way: Way(behind: 20), seen: Seen(), displayPadding: EdgeInsets(top: padding, leading: padding, bottom: padding, trailing: padding)))
      return ["padding": padding, "plain": ink(picture(view)), "group": ink(picture(view.drawingGroup())), "filtered": ink(picture(view.compositingGroup().blur(radius: 1)))]
    }
    let version = ProcessInfo.processInfo.operatingSystemVersion
    let measured: Facts = ["system": "\(version.majorVersion).\(version.minorVersion)", "rows": rows, "displayPadding": paddings]
    FileHandle.standardOutput.write(try JSONSerialization.data(withJSONObject: measured, options: [.sortedKeys, .prettyPrinted]))
  }
}
