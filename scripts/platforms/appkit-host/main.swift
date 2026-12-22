// The AppKit reference host. It draws every standard control of `Cases.swift` offscreen in
// light and dark, in an active and an inactive window, and writes the pictures and what
// AppKit answers about each one.
//
//   appkit-host OUTPUT [--scales 1,2]
//
// OUTPUT/facts.json holds the numbers, OUTPUT/pictures the PNG files. It uses public API
// only, opens no visible window, takes no focus and asks for no permission.
import AppKit

final class Host: NSApplication {}
let app = Host.shared
app.setActivationPolicy(.prohibited)

let arguments = Array(CommandLine.arguments.dropFirst())
guard let output = arguments.first.map({ URL(fileURLWithPath: $0) }) else {
  FileHandle.standardError.write("usage: appkit-host OUTPUT [--scales 1,2]\n".data(using: .utf8)!)
  exit(2)
}
let scales: [CGFloat] = {
  guard let index = arguments.firstIndex(of: "--scales"), index + 1 < arguments.count else {
    return [1, 2]
  }
  return arguments[index + 1].split(separator: ",").compactMap { Double($0) }.map { CGFloat($0) }
}()
let pictures = output.appendingPathComponent("pictures")
try FileManager.default.createDirectory(at: pictures, withIntermediateDirectories: true)

/// Makes the control in its size and states, laid out. Nil when a state does not apply.
func build(_ spec: Spec, size: NSControl.ControlSize?, states: [String], scene: Scene) -> NSView? {
  let view = spec.make()
  if let size { resize(view, to: size) }
  for state in states where !apply(state, to: view) { return nil }
  if let row = view as? NSTableRowView { row.isEmphasized = scene.active }
  if let control = view as? NSControl { control.sizeToFit() }
  if let width = spec.width { view.setFrameSize(NSSize(width: width, height: view.frame.height)) }
  return view
}

func caseName(_ spec: Spec, size: NSControl.ControlSize?, states: [String]) -> String {
  ([spec.name] + [size.map(controlSizeName)].compactMap { $0 } + states).joined(separator: "-")
}

/// One control in one size and set of states, in every scene.
func record(_ spec: Spec, size: NSControl.ControlSize?, states: [String]) throws -> Facts? {
  let name = caseName(spec, size: size, states: states)
  var facts: Facts = [
    "id": name, "kind": spec.kind, "source": spec.source, "states": states,
    "class": "\(type(of: spec.make()))",
  ]
  facts["variant"] = spec.variant
  facts["size"] = size.map(controlSizeName)
  facts["captureLimit"] = spec.limit(states)
  var scenes: Facts = [:]
  for scene in Scene.all {
    guard let view = build(spec, size: size, states: states, scene: scene) else { return nil }
    let window = host(view, in: scene)
    if scenes.isEmpty {
      facts["geometry"] = geometry(view)
      if let control = view as? NSControl { facts["cell"] = cell(control) }
      facts["parts"] = parts(view)
    }
    var drawn: Facts = [:]
    for scale in scales {
      let rep = picture(of: window, scale: scale)
      let file = "\(name)-\(scene.name)@\(Int(scale))x.png"
      try write(rep, to: pictures.appendingPathComponent(file))
      drawn["picture@\(Int(scale))x"] = file
      if scale == scales.max() {
        drawn["ink"] = inkBox(rep, scale: scale)
        drawn["measured"] = measure(spec.probes, in: rep, scale: scale)
      }
    }
    window.close()
    scenes[scene.name] = drawn
  }
  facts["scenes"] = scenes
  return facts
}

var cases: [Facts] = []
for spec in specs {
  for size in spec.sizes.isEmpty ? [nil] : spec.sizes.map(Optional.some) {
    for states in spec.states {
      if let facts = try record(spec, size: size, states: states) { cases.append(facts) }
    }
  }
}
let document: Facts = [
  "system": system(scales: scales), "fonts": fonts(), "colors": colors(), "cases": cases,
]
let data = try JSONSerialization.data(
  withJSONObject: document, options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes])
try data.write(to: output.appendingPathComponent("facts.json"))
print("\(cases.count) cases, \(cases.count * Scene.all.count * scales.count) pictures")
