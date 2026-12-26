// A windowless SwiftUI reference for the model's four corner shapes.
// swiftc -parse-as-library -target arm64-apple-macos26.0 scripts/platforms/swiftui-corners.swift -o corners
// ./corners target/swiftui-corners
import AppKit
import SwiftUI

typealias Facts = [String: Any]

enum Curve: String, CaseIterable {
  case continuous, circular, implicit

  var style: RoundedCornerStyle { self == .circular ? .circular : .continuous }
}

struct Sample {
  let name: String
  let width, height: CGFloat
  // Clockwise from the top left. A single value uses RoundedRectangle.
  let radii: [CGFloat]

  @ViewBuilder func clipped(_ curve: Curve) -> some View {
    let content = Color.clear.frame(width: width, height: height).background(Color.black)
    if radii.count == 1 {
      if curve == .implicit {
        content.clipShape(RoundedRectangle(cornerRadius: radii[0]))
      } else {
        content.clipShape(RoundedRectangle(cornerRadius: radii[0], style: curve.style))
      }
    } else {
      content.clipShape(UnevenRoundedRectangle(
        topLeadingRadius: radii[0], bottomLeadingRadius: radii[3],
        bottomTrailingRadius: radii[2], topTrailingRadius: radii[1], style: curve.style))
    }
  }

  // Record constructor arguments, not path points or any paint from the capture.
  func facts(_ curve: Curve) -> Facts {
    func dp(_ n: CGFloat) -> Facts { ["value": n, "unit": "dp"] }
    var args: Facts = [:]
    let api: String
    if radii.count == 1 {
      api = "RoundedRectangle.init(cornerRadius:style:)"
      args["cornerRadius"] = dp(radii[0])
    } else {
      api = "UnevenRoundedRectangle.init(topLeadingRadius:bottomLeadingRadius:bottomTrailingRadius:topTrailingRadius:style:)"
      for (index, key) in ["topLeading", "topTrailing", "bottomTrailing", "bottomLeading"].enumerated() {
        args[key + "Radius"] = dp(radii[index])
      }
    }
    if curve != .implicit { args["style"] = ["value": curve.rawValue] }
    let shape: Facts = ["api": "SwiftUICore." + api, "args": args]
    let inputs: [Facts] = [
      ["path": "SwiftUICore.View.frame(width:height:alignment:)", "value": ["width": dp(width), "height": dp(height)]],
      ["path": "SwiftUICore.View.background(_:ignoresSafeAreaEdges:)", "value": ["style": ["value": [0, 0, 0, 255]]]],
      ["path": "SwiftUICore.View.clipShape(_:style:)", "value": ["shape": ["value": shape]]],
    ]
    return ["kind": "swiftui-corner", "source": "SwiftUI.View.clipShape", "scenes": ["light": [:] as Facts],
            "geometry": ["frame": ["width": width, "height": height]],
            "tree": ["tag": "div", "facts": inputs] as Facts]
  }

  @MainActor func capture(_ curve: Curve, scale: Int, file: URL) throws {
    let view = clipped(curve).padding(20).background(Color.white).environment(\.layoutDirection, .leftToRight)
    let renderer = ImageRenderer(content: view)
    renderer.scale = CGFloat(scale)
    guard let image = renderer.cgImage,
          image.width == Int(width + 40) * scale, image.height == Int(height + 40) * scale,
          let png = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])
    else { throw CocoaError(.fileWriteUnknown) }
    try png.write(to: file)
  }
}

@main struct CornerHost {
  @MainActor static func main() throws {
    guard CommandLine.arguments.count == 2 else { throw CocoaError(.fileNoSuchFile) }
    let folder = URL(fileURLWithPath: CommandLine.arguments[1])
    let pictures = folder.appendingPathComponent("pictures")
    try FileManager.default.createDirectory(at: pictures, withIntermediateDirectories: true)
    let samples = [
      Sample(name: "mobile", width: 350, height: 804, radii: [110]),
      Sample(name: "desktop", width: 1400, height: 880, radii: [240]),
      Sample(name: "uneven", width: 840, height: 680, radii: [232, 176, 136, 200]),
      // Radii fit on every side but their full continuous curves do not.
      Sample(name: "constrained", width: 380, height: 336, radii: [170, 130, 116, 152]),
    ]
    var cases: Facts = [:]
    for sample in samples {
      for curve in Curve.allCases where curve != .implicit || sample.radii.count == 1 {
        let id = sample.name + "-" + curve.rawValue
        cases[id] = sample.facts(curve)
        for scale in [1, 2] {
          try sample.capture(curve, scale: scale, file: pictures.appendingPathComponent("\(id)-light@\(scale)x.png"))
        }
      }
    }
    let source = "SwiftUI ImageRenderer, scripts/platforms/swiftui-corners.swift, macOS " + ProcessInfo.processInfo.operatingSystemVersionString
    let measured: Facts = ["source": source, "colors": ["window": ["light": "#ffffff"]], "cases": cases]
    try JSONSerialization.data(withJSONObject: measured, options: [.sortedKeys])
      .write(to: folder.appendingPathComponent("measured.v1.json"))
  }
}
