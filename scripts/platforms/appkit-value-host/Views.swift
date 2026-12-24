// Builds the views of a case and sets their inputs.
import AppKit

private func on<View: NSView>(_ type: View.Type, _ set: @escaping (View, Given) throws -> Void) -> Setter {
  { object, value in
    guard let view = object as? View else { throw HostError("\(object) is no \(type)") }
    try set(view, Given(value))
  }
}

/// A table that has as many empty rows as the case has children, each as high as the first.
private final class Rows: NSObject, NSTableViewDataSource {
  let count: Int
  init(_ count: Int) { self.count = count }
  func numberOfRows(in tableView: NSTableView) -> Int { count }
  func tableView(_ tableView: NSTableView, objectValueFor column: NSTableColumn?, row: Int) -> Any? { nil }
}
private var sources: [Rows] = []

private func frameOf(_ node: Node) throws -> NSRect {
  guard let frame = node.facts.first(where: { $0.input == "AppKit.NSView.frame" }) else { throw HostError("\(node.view) has no frame") }
  return try Given(frame.value).rect()
}

private func table(_ rows: [Node]) throws -> NSTableView {
  let table = NSTableView()
  table.style = .plain
  table.headerView = nil
  if let row = rows.first { table.rowHeight = try frameOf(row).height }
  table.addTableColumn(NSTableColumn(identifier: .init("only")))
  sources.append(Rows(rows.count))
  table.dataSource = sources.last
  return table
}

/// The scroll view that an application puts around a table: it makes the table as high as the
/// room for it, and cuts what the table draws outside.
private func scrolled(_ table: NSTableView, in frame: NSRect) -> NSScrollView {
  let scroll = NSScrollView(frame: frame)
  scroll.drawsBackground = false
  scroll.documentView = table
  table.reloadData()
  scroll.tile()
  return scroll
}

/// A text that is drawn as a string into the bounds of its view, without the padding that the
/// cell of a label adds.
private final class Text: NSView {
  let text: String
  let paragraph = NSMutableParagraphStyle()
  var attributes: [NSAttributedString.Key: Any] = [:]
  override var isFlipped: Bool { true }

  init(_ text: String) {
    self.text = text
    super.init(frame: .zero)
  }
  required init?(coder: NSCoder) { nil }

  override func draw(_ dirtyRect: NSRect) {
    attributes[.paragraphStyle] = paragraph
    NSAttributedString(string: text, attributes: attributes).draw(with: bounds, options: [.usesLineFragmentOrigin, .usesFontLeading, .truncatesLastVisibleLine])
  }
}

private let setters: [String: Setter] = [
  "AppKit.NSView.frame": on(NSView.self) { $0.frame = try $1.rect() },
  "AppKit.NSControl.font": on(Text.self) {
    let size = try $1.part("pointSize").number()
    guard let font = NSFont(name: try $1.part("familyName").text(), size: size) else { throw HostError("no font") }
    $0.attributes[.font] = font
  },
  "AppKit.NSControl.lineBreakMode": on(Text.self) {
    guard try $1.text() == "byTruncatingTail" else { throw HostError("a text of the host is cut at its end") }
    $0.paragraph.lineBreakMode = .byTruncatingTail
  },
  "AppKit.NSTextField.textColor": on(Text.self) { $0.attributes[.foregroundColor] = try $1.color() },
  "AppKit.NSTextField.maximumNumberOfLines": on(Text.self) { _, given in
    guard try given.number() == 1 else { throw HostError("a text of the host has one line") }
  },
  "AppKit.NSParagraphStyle.tighteningFactorForTruncation": on(Text.self) { $0.paragraph.tighteningFactorForTruncation = Float(try $1.number()) },
  "AppKit.NSTableView.backgroundColor": on(NSTableView.self) { $0.backgroundColor = try $1.color() },
  "AppKit.NSTableView.usesAlternatingRowBackgroundColors": on(NSTableView.self) { $0.usesAlternatingRowBackgroundColors = try $1.number() != 0 },
  "AppKit.NSTableView.intercellSpacing": on(NSTableView.self) { $0.intercellSpacing = try $1.size() },
  "AppKit.NSSlider.numberOfTickMarks": on(NSSlider.self) { $0.numberOfTickMarks = Int(try $1.number()) },
  "AppKit.NSSlider.tickMarkPosition": on(NSSlider.self) { $0.tickMarkPosition = try $1.text() == "above" ? .above : .below },
]

private func set(_ facts: [Fact], on object: NSObject) throws {
  for fact in facts {
    guard let setter = setters[fact.input] else { throw HostError("the host has no input \(fact.input)") }
    try setter(object, fact.value)
  }
}

func viewOf(_ node: Node) throws -> NSView {
  if let text = node.text {
    let view = Text(text)
    try set(node.facts, on: view)
    return view
  }
  if node.view == "NSTableView" {
    let view = try table(node.children ?? [])
    try set(node.facts, on: view)
    // A table makes itself as high as its rows with every value it gets.
    return scrolled(view, in: try frameOf(node))
  }
  guard let type = NSClassFromString(node.view) as? NSView.Type else { throw HostError("no view \(node.view)") }
  let view = type.init()
  for (name, value) in node.values ?? [:] { view.setValue(value.any, forKey: name) }
  try set(node.facts, on: view)
  for child in node.children ?? [] { view.addSubview(try viewOf(child)) }
  return view
}
