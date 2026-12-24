// Values that an application sets on a part of a control: the fill of a button, the color of a token
// and of a link, the heights around the sections of a table and the room of an accessory.
import UIKit

private let red = UIColor(red: 1, green: 0, blue: 0, alpha: 1)
private let RED = "#ff0000"

/// The buttons that show a ground, each with a ground of the application.
private let fills: [Spec] = configurations.filter { !["plain", "glass", "prominent-glass"].contains($0.0) }.map { name, configuration in
  Spec(kind: "button", variant: name, example: "ground", source: "UIButton.Configuration.baseBackgroundColor", sizes: [.medium], states: pressable, numbers: ["own-ground": 1], background: RED, make: {
    var own = configuration
    own.baseBackgroundColor = red
    return button(own)
  })
}

private func tokens() -> UIView {
  let field = UISearchTextField()
  field.frame.size = CGSize(width: 320, height: field.intrinsicContentSize.height)
  field.tokens = [UISearchToken(icon: nil, text: "One")]
  field.tokenBackgroundColor = red
  field.text = "Text"
  field.clearButtonMode = .never
  return field
}

private func cancelled(_ change: (UISearchBar) -> Void = { _ in }) -> UIView {
  let bar = UISearchBar()
  (bar.placeholder, bar.showsCancelButton) = ("Search", true)
  change(bar)
  bar.frame.size = CGSize(width: 320, height: bar.sizeThatFits(CGSize(width: 320, height: 0)).height)
  return bar
}

/// A link in a text, in the colors of UIKit or in those of the application.
private func linked(_ own: Bool) -> UIView {
  let view = UITextView(frame: CGRect(x: 0, y: 0, width: 160, height: 80))
  let text = NSMutableAttributedString(string: "Alpha Beta", attributes: [.font: UIFont.systemFont(ofSize: 17), .foregroundColor: UIColor.label])
  text.addAttribute(.link, value: "https://example.com", range: NSRange(location: 6, length: 4))
  view.attributedText = text
  if own { view.linkTextAttributes = [.foregroundColor: red, .underlineStyle: NSUnderlineStyle.single.rawValue] }
  return view
}

private func words(_ example: String, _ source: String, _ link: Facts, _ own: Bool) -> Spec {
  Spec(kind: "text-area", variant: nil, example: example, source: source, frame: CGSize(width: 160, height: 80),
       ownProbes: { _ in ["link": .mark(CGRect(x: 52, y: 8, width: 40, height: 20.3), background: CGPoint(x: 100, y: 40))] },
       slots: ["text": [["text": "Alpha "], ["text": "Beta"].merging(link) { $1 }]], fontSize: 17, make: { linked(own) })
}

/// The cross at the end of a search bar, in the light of glass that a bare iPhone leaves out.
private func crossProbes(_ view: UIView) -> [String: Probe] {
  let (end, middle) = (view.bounds.width, view.bounds.midY)
  return searchBarProbes(view).merging(["cross": .mark(CGRect(x: end - 46, y: middle - 16, width: 30, height: 32), background: CGPoint(x: end - 46, y: middle - 16))]) { $1 }
}

/// Sections of a table whose titles and ends have the heights that the application gives them, and the
/// room it leaves over a title.
private func heights(_ name: String, _ style: UITableView.Style, _ header: CGFloat?, _ footer: CGFloat?, above: CGFloat? = nil) -> Spec {
  let own: [(String, CGFloat?)] = [("height", header), ("footer-height", footer), ("room-above", above)]
  let numbers = Dictionary(uniqueKeysWithValues: own.compactMap { key, value in value.map { (key, Double($0) as Any) } })
  let sections: [Facts] = (0..<2).flatMap { section -> [Facts] in
    let title = inner("list-section-header", variant: name, ["title": ["Header \(section)"]]).merging(["numbers": section > 0 ? numbers.merging(["below": 1]) { $1 } : numbers]) { $1 }
    return [title, inner("list-row", variant: name, ["title": ["Title"]]), inner("list-row", variant: name, ["title": ["Second"]])]
  }
  let example = ["heights"] + own.compactMap { key, value in value.map { key == "room-above" ? "above-\(Int($0))" : "\(Int($0))" } }
  return Spec(kind: "list", variant: name, example: example.joined(separator: "-"), source: "UITableView.sectionHeaderHeight, sectionFooterHeight, sectionHeaderTopPadding", slots: ["content": sections], make: {
    let table = RowsTable(style, sections: 2, titled: true)
    if let header { table.sectionHeaderHeight = header }
    if let footer { table.sectionFooterHeight = footer }
    if let above { table.sectionHeaderTopPadding = above }
    table.reloadData()
    table.sized()
    return table
  })
}

