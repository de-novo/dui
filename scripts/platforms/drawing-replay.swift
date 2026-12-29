// Draws the model's drawing commands (docs/en/source-model.md, Drawings) with Core Graphics, one
// pixel a unit, so that a host can lay them beside what the platform's own calls draw. Only
// what the cases of fixtures/native-drawing/apple-calls.json need: a command it does not
// know stops the run.
import CoreGraphics
import Foundation

typealias Fields = [String: Any]

func failed(_ text: String) -> Never { fatalError("the replay does not draw \(text)") }
func number(_ fields: Fields, _ name: String) -> CGFloat {
  guard let value = fields[name] as? NSNumber else { failed("a missing \(name)") }
  return CGFloat(value.doubleValue)
}

/// "#rrggbbaa" as parts from 0 to 1.
func parts(_ hex: String) -> [Double] {
  let value = UInt32(hex.dropFirst(), radix: 16)!
  return [24, 16, 8, 0].map { Double(value >> $0 & 255) / 255 }
}

let sRGB = CGColorSpace(name: CGColorSpace.sRGB)!

/// Pixels as premultiplied parts from 0 to 1, rows from the top.
struct Raster {
  let width: Int
  let height: Int
  var parts: [[Double]]

  init(width: Int, height: Int, _ part: (Int, Int) -> [Double] = { _, _ in [0, 0, 0, 0] }) {
    (self.width, self.height) = (width, height)
    parts = (0..<width * height).map { part($0 % width, $0 / width) }
  }

  init(_ image: CGImage) {
    self.init(bytes: Raster.bytes(image), width: image.width, height: image.height)
  }

  init(bytes: [UInt8], width: Int, height: Int) {
    self.init(width: width, height: height) { x, y in
      (0..<4).map { Double(bytes[(y * width + x) * 4 + $0]) / 255 }
    }
  }

