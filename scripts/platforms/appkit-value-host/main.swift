// Draws the cases of value-cases/ with AppKit, for values that UIKit does not have. No window
// is ordered front and the process never becomes active: CARenderer draws the layers.
//
//   appkit-values OUTPUT [--only a,b]     reads OUTPUT/cases.json, writes OUTPUT/pictures
import AppKit

let arguments = Array(CommandLine.arguments.dropFirst())
let output = URL(fileURLWithPath: arguments.first ?? ".")
let only: [String] = {
  guard let index = arguments.firstIndex(of: "--only"), index + 1 < arguments.count else { return [] }
  return arguments[index + 1].split(separator: ",").map(String.init)
}()

/// The place of a case. Its frames count from the top like those of the model.
final class Holder: NSView {
  override var isFlipped: Bool { true }
}

func draw(_ name: String, _ one: Case, into folder: URL) throws {
  for scene in Scene.all where (one.scenes ?? ["light"]).contains(scene.name) {
    let holder = Holder()
    holder.wantsLayer = true
    holder.addSubview(try viewOf(one.root))
    let window = host(holder, in: scene) { _ in NSSize(width: one.size[0], height: one.size[1]) }
    window.displayIfNeeded()
    let staged = Staged(window: window, frame: holder, layers: [holder])
    for scale in [1, 2] {
      let picture = try layerPicture(staged, scene: scene, scale: CGFloat(scale))
      try write(picture, to: folder.appendingPathComponent("\(name)-\(scene.name)@\(scale)x.png"))
    }
    window.close()
  }
}

func run() throws {
  let cases = try JSONDecoder().decode([String: Case].self, from: Data(contentsOf: output.appendingPathComponent("cases.json")))
  let folder = output.appendingPathComponent("pictures")
  try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
  for (name, one) in cases.sorted(by: { $0.key < $1.key }) where only.isEmpty || only.contains(where: name.contains) {
    try draw(name, one, into: folder)
  }
  let facts = ["os": ProcessInfo.processInfo.operatingSystemVersionString]
  try JSONSerialization.data(withJSONObject: facts, options: [.sortedKeys]).write(to: output.appendingPathComponent("system.json"))
}

NSApplication.shared.setActivationPolicy(.prohibited)
do { try run() } catch {
  FileHandle.standardError.write("\(error)\n".data(using: .utf8)!)
  exit(1)
}