private typealias Options = (UICellAccessory.LayoutDimension) -> UICellAccessory

/// A cell of a list with these accessories.
private func cellWith(_ accessories: [UICellAccessory], title: String = "Title") -> UIView {
  let cell = UICollectionViewListCell(frame: CGRect(x: 0, y: 0, width: 320, height: 60))
  var content = UIListContentConfiguration.cell()
  content.text = title
  cell.contentConfiguration = content
  cell.accessories = accessories
  cell.frame.size.height = cell.systemLayoutSizeFitting(CGSize(width: 320, height: 0), withHorizontalFittingPriority: .required, verticalFittingPriority: .fittingSizeLevel).height
  return cell
}

private func customView(_ placement: UICellAccessory.Placement) -> UICellAccessory {
  let label = UILabel()
  label.text = "New"
  return .customView(configuration: .init(customView: label, placement: placement))
}

/// An accessory as the control that dui draws for it.
private func mark(_ variant: String, _ numbers: Facts = [:], _ slots: [String: [Any]] = [:]) -> Facts {
  let known = ["multiselect": rowCheck(), "reorder": inner("row-handle")]
  return (known[variant] ?? inner("row-accessory", variant: variant, slots)).merging(["numbers": numbers]) { $1 }
}
private let new = mark("view", [:], ["content": ["New"]])

/// Accessories that stand beside others, and those without a case of their own.
private func beside(_ example: String, start: [Facts] = [], end: [Facts] = [], title: String = "Title", source: String = "UICollectionViewListCell.accessories", _ make: @escaping () -> [UICellAccessory]) -> Spec {
  var slots: [String: [Any]] = ["title": [title]]
  if !start.isEmpty { slots["leading-accessory"] = start }
  if !end.isEmpty { slots["trailing"] = end }
  return Spec(kind: "list-row", variant: nil, example: example, source: source, slots: slots, make: { cellWith(make(), title: title) })
}

private let LONG = "A title that is far too long to stand beside the marks at the end of its row"

private func outline(_ style: UICellAccessory.OutlineDisclosureOptions.Style) -> UICellAccessory { .outlineDisclosure(displayed: .always, options: .init(style: style)) }

/// The arrow in the style of a cell: Mac Catalyst has it at the start, an iPhone at the end.
private let outlineInCell: Spec = {
  let source = "UICellAccessory.OutlineDisclosureOptions.style"
#if targetEnvironment(macCatalyst)
  return beside("accessories-outline-cell", start: [mark("outline", ["leading": 1])], source: source) { [outline(.cell)] }
#else
  return beside("accessories-outline-cell", end: [mark("outline")], source: source) { [outline(.cell)] }
#endif
}()

private let besides: [Spec] = [
  beside("accessories-two", end: [mark("checkmark"), mark("disclosure")]) { [.checkmark(), .disclosureIndicator()] },
  beside("accessories-three", end: [mark("label", [:], ["content": ["Two"]]), mark("checkmark"), mark("disclosure")]) { [.label(text: "Two"), .checkmark(), .disclosureIndicator()] },
  beside("accessories-long-title", end: [mark("disclosure")], title: LONG) { [.disclosureIndicator()] },
  beside("accessories-detail", end: [mark("detail")]) { [.detail()] },
  beside("accessories-pop-up", end: [mark("pop-up")]) { [.popUpMenu(UIMenu(children: [UIAction(title: "One", state: .on) { _ in }]))] },
  beside("accessories-view", end: [new]) { [customView(.trailing())] },
  beside("accessories-view-before", end: [new, mark("disclosure")]) { [customView(.trailing()), .disclosureIndicator()] },
  beside("accessories-view-first", start: [new.merging(["numbers": ["leading": 1]]) { $1 }]) { [customView(.leading())] },
  beside("accessories-start-two", start: [mark("delete"), mark("multiselect")]) { [.delete(displayed: .always), .multiselect(displayed: .always)] },
  outlineInCell,
  beside("accessories-outline-header", end: [mark("outline")], source: "UICellAccessory.OutlineDisclosureOptions.style") { [outline(.header)] },
]

