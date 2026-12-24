// The column browser: a column of rows for each step of a path, with an arrow on the rows
// that lead to another column.
import AppKit

private final class Tree: NSObject, NSBrowserDelegate {
  static let children = ["": ["Alpha", "Beta", "Gamma", "Delta"], "Beta": ["One", "Two"], "Gamma": ["Three"], "Two": ["Four"]]
  func rootItem(for browser: NSBrowser) -> Any? { "" }
  func browser(_ browser: NSBrowser, numberOfChildrenOfItem item: Any?) -> Int { of(item).count }
  func browser(_ browser: NSBrowser, child index: Int, ofItem item: Any?) -> Any { of(item)[index] }
  func browser(_ browser: NSBrowser, isLeafItem item: Any?) -> Bool { of(item).isEmpty }
  func browser(_ browser: NSBrowser, objectValueForItem item: Any?) -> Any? { item }
  private func of(_ item: Any?) -> [String] { (item as? String).flatMap { Self.children[$0] } ?? [] }
}

/// A delegate of the older kind, which gives each row's cell its text and its picture.
private final class Cells: NSObject, NSBrowserDelegate {
  func browser(_ sender: NSBrowser, numberOfRowsInColumn column: Int) -> Int { column == 0 ? 4 : 0 }
  func browser(_ sender: NSBrowser, willDisplayCell cell: Any, atRow row: Int, column: Int) {
    guard let cell = cell as? NSBrowserCell, let title = Tree.children[""]?[row] else { return }
    cell.stringValue = title
    cell.isLeaf = Tree.children[title] == nil
    cell.image = blockImage(12)
  }
}

private struct BrowserCase {
  var name: String? = nil
  var path: [Int] = []
  var focused = false
  var pictured = false
  /// Room for titles over the columns, in which this macOS writes none.
  var titled = false
  /// Room between the columns, which AppKit gives up for a browser without titles unless told.
  var separated = false
}

private var delegates: [NSBrowserDelegate] = []

private func browser(_ one: BrowserCase) -> NSBrowser {
  let browser = NSBrowser(frame: NSRect(x: 0, y: 0, width: 421, height: 140))
  let delegate: NSBrowserDelegate = one.pictured ? Cells() : Tree()
  delegates.append(delegate)
  browser.delegate = delegate
  browser.isTitled = one.titled
  if one.separated { browser.separatesColumns = true }
  browser.maxVisibleColumns = 3
  browser.loadColumnZero()
  for (column, row) in one.path.enumerated() { browser.selectRow(row, inColumn: column) }
  return browser
}

private func staged(_ one: BrowserCase, _ scene: Scene) -> Staged {
  let view = browser(one)
  let staged = stagedLayers(view, in: scene)
  guard one.focused else { return staged }
  // The browser hands the keys to the column of the last chosen row.
  staged.window.makeFirstResponder(view)
  settle(staged.window)
  return staged
}

private func probes(_ one: BrowserCase) -> [String: Probe] {
  if one.pictured {
    return [
      "icon": .extent(6, 8), "ink": .mark(NSRect(x: 13, y: 1, width: 50, height: 14), background: nil), "arrow": .mark(NSRect(x: 130, y: 33, width: 9.5, height: 14), background: nil),
      "line": .extent(140.5, 130), "chosen": .extent(100, 24), "chosenInk": .markOnFill(NSRect(x: 13, y: 18, width: 50, height: 12)), "chosenArrow": .markOnFill(NSRect(x: 130, y: 18, width: 9.5, height: 12)),
    ]
  }
  let top: CGFloat = one.titled ? 22 : 0
  var probes: [String: Probe] = [
    "fill": .color(60, 130), "line": .extent(one.titled ? 138.5 : 140.5, 130), "ink": .mark(NSRect(x: 16, y: top + 5, width: 50, height: 22), background: nil),
    "arrow": .mark(NSRect(x: 112, y: top + 54, width: 16, height: 22), background: nil),
  ]
  for (column, name) in ["chosen", "last"].prefix(one.path.count).enumerated() {
    let start: CGFloat = [0, 141][column]
    probes[name] = .fill(NSRect(x: start + 6, y: top + 26, width: 126, height: 30), background: (start + 8, top + 28))
    probes["\(name)Ink"] = .markOnFill(NSRect(x: start + 16, y: top + 31, width: 50, height: 20))
    probes["\(name)Arrow"] = .markOnFill(NSRect(x: start + 114, y: top + 32, width: 12, height: 18))
  }
  return probes
}

private func given(_ one: BrowserCase) -> Facts {
  var (columns, item): ([Facts], String) = ([], "")
  for column in 0...one.path.count {
    // The older delegate has rows in the first column only.
    let titles = one.pictured && column > 0 ? [] : Tree.children[item] ?? []
    let chosen = column < one.path.count ? one.path[column] : nil
    let rows = titles.enumerated().map { at, title in
      var slots: Facts = ["label": [title]]
      if one.pictured && column == 0 { slots["icon"] = [block(12, 12)] }
      var row: Facts = ["kind": "browser-row", "state": at == chosen ? ["selected"] : [], "slots": slots]
      if Tree.children[title] != nil { row["numbers"] = ["children": 1] }
      return row
    }
    // The keys go to the column of the last chosen row.
    let state = one.focused && column == one.path.count - 1 ? ["focused"] : []
    columns.append(["kind": "browser-column", "state": state, "slots": ["content": rows]])
    if let chosen { item = titles[chosen] }
  }
  while columns.count < 3 { columns.append(["kind": "browser-column", "numbers": ["empty": 1], "slots": ["content": [Any]()]]) }
  return ["content": columns]
}

private let words = (0..<3).flatMap { column in (0..<4).map { NSRect(x: CGFloat(column) * 141 + 15, y: CGFloat($0) * 24 + 5, width: 70, height: 20) } }

private let cellWords = (0..<4).map { NSRect(x: 12, y: CGFloat($0) * 16, width: 60, height: 16) }

let browserSpecs: [Spec] = [
  BrowserCase(), BrowserCase(name: "chosen", path: [1]), BrowserCase(name: "path", path: [1, 1]), BrowserCase(name: "path-focused", path: [1, 1], focused: true),
  BrowserCase(name: "icons", path: [1], pictured: true), BrowserCase(name: "titled", path: [1], titled: true), BrowserCase(name: "separated", separated: true),
  BrowserCase(name: "separated-path", path: [1, 1], separated: true),
].map { one in
  Spec(
    kind: "column-browser", variant: one.pictured ? "cells" : nil, source: "NSBrowser", part: one.pictured ? nil : one.name, probes: { _ in probes(one) }, given: given(one),
    counts: one.titled ? ["titled": 1] : one.separated ? ["separated-columns": 1] : [:],
    words: { _ in one.pictured ? cellWords : words.map { $0.offsetBy(dx: 0, dy: one.titled ? 22 : 0) } }, stage: { staged(one, $0) }, make: { NSView() })
}