  static func bytes(_ image: CGImage) -> [UInt8] {
    var bytes = [UInt8](repeating: 0, count: image.width * image.height * 4)
    let onto = CGContext(
      data: &bytes, width: image.width, height: image.height, bitsPerComponent: 8,
      bytesPerRow: image.width * 4, space: sRGB,
      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    onto.setBlendMode(.copy)
    onto.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
    return bytes
  }

  var image: CGImage {
    let bytes = parts.flatMap { $0.map { UInt8((min(max($0, 0), 1) * 255).rounded()) } }
    return CGImage(
      width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: width * 4,
      space: sRGB, bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
      provider: CGDataProvider(data: Data(bytes) as CFData)!, decode: nil,
      shouldInterpolate: false, intent: .defaultIntent)!
  }

  func at(_ x: Int, _ y: Int) -> [Double] {
    x >= 0 && y >= 0 && x < width && y < height ? parts[y * width + x] : [0, 0, 0, 0]
  }

  func blurred(_ deviation: Double) -> Raster {
    guard deviation > 0 else { return self }
    let reach = Int((deviation * 4).rounded(.up))
    let weights = (-reach...reach).map { exp(-Double($0 * $0) / (2 * deviation * deviation)) }
    let sum = weights.reduce(0, +)
    func along(_ from: Raster, _ dx: Int, _ dy: Int) -> Raster {
      Raster(width: width, height: height) { x, y in
        var out = [0.0, 0, 0, 0]
        for step in -reach...reach {
          let part = from.at(x + dx * step, y + dy * step)
          for channel in 0..<4 { out[channel] += part[channel] * weights[step + reach] / sum }
        }
        return out
      }
    }
    return along(along(self, 1, 0), 0, 1)
  }
}

/// `top` over `bottom`, both premultiplied.
func over(_ top: [Double], _ bottom: [Double]) -> [Double] {
  (0..<4).map { top[$0] + bottom[$0] * (1 - top[3]) }
}

func matrixed(_ raster: Raster, _ values: [Double]) -> Raster {
  Raster(width: raster.width, height: raster.height) { x, y in
    let part = raster.at(x, y)
    let plain = part[3] > 0 ? part.prefix(3).map { $0 / part[3] } + [part[3]] : [0, 0, 0, 0]
    let out = (0..<4).map { row in
      let sum = (0..<4).reduce(values[row * 5 + 4]) { $0 + values[row * 5 + $1] * plain[$1] }
      return min(max(sum, 0), 1)
    }
    return out.prefix(3).map { $0 * out[3] } + [out[3]]
  }
}

func shadowed(_ raster: Raster, _ filter: Fields) -> Raster {
  let color = parts(filter["color"] as! String)
  let (dx, dy) = (Int(number(filter, "dx")), Int(number(filter, "dy")))
  let soft = raster.blurred(number(filter, "stdDeviation"))
  return Raster(width: raster.width, height: raster.height) { x, y in
    let alpha = soft.at(x - dx, y - dy)[3] * color[3]
    return over(raster.at(x, y), color.prefix(3).map { $0 * alpha } + [alpha])
  }
}

func filtered(_ raster: Raster, _ filter: Fields) -> Raster {
  switch filter["kind"] as? String {
  case "blur": return raster.blurred(number(filter, "stdDeviationX"))
  case "colorMatrix": return matrixed(raster, (filter["values"] as! [NSNumber]).map(\.doubleValue))
  case "shadow": return shadowed(raster, filter)
  case let kind: failed("the filter \(kind ?? "without a name")")
  }
}

/// The color of a gradient at a point of its own space.
func shade(_ source: Fields, _ kind: String) -> (CGPoint) -> [Double] {
  let stops = (source["stops"] as! [Fields]).map {
    (offset: Double(number($0, "offset")), color: parts($0["color"] as! String))
  }
  func color(_ at: Double) -> [Double] {
    guard let next = stops.firstIndex(where: { $0.offset > at }) else { return stops.last!.color }
    if next == 0 { return stops[0].color }
    let (from, to) = (stops[next - 1], stops[next])
    let share = (at - from.offset) / (to.offset - from.offset)
    return (0..<4).map { from.color[$0] + (to.color[$0] - from.color[$0]) * share }
  }
  func spread(_ at: Double) -> Double {
    switch source["spread"] as? String {
    case "repeat": return at - at.rounded(.down)
    case "reflect": return 1 - abs(1 - (at - 2 * (at / 2).rounded(.down)))
    default: return min(max(at, 0), 1)
    }
  }
  func value(_ name: String) -> Double { Double(number(source, name)) }
  switch kind {
  case "linearGradient":
    let (x, y) = (value("x0"), value("y0"))
    let (dx, dy) = (value("x1") - x, value("y1") - y)
    return { color(spread(((Double($0.x) - x) * dx + (Double($0.y) - y) * dy) / (dx * dx + dy * dy))) }
  case "radialGradient":
    let (x, y, first, last) = (value("x0"), value("y0"), value("r0"), value("r1"))
    return { color(spread((hypot(Double($0.x) - x, Double($0.y) - y) - first) / (last - first))) }
  case "conicGradient":
    let (x, y, angle) = (value("x"), value("y"), value("angle"))
    return {
      let turn = (atan2(Double($0.y) - y, Double($0.x) - x) - angle) / (2 * .pi)
      return color(turn - turn.rounded(.down))
    }
  default: failed("the paint \(kind)")
  }
}

func path(_ value: Any?) -> CGPath {
  let path = CGMutablePath()
  for one in (value as! Fields)["segments"] as! [Fields] {
    func point(_ x: String = "x", _ y: String = "y") -> CGPoint {
      CGPoint(x: number(one, x), y: number(one, y))
    }
    switch one["kind"] as? String {
    case "move": path.move(to: point())
    case "line": path.addLine(to: point())
    case "quad": path.addQuadCurve(to: point(), control: point("x1", "y1"))
    case "cubic": path.addCurve(to: point(), control1: point("x1", "y1"), control2: point("x2", "y2"))
    case "close": path.closeSubpath()
    case "arc":
      let place = CGAffineTransform(translationX: number(one, "cx"), y: number(one, "cy"))
        .rotated(by: number(one, "rotation")).scaledBy(x: number(one, "rx"), y: number(one, "ry"))
      path.addArc(
        center: .zero, radius: 1, startAngle: number(one, "start"), endAngle: number(one, "end"),
        clockwise: one["counterclockwise"] as! Bool, transform: place)
    case let kind: failed("the segment \(kind ?? "without a name")")
    }
  }
  return path
}

func blend(_ name: Any?) -> CGBlendMode {
  let modes: [String: CGBlendMode] = [
    "source-over": .normal, "multiply": .multiply, "screen": .screen, "copy": .copy,
    "source-in": .sourceIn, "source-out": .sourceOut, "destination-in": .destinationIn,
    "destination-out": .destinationOut, "destination-atop": .destinationAtop,
    "destination-over": .destinationOver, "lighter": .plusLighter,
  ]
  guard let mode = modes[name as? String ?? ""] else { failed("the blend \(name ?? "unnamed")") }
  return mode
}

/// One bitmap whose space is the drawing's: from the top left, y down.
final class Sheet {
  let context: CGContext
  let base: CGAffineTransform
  init(width: Int, height: Int) {
    context = CGContext(
      data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
      space: sRGB, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    base = CGAffineTransform(a: 1, b: 0, c: 0, d: -1, tx: 0, ty: CGFloat(height))
    context.concatenate(base)
  }
  func set(_ matrix: CGAffineTransform) {
    context.concatenate(context.ctm.inverted())
    context.concatenate(matrix.concatenating(base))
  }
  var transform: CGAffineTransform { context.ctm.concatenating(base.inverted()) }
}

struct Replay {
  let width: Int
  let height: Int
  var sheets: [(sheet: Sheet, layer: Fields)]