/// Each accessory in the room that the application keeps for it. The outline stands at its end, as in the
/// style of a header, on every system.
private let ends: [(String, String, isFirst: Bool, Options)] = [
  ("disclosure", "DisclosureIndicatorOptions", false, { .disclosureIndicator(options: .init(reservedLayoutWidth: $0)) }),
  ("checkmark", "CheckmarkOptions", false, { .checkmark(options: .init(reservedLayoutWidth: $0)) }),
  ("detail", "DetailOptions", false, { .detail(options: .init(reservedLayoutWidth: $0)) }),
  ("multiselect", "MultiselectOptions", true, { .multiselect(displayed: .always, options: .init(reservedLayoutWidth: $0)) }),
  ("delete", "DeleteOptions", true, { .delete(displayed: .always, options: .init(reservedLayoutWidth: $0)) }),
  ("insert", "InsertOptions", true, { .insert(displayed: .always, options: .init(reservedLayoutWidth: $0)) }),
  ("reorder", "ReorderOptions", false, { .reorder(displayed: .always, options: .init(reservedLayoutWidth: $0)) }),
  ("outline", "OutlineDisclosureOptions", false, { .outlineDisclosure(displayed: .always, options: .init(style: .header, reservedLayoutWidth: $0)) }),
  ("label", "LabelOptions", false, { .label(text: "Two", displayed: .always, options: .init(reservedLayoutWidth: $0)) }),
]
private let reserved: [Spec] = ends.flatMap { name, source, isFirst, make in
  let widths: [(String, Facts, UICellAccessory.LayoutDimension)] = [("wide", ["reserved": 60], .custom(60)), ("actual", ["own-width": 1], .actual), ("standard", ["reserved": 24], .standard)]
  return widths.map { example, numbers, width in
    let shown = [mark(name, numbers, name == "label" ? ["content": ["Two"]] : [:])]
    return beside("reserved-\(name)-\(example)", start: isFirst ? shown : [], end: isFirst ? [] : shown, source: "UICellAccessory.\(source).reservedLayoutWidth") { [make(width)] }
  }
}

let setValueSpecs: [Spec] = fills + [
  Spec(kind: "search-field", variant: nil, example: "token-ground", source: "UISearchTextField.tokenBackgroundColor",
       slots: ["tokens": [inner("chip", ["label": ["One"]]).merging(["given": ["background": RED]]) { $1 }]], make: { tokens() }),
  Spec(kind: "search-field", variant: "bar", example: "cancel", source: "UISearchBar.showsCancelButton", ownProbes: crossProbes, slots: ["placeholder": ["Search"]], numbers: ["cancel": 1], inset: 0, make: { cancelled() }),
  Spec(kind: "search-field", variant: "bar", example: "cancel-minimal", source: "UISearchBar.showsCancelButton", ownProbes: crossProbes, slots: ["placeholder": ["Search"]], numbers: ["cancel": 1, "minimal": 1], inset: 0,
       make: { cancelled { $0.searchBarStyle = .minimal } }),
  words("link", "NSAttributedString.Key.link", ["link": 1], false),
  words("link-own", "UITextView.linkTextAttributes", ["color": RED, "underline": 1], true),
  heights("plain", .plain, 50, nil), heights("plain", .plain, 50, 40), heights("plain", .plain, nil, nil, above: 6), heights("grouped", .grouped, nil, nil, above: 6), heights("grouped", .grouped, 60, 40), heights("inset-grouped", .insetGrouped, 60, 40),
] + besides + reserved
