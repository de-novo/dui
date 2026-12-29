// The AppKit reference host. It draws every standard control of `Cases.swift` offscreen in
// light and dark, in an active and an inactive window, and writes the pictures and what
// AppKit answers about each one.
//
//   appkit-host OUTPUT [--scales 1,2] [--only a,b] [--skip a,b] [--part 0/4] [--ground 808080]
//
// OUTPUT/facts.json holds the numbers, OUTPUT/pictures the PNG files. With `--part` the host
// draws every fourth entry of the list into facts-0.json, so four of them share the work. It uses public API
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
/// With `--only a,b` the host draws the cases whose name has one of these, to try a change.
let only = arguments.firstIndex(of: "--only").map { arguments[$0 + 1].split(separator: ",") }
/// With `--skip a,b` it leaves out the cases of these kinds.
let skip = arguments.firstIndex(of: "--skip").map { arguments[$0 + 1].split(separator: ",").map(String.init) } ?? []
// A host in a bundle draws in the accent color of an app (`apple-looks -- tints appkit`). AppKit orders windows
// in at other moments there, so each one is transparent from its making.
if Bundle.main.bundleIdentifier != nil { keepWindowsUnseen() }
let part: (index: Int, count: Int) = {
  guard let index = arguments.firstIndex(of: "--part") else { return (0, 1) }
  let numbers = arguments[index + 1].split(separator: "/").compactMap { Int($0) }
  return (numbers[0], numbers[1])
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
  return view
}

/// The intrinsic size, whole points, plus the alignment insets: what Auto Layout gives a
/// control without other constraints. A side without an intrinsic size keeps its frame, and
/// so do views made with a frame, such as boxes and tab views, which are as large as their
/// content.
func frameSize(_ view: NSView, width: CGFloat?) -> NSSize {
  guard view is NSControl || view.frame.isEmpty else { return view.frame.size }
  let intrinsic = view.intrinsicContentSize
  let insets = view.alignmentRectInsets
  var size = view.frame.size
  if intrinsic.height != NSView.noIntrinsicMetric {
    size.height = intrinsic.height.rounded(.up) + insets.top + insets.bottom
  }
  if let width {
    size.width = width
  } else if intrinsic.width != NSView.noIntrinsicMetric {
    size.width = intrinsic.width.rounded(.up) + insets.left + insets.right
  }
  return size
}

func caseName(_ spec: Spec, size: NSControl.ControlSize?, states: [String]) -> String {
  ([spec.name] + [size.map(controlSizeName)].compactMap { $0 } + states).joined(separator: "-")
}

/// The case in one scene, laid out: in the window of its own that it stages, or alone in a
/// window that the host makes. Nil when a state does not apply.
func staged(_ spec: Spec, size: NSControl.ControlSize?, states: [String], scene: Scene) -> Staged? {
  if let stage = spec.stage { return stage(scene) }
  guard let view = build(spec, size: size, states: states, scene: scene) else { return nil }
  let window = host(view, in: scene) { frameSize($0, width: spec.width) }
  settle(window, view)
  window.displayIfNeeded()
  return Staged(window: window, frame: view, layers: [view], time: spec.moment.map { moving(view, in: window, at: $0) })
}

/// What AppKit answers about the control, which is the same in every scene.
func answers(_ spec: Spec, _ stage: Staged) -> Facts {
  let view = stage.frame
  var facts: Facts = [
    "geometry": geometry(view), "parts": parts(view), "texts": texts(view),
    "points": points(spec.probes(view)), "numbers": numbers(view).merging(spec.counts) { $1 },
  ]
  if let control = view as? NSControl { facts["cell"] = cell(control) }
  if spec.stage != nil {
    facts["parts"] = (stage.taken?.parts ?? laidOut(view)).merging(parts(view)) { $1 }.merging(pageParts(view)) { $1 }
    facts["texts"] = nil
  }
  if let words = spec.words {
    let around = spec.stage == nil ? [:] : facts["parts"] as? Facts ?? [:]
    facts["parts"] = around.merging(["labels": words(view).enumerated().map { at, area in
      let said = at < spec.reads.count ? spec.reads[at] : ""
      return (said.isEmpty ? ["frame": rect(area)] : ["frame": rect(area), "text": said]) as Facts
    }]) { $1 }
  }
  if spec.moment != nil { facts["motion"] = motionFacts(view) }
  if spec.unshown > 0 { facts["unshown"] = spec.unshown }
  var given: Facts = spec.stage != nil || !spec.given.isEmpty ? ["slots": spec.given] : [:]
  given["accentColor"] = spec.accent
  if !spec.said.isEmpty { given["said"] = spec.said }
  given["fontSize"] = spec.fontSize.map(number)
  if !given.isEmpty { facts["given"] = given }
  return facts
}

