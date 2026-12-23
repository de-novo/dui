// UITableView in its three styles: the lines and the grounds of the rows, the titles of the
// sections, and what stands before a row while the table is edited.
import UIKit

/// A table whose rows hold a title. It leaves to UIKit whatever the application may leave.
class RowsTable: UITableView, UITableViewDataSource {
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

private func edited(_ table: RowsTable) -> RowsTable {
  table.setEditing(true, animated: false)
  table.sized()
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
private func rows(_ variant: String, _ numbers: [Facts], image: Bool = false) -> [Facts] {
  zip(["Title", "Second"], numbers).map { title, numbers in
    inner("list-row", variant: variant, ["title": [title]].merging(image ? ["leading": [box(24, 20)]] : [:]) { $1 })
      .merging(["numbers": numbers]) { $1 }
  }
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
  table("plain", "background", rows("plain", lined), slots: ["background": [["cover": "#ffcc00"]]]) { onYellow() },
  table("plain", "sections", sections("plain", lined)) { RowsTable(.plain, sections: 2, titled: true) },
  table("grouped", nil, rows("grouped", untitled)) { RowsTable(.grouped) },
  table("grouped", "sections", sections("grouped", ends)) { RowsTable(.grouped, sections: 2, titled: true) },
  table("inset-grouped", nil, rows("inset-grouped", untitled)) { RowsTable(.insetGrouped) },
  table("inset-grouped", "sections", sections("inset-grouped", ends)) { RowsTable(.insetGrouped, sections: 2, titled: true) },
]
