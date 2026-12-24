// Draws the cases of value-cases/ with UIKit and Core Animation under Mac Catalyst, or on a
// simulated iPhone (iphone-values.mjs). Each case
// is a tree of the toolkit's own objects with the inputs an application sets. The app runs in
// the background: no window is attached to a scene, and nothing takes focus.
//
//   uikit-host OUTPUT [--only a,b]     reads OUTPUT/cases.json, writes OUTPUT/pictures
import UIKit

let arguments = Array(CommandLine.arguments.dropFirst())
let output = URL(fileURLWithPath: arguments.first ?? ".")
let only: [String] = {
  guard let index = arguments.firstIndex(of: "--only"), index + 1 < arguments.count else { return [] }
  return arguments[index + 1].split(separator: ",").map(String.init)
}()

func draw(_ name: String, _ one: Case, into folder: URL) throws {
  let size = CGSize(width: one.size[0], height: one.size[1])
  for scene in Scene.all where (one.scenes ?? ["light"]).contains(scene.name) {
    drawnScene = scene
    kept = []
    let holder = UIView()
    holder.addSubview(try viewOf(one.root))
    let window = host(holder, in: scene) { _ in size }
    for scale in [1, 2] {
      let data = picture(of: window, scale: CGFloat(scale)).pngData()!
      try data.write(to: folder.appendingPathComponent("\(name)-\(scene.name)@\(scale)x.png"))
    }
    window.isHidden = true
  }
}

final class Delegate: UIResponder, UIApplicationDelegate {
  func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil
  ) -> Bool {
    // An iPhone draws materials once the application has started.
    DispatchQueue.main.async {
      do {
        try self.run()
        exit(0)
      } catch {
        FileHandle.standardError.write("\(error)\n".data(using: .utf8)!)
        exit(1)
      }
    }
    return true
  }

  func run() throws {
    let cases = try JSONDecoder().decode([String: Case].self, from: Data(contentsOf: output.appendingPathComponent("cases.json")))
    let folder = output.appendingPathComponent("pictures")
    var failed: [String] = []
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    for (name, one) in cases.sorted(by: { $0.key < $1.key }) where only.isEmpty || only.contains(where: name.contains) {
      // One case that fails takes no other with it: a simulator starts slowly.
      do { try draw(name, one, into: folder) } catch { failed.append("\(name): \(error)") }
    }
    let info = ProcessInfo.processInfo
    let facts: [String: Any] = ["os": info.operatingSystemVersionString, "catalyst": info.isMacCatalystApp]
    try JSONSerialization.data(withJSONObject: facts, options: [.sortedKeys]).write(to: output.appendingPathComponent("system.json"))
    if !failed.isEmpty { throw HostError(failed.joined(separator: "\n")) }
  }
}

UIApplicationMain(CommandLine.argc, CommandLine.unsafeArgv, nil, NSStringFromClass(Delegate.self))
