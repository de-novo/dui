// The UIKit motion host. Under Mac Catalyst with the iPad idiom it runs animations in a window
// that no scene holds and writes what UIKit, SwiftUI and Core Animation show on the way. It is
// a background-only app: nothing takes focus, and it asks for no permission.
//
//   uikit-host CASES OUTPUT
import UIKit

final class Delegate: UIResponder, UIApplicationDelegate {
  func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil
  ) -> Bool {
    // The animations need the application's own loop to run, and what UIKit puts into the main
    // queue does not run inside another block of that queue.
    RunLoop.main.perform {
      do {
        try record()
        exit(0)
      } catch {
        FileHandle.standardError.write("\(error)\n".data(using: .utf8)!)
        exit(1)
      }
    }
    return true
  }
}

func record() throws {
  let paths = CommandLine.arguments.dropFirst().map { URL(fileURLWithPath: $0) }
  guard paths.count == 2 else { throw HostError("usage: uikit-host CASES OUTPUT") }
  let cases = try JSONSerialization.jsonObject(with: Data(contentsOf: paths[0])) as! Facts
  let recorders: [String: (Facts) throws -> Facts] = [
    "bodies": bodies, "layers": layers, "tracks": tracks, "transitions": transitions, "screens": screens, "contents": contents, "customs": customs, "glass": glass, "texts": texts,
    "scrolls": scrolls, "widgets": widgets, "zooms": zooms, "symbols": symbols, "running": running, "interrupted": interrupted, "carets": carets, "places": places,
    "phases": phases, "followed": followed,
  ]
  let found: Facts = try Dictionary(uniqueKeysWithValues: cases.map { name, cases in
    guard let recorder = recorders[name] else { throw HostError("no such cases: \(name)") }
    return (name, try (cases as! [Facts]).map(recorder))
  })
  try JSONSerialization.data(withJSONObject: found, options: [.sortedKeys]).write(to: paths[1])
}

UIApplicationMain(CommandLine.argc, CommandLine.unsafeArgv, nil, NSStringFromClass(Delegate.self))