  init(width: Int, height: Int) {
    (self.width, self.height) = (width, height)
    sheets = [(Sheet(width: width, height: height), [:])]
  }
  var sheet: Sheet { sheets.last!.sheet }

  mutating func draw(_ commands: [Fields]) -> CGImage {
    for command in commands { run(command) }
    return sheets[0].sheet.context.makeImage()!
  }

  func matrix(_ command: Fields) -> CGAffineTransform {
    let v = (command["matrix"] as! [NSNumber]).map { CGFloat($0.doubleValue) }
    return CGAffineTransform(a: v[0], b: v[1], c: v[2], d: v[3], tx: v[4], ty: v[5])
  }

  mutating func run(_ command: Fields) {
    let context = sheet.context
    let rule: CGPathFillRule = command["fillRule"] as? String == "evenodd" ? .evenOdd : .winding
    switch command["op"] as? String {
    case "save": context.saveGState()
    case "restore": context.restoreGState()
    case "transform": context.concatenate(matrix(command))
    case "setTransform": sheet.set(matrix(command))
    case "clip":
      context.addPath(path(command["path"]))
      context.clip(using: rule)
    case "fill": paint(command["paint"] as! Fields, path(command["path"]), rule)
    case "stroke": stroke(command)
    case "beginLayer":
      let inner = Sheet(width: width, height: height)
      inner.set(sheet.transform)
      sheets.append((inner, command))
    case "endLayer": endLayer()
    case let op: failed("the command \(op ?? "without a name")")
    }
  }

  func paint(_ paint: Fields, _ path: CGPath, _ rule: CGPathFillRule) {
    let context = sheet.context
    context.saveGState()
    defer { context.restoreGState() }
    context.setShouldAntialias(paint["antialias"] as? Bool ?? true)
    context.setBlendMode(blend(paint["blend"]))
    context.setAlpha(number(paint, "opacity"))
    let source = paint["source"] as! Fields
    let kind = source["kind"] as! String
    if kind == "color" {
      let color = parts(source["color"] as! String).map { CGFloat($0) }
      context.setFillColor(CGColor(colorSpace: sRGB, components: color)!)
      context.addPath(path)
      context.fillPath(using: rule)
      return
    }
    context.addPath(path)
    context.clip(using: rule)
    let (inverse, shade) = (sheet.transform.inverted(), shade(source, kind))
    let picture = Raster(width: width, height: height) { x, y in
      let color = shade(CGPoint(x: CGFloat(x) + 0.5, y: CGFloat(y) + 0.5).applying(inverse))
      return color.prefix(3).map { $0 * color[3] } + [color[3]]
    }
    put(picture.image)
  }