/// The pictures of one scene, and what the largest one shows.
func draw(_ stage: Staged, _ spec: Spec, name: String, scene: Scene) throws -> Facts {
  var drawn: Facts = [:]
  let view = stage.frame
  // Moving the layers of the first picture moves no view, so every probe is made before.
  let probes = spec.probes(view)
  drawn["shadows"] = shadows(view)
  // Reading the answers can lay a view out again, which empties its layer until the next display.
  stage.window.displayIfNeeded()
  var inks: [Facts?] = []
  for scale in scales {
    let rep = try stage.taken?.pictures[scale] ?? layerPicture(stage, scene: scene, scale: scale)
    let file = "\(name)-\(scene.name)@\(Int(scale))x.png"
    try write(rep, to: pictures.appendingPathComponent(file))
    drawn["picture@\(Int(scale))x"] = file
    inks.append(inkBox(rep, scale: scale))
    if scale == scales.max() {
      drawn["ink"] = inks.last!
      var measured = measure(probes, in: rep, scale: scale)
      if let field = view as? NSSecureTextField {
        measured["fontBullet"] = fontBullet(measured, count: field.stringValue.count, scale: scale)
      }
      drawn["measured"] = measured
      if let field = view as? NSTextField {
        drawn["text"] = textPlacement(field, in: rep, scale: scale)
      }
      if let box = view as? NSBox { drawn["text"] = titlePlacement(box, in: rep, scale: scale) }
    }
  }
  if Set(inks.map { $0 == nil }).count > 1 { throw HostError("\(name)-\(scene.name): one of its pictures is empty") }
  return drawn
}

/// One control in one size and set of states, in every scene.
func record(_ spec: Spec, size: NSControl.ControlSize?, states: [String]) throws -> Facts? {
  let name = caseName(spec, size: size, states: states)
  var facts: Facts = ["id": name, "kind": spec.kind, "source": spec.source, "states": states]
  if spec.stage == nil { facts["class"] = "\(type(of: spec.make()))" }
  facts["variant"] = spec.variant
  facts["size"] = size.map(controlSizeName)
  facts["captureLimit"] = spec.limit(states)
  facts["moment"] = spec.moment
  var scenes: Facts = [:]
  for scene in spec.scenes {
    guard let stage = staged(spec, size: size, states: states, scene: scene) else { return nil }
    if scenes.isEmpty { facts.merge(answers(spec, stage)) { $1 } }
    var drawn = try draw(stage, spec, name: name, scene: scene)
    stage.window.close()
    // A picture takes the layers out of their window, so the words are read from a new control.
    if spec.stage == nil, let again = staged(spec, size: size, states: states, scene: scene) {
      var measured = drawn["measured"] as? Facts ?? [:]
      measured["wordColor"] = try wordColor(again, scene: scene)
      drawn["measured"] = measured
      again.window.close()
    }
    scenes[scene.name] = drawn
  }
  facts["scenes"] = scenes
  return facts
}

var cases: [Facts] = []
for (at, spec) in specs.enumerated()
where at % part.count == part.index && !skip.contains(spec.kind) && (only.map({ $0.contains { spec.name.contains($0) } }) ?? true) {
  for size in spec.sizes.isEmpty ? [nil] : spec.sizes.map(Optional.some) {
    for states in spec.states {
      if var facts = try record(spec, size: size, states: states) {
        facts["at"] = at
        cases.append(facts)
      }
    }
  }
}
let document: Facts = [
  "system": system(scales: scales), "fonts": fonts(), "colors": colors(), "cases": cases,
]
let data = try JSONSerialization.data(
  withJSONObject: document, options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes])
let file = part.count == 1 ? "facts.json" : "facts-\(part.index).json"
try data.write(to: output.appendingPathComponent(file))
print("\(cases.count) cases, \(cases.count * Scene.all.count * scales.count) pictures")
