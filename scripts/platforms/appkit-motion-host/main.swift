// The AppKit motion host. It runs animations in windows that are never shown, those of popovers
// outside every screen, and writes what AppKit, SwiftUI and Core Animation show on the way.
// Nothing takes focus, and it asks for no permission.
//
//   appkit-motion-host CASES OUTPUT
import AppKit

NSApplication.shared.setActivationPolicy(.prohibited)

let recorders: [String: (Facts) throws -> Facts] = [
  "layers": layers, "tracks": tracks, "transitions": transitions, "contents": contents, "scrolls": scrolls,
  "customs": customs, "glass": glass, "texts": texts,
  "symbols": symbols, "views": views, "clocks": clocks, "popovers": popovers,
]
let paths = CommandLine.arguments.dropFirst().map { URL(fileURLWithPath: $0) }
guard paths.count == 2 else { throw HostError("usage: appkit-motion-host CASES OUTPUT") }
let cases = try JSONSerialization.jsonObject(with: Data(contentsOf: paths[0])) as! [String: [Facts]]
let found: Facts = try Dictionary(uniqueKeysWithValues: cases.map { name, cases in
  guard let recorder = recorders[name] else { throw HostError("no such cases: \(name)") }
  return (name, try cases.map(recorder))
})
try JSONSerialization.data(withJSONObject: found, options: [.sortedKeys]).write(to: paths[1])
