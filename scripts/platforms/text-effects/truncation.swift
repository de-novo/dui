// Offscreen QuartzCore rendering. The ordered setters also go to the native mapper.
import AppKit
import QuartzCore

typealias Record = [String: Any]
let output = URL(fileURLWithPath: CommandLine.arguments[1])
let pictures = output.appendingPathComponent("pictures")
try FileManager.default.createDirectory(at: pictures, withIntermediateDirectories: true)

func dp(_ n: CGFloat) -> Record { ["value": n, "unit": "dp"] }
func frame(_ r: CGRect) -> [Any] {
  ["QuartzCore.CALayer.frame", ["x": dp(r.minX), "y": dp(r.minY), "width": dp(r.width), "height": dp(r.height)]]
}

struct Sample {
  let width: Int
  let height: Int
  let modes: [CATextLayerTruncationMode]
  let columns: Int?
  let text = "Archive-2026-12-26-incoming-documents-and-attachments-from-the-research-team.pdf"
  let fontSize: CGFloat = 30

  func draw(_ name: String, scale: Int) throws -> Record {
    let screen = CGRect(x: 0, y: 0, width: width, height: height)
    guard let font = NSFont(name: "Courier", size: fontSize), let family = font.familyName,
          let space = CGColorSpace(name: CGColorSpace.sRGB),
          let context = CGContext(data: nil, width: width * scale, height: height * scale, bitsPerComponent: 8,
            bytesPerRow: 0, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
    else { throw CocoaError(.fileWriteUnknown) }
    // Keep the full-width case and a second case with equal space on each
    // side of the middle ellipsis. Courier uses one advance for every letter.
    let advance = ("0" as NSString).size(withAttributes: [.font: font]).width
    let span = columns.map { (CGFloat($0) + 0.5) * advance } ?? CGFloat(width - 64)
    let box = CGRect(x: 32, y: 80, width: span, height: 52)
    let layer = CATextLayer()
    layer.frame = box
    layer.contentsScale = CGFloat(scale)
    layer.font = font
    layer.fontSize = fontSize
    layer.string = text
    layer.foregroundColor = NSColor.black.cgColor
    layer.isWrapped = false
    var facts: [[Any]] = [frame(layer.frame),
      ["QuartzCore.CATextLayer.font", ["familyName": ["value": family]]],
      ["QuartzCore.CATextLayer.fontSize", layer.fontSize, "dp"],
      ["QuartzCore.CATextLayer.foregroundColor", [0, 0, 0, 255]],
      ["QuartzCore.CATextLayer.isWrapped", layer.isWrapped]]
    for mode in modes {
      layer.truncationMode = mode
      facts.append(["QuartzCore.CATextLayer.truncationMode", layer.truncationMode.rawValue])
    }
    context.scaleBy(x: CGFloat(scale), y: CGFloat(scale))
    context.setFillColor(NSColor.white.cgColor)
    context.fill(screen)
    context.translateBy(x: box.minX, y: screen.height - box.maxY)
    layer.render(in: context)
    guard let image = context.makeImage(),
          let bytes = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])
    else { throw CocoaError(.fileWriteUnknown) }
    try bytes.write(to: pictures.appendingPathComponent("\(name)-light@\(scale)x.png"))
    let label: Record = ["view": "CATextLayer", "text": text, "facts": facts]
    let root: Record = ["view": "CALayer", "facts": [frame(screen)], "children": [label]]
    return ["size": [width, height], "root": root]
  }
}

let states: [(String, [CATextLayerTruncationMode])] = [
  ("middle", [.middle]), ("end", [.end]), ("reset", [.middle, .end])]
var cases: Record = [:]
for (width, height) in [(390, 844), (1440, 920)] {
  let widths: [(String, Int?)] = [("", nil), ("-columns", width == 390 ? 15 : 63)]
  for (suffix, columns) in widths {
    for (state, modes) in states {
      let name = "\(width)\(suffix)-\(state)"
      let sample = Sample(width: width, height: height, modes: modes, columns: columns)
      for scale in [1, 2] { cases[name] = try sample.draw(name, scale: scale) }
    }
  }
}
let source = "QuartzCore.CATextLayer.truncationMode, scripts/platforms/text-effects, macOS " + ProcessInfo.processInfo.operatingSystemVersionString
let result: Record = ["schemaVersion": 1, "source": source, "window": ["light": "#ffffff"], "cases": cases]
try JSONSerialization.data(withJSONObject: result, options: [.sortedKeys])
  .write(to: output.appendingPathComponent("measured.v1.json"))
