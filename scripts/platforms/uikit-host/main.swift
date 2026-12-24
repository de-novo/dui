// The UIKit reference host. Under Mac Catalyst with the iPad idiom it draws every view of
// `Cases.swift` offscreen in light and dark, active and inactive, and writes the pictures
// and what UIKit answers about each one. It runs as a background-only app: no window is
// attached to a scene, nothing takes focus, and it asks for no permission.
//
// Built for an iPhone it runs in the bare runtime of a simulator that is not started.
//
//   uikit-host.app/Contents/MacOS/uikit-host --list
//   uikit-host.app/Contents/MacOS/uikit-host OUTPUT [--scales 1,2] [--only a,b | --cases a,b] [--tint #RRGGBB]
import UIKit

#if targetEnvironment(simulator)
standsAlone = true
takeScreenOfPhone()
#endif

let arguments = Array(CommandLine.arguments.dropFirst())
let scales: [CGFloat] = {
  guard let index = arguments.firstIndex(of: "--scales"), index + 1 < arguments.count else {
    return [1, 2]
  }
  return arguments[index + 1].split(separator: ",").compactMap { Double($0) }.map { CGFloat($0) }
}()

private func names(after option: String) -> [String] {
  guard let index = arguments.firstIndex(of: option), index + 1 < arguments.count else { return [] }
  return arguments[index + 1].split(separator: ",").map(String.init)
}

/// The host draws the cases whose name has one of these, to try a change; all without `--only`.
/// `--cases` gives whole names.
let (only, whole) = (names(after: "--only"), names(after: "--cases"))

private func isWanted(_ spec: Spec) -> Bool {
  whole.isEmpty ? only.isEmpty || only.contains(where: spec.name.contains) : whole.contains(spec.name)
}

/// Says which case comes next. Alone, some views stop the process and others wait for ever: the
/// script that started it then knows the case, and goes on without it.
private func announce(_ spec: Spec) {
  guard standsAlone else { return }
  FileHandle.standardError.write("case \(spec.name)\n".data(using: .utf8)!)
  alarm(30)
}

/// The color of an app that tints everything: `--tint #2e7d32` gives it to the window of each case
/// (`UIView.tintColor`) and to the SwiftUI views in it (`View.tint(_:)`).
appTint = {
  guard let index = arguments.firstIndex(of: "--tint"), index + 1 < arguments.count else { return nil }
  guard let value = UInt32(arguments[index + 1].dropFirst(), radix: 16) else { return nil }
  let part = { (shift: UInt32) in CGFloat((value >> shift) & 255) / 255 }
  return CGColor(srgbRed: part(16), green: part(8), blue: part(0), alpha: 1)
}()

func build(_ spec: Spec, size: UIButton.Configuration.Size?, states: [String]) -> UIView? {
  fits = [:]
  let view = spec.make()
  if let size, let button = view as? UIButton { button.configuration?.buttonSize = size }
  for state in states where !apply(state, to: view) { return nil }
  return view
}

func frameSize(_ view: UIView, _ spec: Spec) -> CGSize {
  if spec.frame == nil, let fit = fits[ObjectIdentifier(view)] { return fit() }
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
    finish()
  }

  /// Runs, and ends the process.
  func finish() -> Never {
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

  /// Adds the facts of one case to `cases.jsonl`: what is measured before a view stops the
  /// process stays.
  private func note(_ found: Facts, in output: URL) throws {
    let line = try JSONSerialization.data(withJSONObject: found, options: [.sortedKeys, .withoutEscapingSlashes])
    let file = output.appendingPathComponent("cases.jsonl")
    if !FileManager.default.fileExists(atPath: file.path) { try Data().write(to: file) }
    let handle = try FileHandle(forWritingTo: file)
    try handle.seekToEnd()
    try handle.write(contentsOf: line + Data("\n".utf8))
    try handle.close()
  }

  func run() throws {
    if arguments == ["--list"] { return print(specs.map(\.name).joined(separator: "\n")) }
    guard let first = arguments.first else { throw HostError("usage: uikit-host OUTPUT") }
    let output = URL(fileURLWithPath: first)
    let pictures = output.appendingPathComponent("pictures")
    try FileManager.default.createDirectory(at: pictures, withIntermediateDirectories: true)
    warmUp()
    var cases: Facts = [:]
    for spec in specs where isWanted(spec) {
      announce(spec)
      for size in spec.sizes.isEmpty ? [nil] : spec.sizes.map(Optional.some) {
        for states in spec.states {
          if let found = try record(spec, size: size, states: states, into: pictures) {
            cases[found["id"] as! String] = found["facts"]
            if standsAlone { try note(found.merging(["name": spec.name]) { $1 }, in: output) }
          }
        }
      }
    }
    let info = ProcessInfo.processInfo
    let document: Facts = [
      "system": ["os": info.operatingSystemVersionString, "scales": scales.map { Double($0) },
                 "idiom": standsAlone ? "phone" : UIDevice.current.userInterfaceIdiom == .pad ? "pad" : "other",
                 "catalyst": info.isMacCatalystApp],
      "colors": colors(), "cases": cases,
    ]
    let data = try JSONSerialization.data(
      withJSONObject: document, options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes])
    try data.write(to: output.appendingPathComponent("facts.json"))
    print("\(cases.count) cases")
  }
}

if standsAlone { Delegate().finish() }
UIApplicationMain(CommandLine.argc, CommandLine.unsafeArgv, nil, NSStringFromClass(Delegate.self))
