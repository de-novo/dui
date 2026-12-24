// UITableView in its three styles: the lines and the grounds of the rows, the titles of the
// sections, and what stands before a row while the table is edited.
import UIKit

/// A table whose rows hold a title. It leaves to UIKit whatever the application may leave.
class RowsTable: UITableView, UITableViewDataSource {
  /// The row that is chosen once the table shows: the circle of a cell follows it only then.
  var chosenRow: IndexPath?
  let sections: Int
  let titled: Bool
  let image: Bool

  init(_ style: UITableView.Style, sections: Int = 1, titled: Bool = false, image: Bool = false) {
    (self.sections, self.titled, self.image) = (sections, titled, image)
    super.init(frame: CGRect(x: 0, y: 0, width: 320, height: 100), style: style)
    showsVerticalScrollIndicator = false
    dataSource = self
    sized()
  }
  required init?(coder: NSCoder) { nil }

  /// As tall as its content. The first height is what UIKit guesses for rows it has not made.
  func sized() {
    frame.size.height = 1000
    layoutIfNeeded()
    frame.size.height = contentSize.height
    layoutIfNeeded()
  }

  override func didMoveToWindow() {
    super.didMoveToWindow()
    guard window != nil, let chosenRow else { return }
    selectRow(at: chosenRow, animated: false, scrollPosition: .none)
    layoutIfNeeded()
    if let cell = cellForRow(at: chosenRow) { redrawn(cell) }
  }

  /// UIKit gives the circle of the row its filled picture, whose layer keeps the empty one until the
  /// picture is given again.
  private func redrawn(_ view: UIView) {
    if let view = view as? UIImageView, let image = view.image {
      view.image = nil
      view.image = image
    }
    view.subviews.forEach(redrawn)
  }

  func numberOfSections(in _: UITableView) -> Int { sections }
  func tableView(_: UITableView, numberOfRowsInSection _: Int) -> Int { 2 }
  func tableView(_: UITableView, titleForHeaderInSection section: Int) -> String? { titled ? "Header \(section)" : nil }
  func tableView(_: UITableView, cellForRowAt path: IndexPath) -> UITableViewCell {
    let cell = UITableViewCell(style: .default, reuseIdentifier: nil)
    var configuration = UIListContentConfiguration.cell()
    configuration.text = path.row == 0 ? "Title" : "Second"
    if image { configuration.image = blockImage(24, 20) }
    cell.contentConfiguration = configuration
    return cell
  }
}

/// A table whose delegate has every row insert instead of delete.
private final class InsertingTable: RowsTable, UITableViewDelegate {
  override init(_ style: UITableView.Style, sections: Int = 1, titled: Bool = false, image: Bool = false) {
    super.init(style, sections: sections, titled: titled, image: image)
    delegate = self
  }
  required init?(coder: NSCoder) { nil }
  func tableView(_: UITableView, editingStyleForRowAt _: IndexPath) -> UITableViewCell.EditingStyle { .insert }
}

/// A table whose rows can be moved, which UIKit shows with a handle.
private final class MovingTable: RowsTable {
  func tableView(_: UITableView, canMoveRowAt _: IndexPath) -> Bool { true }
  func tableView(_: UITableView, moveRowAt _: IndexPath, to _: IndexPath) {}
  override func tableView(_ table: UITableView, cellForRowAt path: IndexPath) -> UITableViewCell {
    let cell = super.tableView(table, cellForRowAt: path)
    cell.showsReorderControl = true
    return cell
  }
}

/// A table whose rows have views of their own behind them while they are chosen.
private final class ColoredTable: RowsTable {
  override func tableView(_ table: UITableView, cellForRowAt path: IndexPath) -> UITableViewCell {
    let cell = super.tableView(table, cellForRowAt: path)
    let grounds = [UIColor(red: 1, green: 0.8, blue: 0, alpha: 1), UIColor(red: 0, green: 0.8, blue: 1, alpha: 1)].map { color in
      let ground = UIView()
      ground.backgroundColor = color
      return ground
    }
    (cell.selectedBackgroundView, cell.multipleSelectionBackgroundView) = (grounds[0], grounds[1])
    return cell
  }
}

private func edited(_ table: RowsTable) -> RowsTable {
  table.setEditing(true, animated: false)
  table.sized()
  return table
}

/// The table with its second row chosen; `isEdited` while several can be.
private func chosen(_ table: RowsTable, isEdited: Bool = true) -> RowsTable {
  table.allowsMultipleSelectionDuringEditing = true
  if isEdited { table.setEditing(true, animated: false) }
  table.sized()
  table.chosenRow = IndexPath(row: 1, section: 0)
  return table
}

