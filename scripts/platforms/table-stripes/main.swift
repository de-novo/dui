// Two offscreen macOS hosts. The AppKit setter is ordered, so a reset has a
// visible predecessor. SwiftUI uses its own Table and its public modifier.
import AppKit
import SwiftUI

private final class Rows: NSObject, NSTableViewDataSource {
  let count: Int
  init(_ count: Int) { self.count = count }
  func numberOfRows(in tableView: NSTableView) -> Int { count }
  func tableView(_ tableView: NSTableView, objectValueFor column: NSTableColumn?, row: Int) -> Any? { nil }
}

private struct Entry: Identifiable { let id: Int }

private struct Sample {
  let size: NSSize
  let count: Int
  let swiftUI: Bool
  let settings: [Bool]

  func view(_ source: Rows, background: NSColor) -> NSView {
    let frame = NSRect(origin: .zero, size: size)
    if swiftUI {
      let page = Table((0..<count).map { Entry(id: $0) }) {
        TableColumn("") { _ in Color.clear.frame(height: 32) }
      }
      .tableColumnHeaders(.hidden)
      .alternatingRowBackgrounds(settings.last == true ? .enabled : .disabled)
      .frame(width: size.width, height: size.height)
      let hosted = NSHostingView(rootView: page)
      hosted.frame = frame
      return hosted
    }
    let table = NSTableView(frame: frame)
    table.style = .plain
    table.headerView = nil
    table.intercellSpacing = .zero
    table.rowHeight = 48
    table.backgroundColor = background
    table.addTableColumn(NSTableColumn(identifier: .init("only")))
    table.dataSource = source
    for enabled in settings { table.usesAlternatingRowBackgroundColors = enabled }
    let scroll = NSScrollView(frame: frame)
    scroll.drawsBackground = false
    scroll.documentView = table
    table.reloadData()
    scroll.tile()
    return scroll
  }

  func facts(_ rows: [NSRect], background: [Int]) -> Facts {
    func frame(_ box: NSRect) -> [Any] {
      let lengths = rect(box).mapValues { ["value": $0, "unit": "dp"] as Facts }
      return ["AppKit.NSView.frame", lengths]
    }
    var facts: [[Any]] = [frame(NSRect(origin: .zero, size: size)), ["AppKit.NSTableView.backgroundColor", background]]
    for enabled in settings {
      if swiftUI {
        facts.append(["SwiftUI.View.alternatingRowBackgrounds(_:)", enabled ? "enabled" : "disabled"])
      } else {
        facts.append(["AppKit.NSTableView.usesAlternatingRowBackgroundColors", enabled])
      }
    }
    let children: [Facts] = rows.map { ["view": "NSView", "facts": [frame($0)]] }
    let root: Facts = ["view": "NSTableView", "facts": facts, "children": children]
    return ["size": [size.width, size.height], "root": root, "limit": 2, "exact": true]
  }
}

private func tableIn(_ view: NSView) -> NSTableView? {
  if let table = view as? NSTableView { return table }
  return view.subviews.lazy.compactMap(tableIn).first
}

private func rgba(_ color: NSColor, _ scene: Scene) throws -> [Int] {
  var converted: NSColor?
  scene.appearance.performAsCurrentDrawingAppearance { converted = color.usingColorSpace(.sRGB) }
  guard let c = converted else { throw HostError("no sRGB color") }
  return [c.redComponent, c.greenComponent, c.blueComponent, c.alphaComponent].map { Int(($0 * 255).rounded()) }
}

private func capture(_ sample: Sample, name: String, scene: Scene, folder: URL) throws -> Facts {
  let source = Rows(sample.count)
  defer { withExtendedLifetime(source) {} }
  let view = sample.view(source, background: .textBackgroundColor)
  view.wantsLayer = true
  let window = host(view, in: scene) { _ in sample.size }
  defer { window.close() }
  window.layoutIfNeeded()
  RunLoop.main.run(until: Date().addingTimeInterval(0.05))
  window.layoutIfNeeded()
  window.displayIfNeeded()
  guard let table = tableIn(view), table.numberOfRows == sample.count else { throw HostError("missing rows in \(name)") }
  let rows = (0..<table.numberOfRows).map { row -> NSRect in
    var box = table.convert(table.rect(ofRow: row), to: view)
    if !view.isFlipped { box.origin.y = view.bounds.height - box.maxY }
    return box
  }
  var facts = sample.facts(rows, background: try rgba(table.backgroundColor, scene))
  facts["alternating"] = table.usesAlternatingRowBackgroundColors
  let staged = Staged(window: window, frame: view, layers: [view])
  for scale in [1, 2] {
    let picture = try layerPicture(staged, scene: scene, scale: CGFloat(scale))
    try write(picture, to: folder.appendingPathComponent("\(name)-\(scene.name)@\(scale)x.png"))
  }
  return facts
}

private func run(_ output: URL, swiftUI: Bool) throws {
  let name = swiftUI ? "swiftui-stripes" : "appkit-values-stripes"
  let folder = output.appendingPathComponent(name)
  let pictures = folder.appendingPathComponent("pictures")
  try FileManager.default.createDirectory(at: pictures, withIntermediateDirectories: true)
  var cases: Facts = [:]
  var colors: Facts = [:]
  for scene in Scene.all where scene.active {
    colors[scene.name] = hex(try rgba(.windowBackgroundColor, scene))
    for (width, height, count) in [(390, 844, 5), (1440, 920, 6)] {
      let size = NSSize(width: CGFloat(width) - margin * 2, height: CGFloat(height) - margin * 2)
      let states = [("on", [true]), ("off", [false])] + (swiftUI ? [] : [("reset", [true, false])])
      for (state, settings) in states {
        let id = "\(width)-\(scene.name)-\(state)"
        let sample = Sample(size: size, count: count, swiftUI: swiftUI, settings: settings)
        cases[id] = try capture(sample, name: id, scene: scene, folder: pictures)
      }
    }
  }
  let api = swiftUI ? "SwiftUI.Table alternatingRowBackgrounds" : "AppKit.NSTableView usesAlternatingRowBackgroundColors"
  let source = api + ", scripts/platforms/table-stripes, macOS " + ProcessInfo.processInfo.operatingSystemVersionString
  let document: Facts = ["schemaVersion": 1, "source": source, "window": colors, "cases": cases]
  try JSONSerialization.data(withJSONObject: document, options: [.sortedKeys])
    .write(to: folder.appendingPathComponent("measured.v1.json"))
}

NSApplication.shared.setActivationPolicy(.prohibited)
do {
  guard CommandLine.arguments.count == 2 else { throw HostError("expected an output folder") }
  let output = URL(fileURLWithPath: CommandLine.arguments[1])
  try run(output, swiftUI: false)
  try run(output, swiftUI: true)
} catch {
  FileHandle.standardError.write(Data("\(error)\n".utf8))
  exit(1)
}