  /// A picture of the whole drawing onto the sheet, pixel on pixel.
  func put(_ image: CGImage) {
    sheet.context.concatenate(sheet.context.ctm.inverted())
    sheet.context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
  }

  func stroke(_ command: Fields) {
    let stroke = command["stroke"] as! Fields
    let caps: [String: CGLineCap] = ["butt": .butt, "round": .round, "square": .square]
    let joins: [String: CGLineJoin] = ["miter": .miter, "round": .round, "bevel": .bevel]
    var line = path(command["path"])
    if let dash = stroke["dash"] as? [NSNumber], !dash.isEmpty {
      let phase = (stroke["dashOffset"] as? NSNumber)?.doubleValue ?? 0
      line = line.copy(dashingWithPhase: phase, lengths: dash.map { CGFloat($0.doubleValue) })
    }
    let outline = line.copy(
      strokingWithWidth: number(stroke, "width"), lineCap: caps[stroke["cap"] as! String]!,
      lineJoin: joins[stroke["join"] as! String]!, miterLimit: number(stroke, "miterLimit"))
    paint(command["paint"] as! Fields, outline, .winding)
  }

  mutating func endLayer() {
    let (inner, layer) = sheets.removeLast()
    var raster = Raster(inner.context.makeImage()!)
    for filter in layer["filters"] as? [Fields] ?? [] { raster = filtered(raster, filter) }
    sheet.context.saveGState()
    sheet.context.setBlendMode(blend(layer["blend"]))
    sheet.context.setAlpha(number(layer, "opacity"))
    put(raster.image)
    sheet.context.restoreGState()
  }
}

/// How far two pictures are apart: the largest difference of a channel, how many pixels differ
/// by more than 2 of 255, and the sum of all parts of each.
func distance(_ one: CGImage, _ other: CGImage) -> Fields {
  let (first, second) = (Raster.bytes(one), Raster.bytes(other))
  precondition(first.count == second.count, "the pictures have different sizes")
  let apart = zip(first, second).map { abs(Int($0) - Int($1)) }
  let pixels = stride(from: 0, to: apart.count, by: 4).filter { apart[$0..<$0 + 4].max()! > 2 }
  func ink(_ bytes: [UInt8]) -> Int { bytes.reduce(0) { $0 + Int($1) } }
  return ["most": apart.max()!, "pixels": pixels.count, "ink": [ink(first), ink(second)]]
}

/// Lays the pictures of a host beside the commands named in the file of the first argument,
/// and writes how far each is apart. Every case is one that the host draws, and the reverse.
func compare(_ system: String, _ pictures: [String: CGImage]) throws {
  let arguments = CommandLine.arguments
  let data = try Data(contentsOf: URL(fileURLWithPath: arguments[1]))
  let given = try JSONSerialization.jsonObject(with: data) as! [String: Fields]
  precondition(Set(given.keys) == Set(pictures.keys), "the cases are not those of the host")
  let apart = given.map { name, drawing in
    let (width, height) = (Int(number(drawing, "width")), Int(number(drawing, "height")))
    var replay = Replay(width: width, height: height)
    let drawn = replay.draw(drawing["commands"] as! [Fields])
    return (name, distance(pictures[name]!, drawn))
  }
  let out: Fields = ["system": system, "cases": Dictionary(uniqueKeysWithValues: apart)]
  FileHandle.standardOutput.write(try JSONSerialization.data(withJSONObject: out, options: .sortedKeys))
}
