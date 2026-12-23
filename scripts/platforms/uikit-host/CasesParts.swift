// Parts that UIKit shows beside or over what it holds: the texts of a labelled progress ring, the
// index beside a table, the column of an inspector, the bar that finds words in a text, and the
// glow of a touched button.
import SwiftUI
import UIKit

private func labelledRing(_ example: String, slots: [String: [Any]], _ view: some View) -> Spec {
  Spec(kind: "progress-ring", variant: nil, example: example, source: "SwiftUI.ProgressView, ProgressViewStyle.circular",
       slots: slots, make: { hosted(view.progressViewStyle(.circular).fixedSize()) })
}

private func labelledBar(_ example: String, slots: [String: [Any]], _ view: some View) -> Spec {
  Spec(kind: "progress-bar", variant: nil, example: example, source: "SwiftUI.ProgressView, ProgressViewStyle.linear",
       slots: slots, numbers: ["value": 0.4], make: { hosted(view.progressViewStyle(.linear).frame(width: 160).fixedSize()) })
}

/// A plain table whose data source names an index.
private final class IndexedTable: RowsTable {
  private var letters: [String] = []
  convenience init(index letters: [String]) {
    self.init(.plain, sections: 2)
    self.letters = letters
    reloadSectionIndexTitles()
    layoutIfNeeded()
  }
  func sectionIndexTitles(for _: UITableView) -> [String]? { letters }
}

/// The view of a controller after it was on show in a window, where it lays out what it presents.
private func shown(_ controller: UIViewController, _ size: CGSize, _ present: () -> Void = {}) -> UIView {
  let window = UIWindow(frame: CGRect(origin: .zero, size: size))
  window.take(drawnScene)
  window.rootViewController = controller
  window.isHidden = false
  present()
  RunLoop.main.run(until: Date() + 0.7)
  controller.view.layoutIfNeeded()
  // A window keeps the size of what it stands in.
  let holder = UIView(frame: window.bounds)
  holder.addSubview(window)
  return holder
}

private func inspected(_ width: CGFloat) -> UIView {
  shown(UIHostingController(rootView: NavigationStack { Color.blue.inspector(isPresented: .constant(true)) { Color.red } }),
        CGSize(width: width, height: 300))
}

/// The bar with these words. Every app of the Mac shares the words of a search, and the bar shows
/// them, so the case writes over them in the field itself, where they stay.
private func finding(_ words: String?) -> UIView {
  let (controller, text) = (UIViewController(), UITextView())
  text.isFindInteractionEnabled = true
  controller.view = text
  let holder = shown(controller, CGSize(width: 500, height: 100)) { text.findInteraction?.presentFindNavigator(showingReplace: false) }
  let field = firstView(UITextField.self, in: holder)
  field?.text = words
  // The insertion point blinks.
  field?.tintColor = .clear
  holder.layoutIfNeeded()
  return holder
}

private func touched() -> UIView {
  let button = UIButton(type: .custom)
  button.showsTouchWhenHighlighted = true
  button.frame.size = CGSize(width: 160, height: 120)
  return button
}

/// The rows of a section whose lines leave room for the index.
private let rows: [Facts] = ["Title", "Second"].map {
  inner("list-row", variant: "plain", ["title": [$0]]).merging(["numbers": ["line": 1, "indexed": 1]]) { $1 }
}

let partSpecs: [Spec] = [
  labelledRing("label", slots: ["label": ["Label"]], ProgressView { Text("Label") }),
  labelledRing("value", slots: ["label": ["Label"], "value-label": ["40%"]], ProgressView(value: 0.4) { Text("Label") } currentValueLabel: { Text("40%") }),
  labelledBar("label", slots: ["label": ["Label"]], ProgressView(value: 0.4) { Text("Label") }),
  labelledBar("value", slots: ["label": ["Label"], "value-label": ["40%"]], ProgressView(value: 0.4) { Text("Label") } currentValueLabel: { Text("40%") }),
  Spec(kind: "list", variant: "plain", example: "index", source: "UITableViewDataSource.sectionIndexTitles(for:)",
       slots: ["content": rows + rows, "index": ["A", "B", "C"]], make: { IndexedTable(index: ["A", "B", "C"]) }),
  Spec(kind: "split-view", variant: "inspector", source: "SwiftUI.View.inspector(isPresented:content:)", make: { inspected(1024) }),
  Spec(kind: "split-view", variant: "inspector", example: "wide", source: "SwiftUI.View.inspector(isPresented:content:)", make: { inspected(1366) }),
  Spec(kind: "find-bar", variant: nil, source: "UIFindInteraction.presentFindNavigator(showingReplace:)", slots: ["text": []], make: { finding(nil) }),
  Spec(kind: "find-bar", variant: nil, example: "text", source: "UIFindInteraction.searchText", slots: ["text": ["house"]], make: { finding("house") }),
  Spec(kind: "button", variant: nil, example: "touch", source: "UIButton.showsTouchWhenHighlighted", states: [["pressed"]], numbers: ["glow": 1], make: { touched() }),
]