private func onYellow() -> RowsTable {
  let (table, ground) = (RowsTable(.plain), UIView())
  ground.backgroundColor = UIColor(red: 1, green: 0.8, blue: 0, alpha: 1)
  table.backgroundView = ground
  table.frame.size.height += 40
  return table
}

/// What a row or a title gets from its table: where it stands among the others.
private let (lined, below): ([Facts], Facts) = ([["line": 1], ["line": 1]], ["below": 1])
private let deleting: [Facts] = lined.map { $0.merging(["editing": 1, "delete": 1]) { $1 } }
private let inserting: [Facts] = lined.map { $0.merging(["editing": 1, "insert": 1]) { $1 } }
/// The first and the last row of a section that has a ground of its own.
private let ends: [Facts] = [["line": 1, "first": 1], ["last": 1]]
private let untitled: [Facts] = [ends[0].merging(["untitled": 1]) { $1 }, ends[1]]

/// The rows of one section, with the numbers a row gets from its table.
private func rows(_ variant: String, _ numbers: [Facts], image: Bool = false, slots: [String: [Any]] = [:]) -> [Facts] {
  zip(["Title", "Second"], numbers).map { title, numbers in
    inner("list-row", variant: variant, ["title": [title]].merging(image ? ["leading": [box(24, 20)]] : [:]) { $1 }.merging(slots) { $1 })
      .merging(["numbers": numbers]) { $1 }
  }
}

/// The same with the second row chosen: with a circle before each while `isEdited`, and with what
/// the application puts behind a chosen row.
private func secondChosen(_ variant: String, isEdited: Bool = false, ground: String? = nil) -> [Facts] {
  let made = [false, true].map { isOn in rows(variant, isEdited ? lined.map { $0.merging(["choosing": 1]) { $1 } } : lined, slots: isEdited ? ["leading-accessory": [rowCheck(isOn: isOn, variant: "table")]] : [:]) }
  let second = made[1][1]
  let slots = (second["slots"] as? [String: [Any]] ?? [:]).merging(ground.map { ["background": [["cover": $0]]] } ?? [:]) { $1 }
  return [made[0][0], second.merging(["state": ["selected"], "slots": slots]) { $1 }]
}

/// Two sections, each with its title.
private func sections(_ variant: String, _ numbers: [Facts]) -> [Facts] {
  (0..<2).flatMap { section in
    let title = inner("list-section-header", variant: variant, ["title": ["Header \(section)"]])
    return [section == 0 ? title : title.merging(["numbers": below]) { $1 }] + rows(variant, numbers)
  }
}

private func table(_ variant: String, _ example: String?, _ content: [Facts], slots: [String: [Any]] = [:], numbers: Facts = [:], _ make: @escaping () -> UIView) -> Spec {
  Spec(kind: "list", variant: variant, example: example, source: "UITableView(frame:style:)",
       slots: ["content": content].merging(slots) { $1 }, numbers: numbers, make: make)
}

let listTableSpecs: [Spec] = [
  table("plain", nil, rows("plain", lined)) { RowsTable(.plain) },
  table("plain", "image", rows("plain", lined, image: true)) { RowsTable(.plain, image: true) },
  table("plain", "delete", rows("plain", deleting)) { edited(RowsTable(.plain)) },
  table("plain", "insert", rows("plain", inserting)) { edited(InsertingTable(.plain)) },
  table("plain", "delete-image", rows("plain", deleting, image: true)) { edited(RowsTable(.plain, image: true)) },
  table("plain", "reorder", rows("plain", deleting, slots: ["trailing": [inner("row-handle", variant: "table")]])) { edited(MovingTable(.plain)) },
  table("plain", "choose", secondChosen("plain", isEdited: true)) { chosen(RowsTable(.plain)) },
  table("plain", "choose-ground", secondChosen("plain", isEdited: true, ground: "#00ccff")) { chosen(ColoredTable(.plain)) },
  table("plain", "chosen", secondChosen("plain")) { chosen(RowsTable(.plain), isEdited: false) },
  table("plain", "chosen-ground", secondChosen("plain", ground: "#ffcc00")) { chosen(ColoredTable(.plain), isEdited: false) },
  table("plain", "background", rows("plain", lined), slots: ["background": [["cover": "#ffcc00"]]]) { onYellow() },
  table("plain", "sections", sections("plain", lined)) { RowsTable(.plain, sections: 2, titled: true) },
  table("grouped", nil, rows("grouped", untitled)) { RowsTable(.grouped) },
  table("grouped", "sections", sections("grouped", ends)) { RowsTable(.grouped, sections: 2, titled: true) },
  table("inset-grouped", nil, rows("inset-grouped", untitled)) { RowsTable(.insetGrouped) },
  table("inset-grouped", "sections", sections("inset-grouped", ends)) { RowsTable(.insetGrouped, sections: 2, titled: true) },
]
