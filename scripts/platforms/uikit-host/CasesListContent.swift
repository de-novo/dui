// The rows of a list by the looks UIKit names for their content and their ground, one text
// beside the other, and a row that stands further in.
import UIKit

private typealias Content = UIListContentConfiguration
private typealias Ground = UIBackgroundConfiguration

private func fitted(_ cell: UICollectionViewListCell) -> UIView {
  cell.frame.size.height = cell.systemLayoutSizeFitting(
    CGSize(width: 320, height: 0), withHorizontalFittingPriority: .required, verticalFittingPriority: .fittingSizeLevel
  ).height
  return cell
}

private func cell(_ content: Content, detail: String? = "Detail", image: Bool = false, _ change: (UICollectionViewListCell) -> Void = { _ in }) -> UIView {
  let cell = UICollectionViewListCell(frame: CGRect(x: 0, y: 0, width: 320, height: 60))
  var content = content
  (content.text, content.secondaryText) = ("Title", detail)
  if image { content.image = blockImage(24, 20) }
  cell.contentConfiguration = content
  change(cell)
  return fitted(cell)
}

private let contents: [(String, String, Content)] = [
  ("header", "header", .header()), ("footer", "footer", .footer()),
  ("plain-header", "plainHeader", .plainHeader()), ("plain-footer", "plainFooter", .plainFooter()),
  ("grouped-header", "groupedHeader", .groupedHeader()), ("grouped-footer", "groupedFooter", .groupedFooter()),
  ("prominent-inset-grouped-header", "prominentInsetGroupedHeader", .prominentInsetGroupedHeader()),
  ("extra-prominent-inset-grouped-header", "extraProminentInsetGroupedHeader", .extraProminentInsetGroupedHeader()),
  ("sidebar-cell", "sidebarCell", .sidebarCell()), ("sidebar-subtitle-cell", "sidebarSubtitleCell", .sidebarSubtitleCell()),
  ("accompanied-sidebar-cell", "accompaniedSidebarCell", .accompaniedSidebarCell()),
  ("accompanied-sidebar-subtitle-cell", "accompaniedSidebarSubtitleCell", .accompaniedSidebarSubtitleCell()),
  ("sidebar-header", "sidebarHeader", .sidebarHeader()),
]

private func row(_ example: String, _ source: String, _ slots: [String: [Any]] = [:], numbers: Facts = [:], states: [[String]] = [[]], _ make: @escaping () -> UIView) -> Spec {
  Spec(kind: "list-row", variant: nil, example: example, source: source, states: states,
       slots: ["title": ["Title"]].merging(slots) { $1 }, numbers: numbers, make: make)
}

/// Every content alone, and with both a picture and a second text.
private let contentSpecs: [Spec] = contents.flatMap { name, factory, content in
  let (source, numbers) = ("UIListContentConfiguration.\(factory)()", ["content-\(name)": 1])
  return [
    row(name, source, numbers: numbers) { cell(content, detail: nil) },
    row("\(name)-full", source, ["leading": [box(24, 20)], "supporting-text": ["Detail"]], numbers: numbers) { cell(content, image: true) },
  ]
}

private func beside(_ content: Content, _ isBeside: Bool) -> Content {
  var content = content
  content.prefersSideBySideTextAndSecondaryText = isBeside
  return content
}

private let besideSpecs: [Spec] = [
  row("side-by-side", "UIListContentConfiguration.prefersSideBySideTextAndSecondaryText", ["supporting-text": ["Detail"]], numbers: ["content-cell": 1, "side-by-side": 1]) { cell(beside(.cell(), true)) },
  row("side-by-side-subtitle", "UIListContentConfiguration.prefersSideBySideTextAndSecondaryText", ["supporting-text": ["Detail"]], numbers: ["content-subtitle-cell": 1, "side-by-side": 1]) { cell(beside(.subtitleCell(), true)) },
  row("cell-full", "UIListContentConfiguration.cell()", ["leading": [box(24, 20)], "supporting-text": ["Detail"]], numbers: ["content-cell": 1]) { cell(.cell(), image: true) },
  row("subtitle-full", "UIListContentConfiguration.subtitleCell()", ["leading": [box(24, 20)], "supporting-text": ["Detail"]], numbers: ["content-subtitle-cell": 1]) { cell(.subtitleCell(), image: true) },
  row("value-full", "UIListContentConfiguration.valueCell()", ["leading": [box(24, 20)], "supporting-text": ["Detail"]], numbers: ["content-value-cell": 1]) { cell(.valueCell(), image: true) },
  row("value-below", "UIListContentConfiguration.valueCell()", ["supporting-text": ["Detail"]], numbers: ["content-value-cell": 1, "stacked": 1]) { cell(beside(.valueCell(), false)) },
]

