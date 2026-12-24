// The UIKit reference host. Under Mac Catalyst with the iPad idiom it draws every view of
// `Cases.swift` offscreen in light and dark, active and inactive, and writes the pictures
// and what UIKit answers about each one. It runs as a background-only app: no window is
// attached to a scene, nothing takes focus, and it asks for no permission.
//
//   uikit-host.app/Contents/MacOS/uikit-host OUTPUT [--scales 1,2] [--only a,b] [--tint #RRGGBB]
import UIKit

let arguments = Array(CommandLine.arguments.dropFirst())
let scales: [CGFloat] = {
  guard let index = arguments.firstIndex(of: "--scales"), index + 1 < arguments.count else {
    return [1, 2]
  }
  return arguments[index + 1].split(separator: ",").compactMap { Double($0) }.map { CGFloat($0) }
}()

/// The host draws the cases whose name has one of these, to try a change; all without `--only`.
let only: [String] = {
  guard let index = arguments.firstIndex(of: "--only"), index + 1 < arguments.count else { return [] }
  return arguments[index + 1].split(separator: ",").map(String.init)
}()

/// The color of an app that tints everything: `--tint #2e7d32` gives it to the window of each case
/// (`UIView.tintColor`) and to the SwiftUI views in it (`View.tint(_:)`).
appTint = {
  guard let index = arguments.firstIndex(of: "--tint"), index + 1 < arguments.count else { return nil }
  guard let value = UInt32(arguments[index + 1].dropFirst(), radix: 16) else { return nil }
  let part = { (shift: UInt32) in CGFloat((value >> shift) & 255) / 255 }
  return CGColor(srgbRed: part(16), green: part(8), blue: part(0), alpha: 1)
}()

func build(_ spec: Spec, size: UIButton.Configuration.Size?, states: [String]) -> UIView? {
  let view = spec.make()
  if let size, let button = view as? UIButton { button.configuration?.buttonSize = size }
  for state in states where !apply(state, to: view) { return nil }
  return view
}

func frameSize(_ view: UIView, _ spec: Spec) -> CGSize {
  let fitting = view.systemLayoutSizeFitting(UIView.layoutFittingCompressedSize)
  guard let frame = spec.frame else {
    return view.frame.size == .zero ? fitting : view.frame.size
  }
  return CGSize(width: frame.width, height: frame.height > 0 ? frame.height : fitting.height)
}

func record(_ spec: Spec, size: UIButton.Configuration.Size?, states: [String], into folder: URL)
  throws -> Facts?
{
  let name = ([spec.name] + [size.map(sizeName)].compactMap { $0 } + states).joined(separator: "-")
  var facts: Facts = ["kind": spec.kind, "source": spec.source, "states": states]
  facts["variant"] = spec.variant
  facts["size"] = size.map(sizeName) ?? spec.size
  var scenes: Facts = [:]
  for scene in Scene.all {
    drawnScene = scene
    guard let view = build(spec, size: size, states: states) else { return nil }
    let window = host(view, in: scene) { frameSize($0, spec) }
    if spec.moves > 0 { RunLoop.main.run(until: .now + spec.moves) }
    if scenes.isEmpty {
      facts["geometry"] = geometry(view)
      facts["parts"] = spec.slots.isEmpty ? parts(view) : parts(view).merging(contentFacts(view)) { $1 }
      // The content of a case says each text of the control.
      facts["texts"] = spec.slots["content"] == nil ? texts(view) : [:]
      facts["numbers"] = numbers(view).merging(spec.numbers) { _, given in given }
      if !spec.slots.isEmpty { facts["slots"] = spec.slots }
      // Named with its type: without it a value that is not there would be kept as `null`.
      let said: [String: Any?] = ["inset": spec.inset.map(number), "accentColor": spec.accent, "background": spec.background, "fontSize": spec.fontSize, "lineHeight": spec.lineHeight]
      let given: Facts = said.compactMapValues { $0 }
      if !given.isEmpty { facts["given"] = given }
    }
    var drawn: Facts = [:]
    for scale in scales {
      let image = picture(of: window, scale: scale)
      try image.pngData()!.write(
        to: folder.appendingPathComponent("\(name)-\(scene.name)@\(Int(scale))x.png"))
      if scale == scales.max() {
        let pixels = Pixels(image)
        drawn["ink"] = inkBox(pixels)
        drawn["measured"] = measure(spec.probes(view), in: pixels)
      }
    }
    window.isHidden = true
    scenes[scene.name] = drawn
  }
  facts["scenes"] = scenes
  return ["id": name, "facts": facts]
}

final class Delegate: UIResponder, UIApplicationDelegate {
  func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil
  ) -> Bool {
    do {
      try run()
      exit(0)
    } catch {
      FileHandle.standardError.write("\(error)\n".data(using: .utf8)!)
      exit(1)
    }
  }

  /// The first pictures of a process keep the active tint in a dark inactive window; after one
  /// control was drawn in every scene, each control has the colors of its own scene.
  func warmUp() {
    for scene in Scene.all {
      let window = host(UISwitch(), in: scene) { $0.intrinsicContentSize }
      _ = picture(of: window, scale: 1)
      window.isHidden = true
    }
  }

  func run() throws {
    guard let first = arguments.first else { throw HostError("usage: uikit-host OUTPUT") }
    let output = URL(fileURLWithPath: first)
    let pictures = output.appendingPathComponent("pictures")
    try FileManager.default.createDirectory(at: pictures, withIntermediateDirectories: true)
    warmUp()
    var cases: Facts = [:]
    for spec in specs where only.isEmpty || only.contains(where: spec.name.contains) {
      for size in spec.sizes.isEmpty ? [nil] : spec.sizes.map(Optional.some) {
        for states in spec.states {
          if let found = try record(spec, size: size, states: states, into: pictures) {
            cases[found["id"] as! String] = found["facts"]
          }
        }
      }
    }
    let info = ProcessInfo.processInfo
    let document: Facts = [
      "system": ["os": info.operatingSystemVersionString, "scales": scales.map { Double($0) },
                 "idiom": UIDevice.current.userInterfaceIdiom == .pad ? "pad" : "other",
                 "catalyst": info.isMacCatalystApp],
      "colors": colors(), "cases": cases,
    ]
    let data = try JSONSerialization.data(
      withJSONObject: document, options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes])
    try data.write(to: output.appendingPathComponent("facts.json"))
    print("\(cases.count) cases")
  }
}

UIApplicationMain(CommandLine.argc, CommandLine.unsafeArgv, nil, NSStringFromClass(Delegate.self))
