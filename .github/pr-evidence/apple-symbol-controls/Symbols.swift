import ImageIO
import SwiftUI
// Offscreen SwiftUI environment controls in a Mac Catalyst process. No UIApplication.
import UIKit

typealias Record = [String: Any]
let folder = URL(fileURLWithPath: CommandLine.arguments[1])
let inks = [[184, 56, 113, 255], [62, 143, 206, 255]]
func fact(_ method: String, _ value: Any) -> Record {
  ["platform": "iOS", "path": "SwiftUICore." + method + "(_:)", "value": value]
}
enum Series: String, CaseIterable {
  case scale, geometric, thermometer, dial, button, variant, flat, draw, color, template, control,
    value
  var names: [String] {
    switch self {
    case .scale: ["star.fill", "heart.fill"]
    case .geometric: ["square.fill", "circle.fill"]
    case .thermometer, .dial: ["thermometer.high", "thermometer.medium"]
    case .button: ["Button", "Done"]
    case .variant: ["plus", "minus"]
    case .flat: ["circle.fill", "square.fill"]
    case .draw: ["thermometer.high", "pencil"]
    case .color, .value: ["wifi", "speaker.wave.3.fill"]
    case .template: ["externaldrive.fill.badge.plus", "folder.fill.badge.plus"]
    case .control: ["star", "heart"]
    }
  }
  var cases: [String] {
    switch self {
    case .scale, .geometric: ["off", "medium", "small"]
    case .variant: ["off", "none", "rectangle"]
    case .flat: ["off", "flat", "reset"]
    case .draw, .thermometer: ["off", "draw", "reset"]
    case .color, .dial: ["off", "color", "reset"]
    case .template: ["off", "template", "original"]
    case .control, .button: ["off", "regular", "extraLarge"]
    case .value: ["off", "nil", "some"]
    }
  }
  var parent: String? {
    switch self {
    case .scale, .geometric: "large"
    case .variant: "circle"
    case .flat: "gradient"
    case .draw, .thermometer: "color"
    case .color, .dial: "draw"
    case .control, .button: "mini"
    case .template, .value: nil
    }
  }
  @MainActor
  func applying(_ setting: String?, to source: AnyView, record: inout [Record]) -> AnyView {
    guard let v = setting, v != "off" else { return source }
    let arg: Any = v == "reset" ? NSNull() as Any : v as Any
    switch self {
    case .scale, .geometric:
      record.append(fact("View.imageScale", v))
      return AnyView(source.imageScale(v == "medium" ? .medium : v == "large" ? .large : .small))
    case .variant:
      record.append(fact("View.symbolVariant", [v]))
      return AnyView(
        source.symbolVariant(v == "circle" ? .circle : v == "rectangle" ? .rectangle : .none))
    case .flat:
      record.append(fact("View.symbolColorRenderingMode", arg))
      return AnyView(
        source.symbolColorRenderingMode(v == "reset" ? nil : v == "flat" ? .flat : .gradient))
    case .draw, .color, .dial, .thermometer:
      record.append(fact("View.symbolVariableValueMode", arg))
      return AnyView(
        source.symbolVariableValueMode(v == "reset" ? nil : v == "draw" ? .draw : .color))
    case .control, .button:
      record.append(fact("View.controlSize", v))
      return AnyView(
        source.controlSize(v == "mini" ? .mini : v == "regular" ? .regular : .extraLarge))
    case .template, .value: return source
    }
  }
}

@MainActor
func capture(_ series: Series, _ variant: String, _ i: Int, _ canvas: CGSize, _ scale: Int) throws
  -> Record
{
  let name = series.names[i]
  let ink = inks[i]
  let size: CGFloat = 100
  let color = Color(
    .sRGB, red: Double(ink[0]) / 255, green: Double(ink[1]) / 255, blue: Double(ink[2]) / 255)
  var parent: [Record] = []
  var child = [
    fact("View.font", ["size": ["value": size, "unit": "dp"]]), fact("View.foregroundColor", ink),
  ]
  let value: Double? =
    [.draw, .color, .dial, .thermometer].contains(series) || variant == "some" ? 0.4 : nil
  var image =
    value != nil || variant == "nil"
    ? Image(systemName: name, variableValue: value) : Image(systemName: name)
  if series == .template && variant != "off" {
    image = image.renderingMode(variant == "template" ? .template : .original)
    child.append(fact("Image.renderingMode", variant))
  }
  let inner: AnyView
  if series == .button {
    child = []
    inner = AnyView(Button(name) {}.buttonStyle(.bordered))
  } else {
    inner = AnyView(
      image.frame(width: 240, height: 200).font(.system(size: size)).foregroundColor(color))
  }
  let modified = series.applying(variant, to: inner, record: &child)
  let outer = AnyView(
    modified.frame(width: canvas.width, height: canvas.height, alignment: .center))
  let content = series.applying(series.parent, to: outer, record: &parent).background(Color.white)
    .environment(\.colorScheme, .light)
  let renderer = ImageRenderer(content: content)
  renderer.scale = CGFloat(scale)
  let w = Int(canvas.width)
  let h = Int(canvas.height)
  let id = "\(series.rawValue)-\(w)-\(scale)-\(i)-\(variant)"
  guard let cg = renderer.cgImage else { fatalError(id) }
  precondition(cg.width == w * scale && cg.height == h * scale)
  let ctx = CGContext(
    data: nil, width: cg.width, height: cg.height, bitsPerComponent: 8, bytesPerRow: cg.width * 4,
    space: CGColorSpace(name: CGColorSpace.sRGB)!,
    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  ctx.draw(cg, in: CGRect(x: 0, y: 0, width: cg.width, height: cg.height))
  let dest = CGImageDestinationCreateWithURL(
    folder.appendingPathComponent(id + "-sdk.png") as CFURL, "public.png" as CFString, 1, nil)!
  CGImageDestinationAddImage(dest, ctx.makeImage()!, nil)
  precondition(CGImageDestinationFinalize(dest))
  var facts: Record = ["name": name, "width": 240, "height": 200, "parent": parent, "child": child]
  if series == .button { facts = ["text": name, "parent": parent, "child": child] }
  if let value { facts["value"] = value }
  if variant == "nil" { facts["value"] = NSNull() }
  return [
    "id": id, "series": series.rawValue, "index": i, "variant": variant, "width": w, "height": h,
    "scale": scale, "facts": facts,
  ]
}
try MainActor.assumeIsolated {
  precondition(ProcessInfo.processInfo.isMacCatalystApp)
  let dims = CommandLine.arguments.dropFirst(2).map { Int($0)! }
  let canvas = CGSize(width: dims[0], height: dims[1])
  var rows: [Record] = []
  for series in Series.allCases {
    for i in 0...1 {
      for variant in series.cases {
        try autoreleasepool { rows.append(try capture(series, variant, i, canvas, dims[2])) }
      }
    }
  }
  try JSONSerialization.data(withJSONObject: rows, options: [.sortedKeys]).write(
    to: folder.appendingPathComponent("facts.json"))
}