private let grounds: [(String, String, [String: Int], Ground)] = [
  ("clear", "clear", ["background-clear": 1], .clear()), ("plain", "listPlainCell", ["background-plain": 1], .listPlainCell()),
  ("grouped", "listGroupedCell", ["background-grouped": 1], .listGroupedCell()),
  ("grouped-header", "listGroupedHeaderFooter", ["background-clear": 1], .listGroupedHeaderFooter()),
  ("sidebar", "listSidebarCell", ["background-sidebar": 1], .listSidebarCell()),
  ("sidebar-header", "listSidebarHeader", ["background-clear": 1], .listSidebarHeader()),
]

private let groundSpecs: [Spec] = grounds.map { name, factory, numbers, ground in
  row("background-\(name)", "UIBackgroundConfiguration.\(factory)()", numbers: numbers, states: [[], ["selected"], ["pressed"]]) {
    cell(.cell(), detail: nil) { $0.backgroundConfiguration = ground }
  }
}

private let indentSpecs: [Spec] = [
  row("indented", "UICollectionViewListCell.indentationLevel", ["leading": [box(24, 20)]], numbers: ["indent": 20]) { cell(.cell(), detail: nil, image: true) { $0.indentationLevel = 2 } },
  row("indented-wide", "UICollectionViewListCell.indentationWidth", numbers: ["indent": 60]) { cell(.cell(), detail: nil) { ($0.indentationLevel, $0.indentationWidth) = (2, 30) } },
  row("indented-accessory", "UICollectionViewListCell.indentsAccessories", ["leading-accessory": [rowCheck()]], numbers: ["chevron": 1]) { cell(.cell(), detail: nil) { ($0.indentationLevel, $0.accessories) = (2, [.multiselect(displayed: .always), .disclosureIndicator()]) } },
  row("indented-content", "UICollectionViewListCell.indentsAccessories", ["leading-accessory": [rowCheck()]], numbers: ["indent": 20, "chevron": 1]) { cell(.cell(), detail: nil) { ($0.indentationLevel, $0.indentsAccessories, $0.accessories) = (2, false, [.multiselect(displayed: .always), .disclosureIndicator()]) } },
]

/// The circle before a row while several can be chosen, with a check once the row is.
func rowCheck(isOn: Bool = false, variant: String? = nil) -> Facts { inner("row-check", variant: variant, state: isOn ? ["selected"] : []) }

/// What a cell shows before and after its content while the user edits the list.
private let editSpecs: [Spec] = [
  row("choose", "UICellAccessory.multiselect(displayed:options:)", ["leading-accessory": [rowCheck()]]) { cell(.cell(), detail: nil) { $0.accessories = [.multiselect(displayed: .always)] } },
  row("choose-on", "UICellAccessory.multiselect(displayed:options:)", ["leading-accessory": [rowCheck(isOn: true)]], states: [["selected"]]) { cell(.cell(), detail: nil) { $0.accessories = [.multiselect(displayed: .always)] } },
  row("reorder", "UICellAccessory.reorder(displayed:options:)", ["trailing": [inner("row-handle")]]) { cell(.cell(), detail: nil) { $0.accessories = [.reorder(displayed: .always)] } },
]

let listContentSpecs: [Spec] = contentSpecs + besideSpecs + groundSpecs + indentSpecs + editSpecs

/// What UIKit answers about the room in a cell: around its content, and between the parts of it.
func listCellFacts(_ cell: UICollectionViewListCell) -> Facts {
  guard let content = cell.contentConfiguration as? UIListContentConfiguration else { return [:] }
  let margins = content.directionalLayoutMargins
  return [
    "margins": ["top": number(margins.top), "leading": number(margins.leading), "bottom": number(margins.bottom), "trailing": number(margins.trailing)],
    "imageToText": number(content.imageToTextPadding), "textBeside": number(content.textToSecondaryTextHorizontalPadding),
    "textBelow": number(content.textToSecondaryTextVerticalPadding),
  ]
}
