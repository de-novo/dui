// Values that an application sets on a part of a control: the fill of a button, the color of a token
// and of a link, the heights around the sections of a table and the room of an accessory.
import UIKit

private let red = UIColor(red: 1, green: 0, blue: 0, alpha: 1)
private let RED = "#ff0000"

/// The buttons that show a ground, each with a ground of the application.
private let fills: [Spec] = configurations.filter { !["plain", "glass", "prominent-glass"].contains($0.0) }.map { name, configuration in
  Spec(kind: "button", variant: name, example: "ground", source: "UIButton.Configuration.baseBackgroundColor", sizes: [.medium], states: pressable, background: RED, make: {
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
  let text = NSMutableAttributedString(string: "Alpha Beta", attributes: [.font: UIFont.systemFont(ofSize: 17)])
  text.addAttribute(.link, value: "https://example.com", range: NSRange(location: 6, length: 4))
  view.attributedText = text
  if own { view.linkTextAttributes = [.foregroundColor: red, .underlineStyle: NSUnderlineStyle.single.rawValue] }
  return view
}

private func words(_ example: String, _ source: String, _ link: Facts, _ own: Bool) -> Spec {
  Spec(kind: "text-area", variant: nil, example: example, source: source, frame: CGSize(width: 160, height: 80),
       slots: ["text": [["text": "Alpha "], ["text": "Beta"].merging(link) { $1 }]], fontSize: 17, make: { linked(own) })
}

/// Sections of a table whose titles and ends have the heights that the application gives them.
private func heights(_ name: String, _ style: UITableView.Style, _ header: CGFloat?, _ footer: CGFloat?) -> Spec {
  let sections: [Facts] = (0..<2).flatMap { section -> [Facts] in
    let title = inner("list-section-header", variant: name, ["title": ["Header \(section)"]]).merging(["given": ["height": header.map { Double($0) } as Any?].compactMapValues { $0 }]) { $1 }
    return [title, inner("list-row", variant: name, ["title": ["Title"]]), inner("list-row", variant: name, ["title": ["Second"]])]
  }
  return Spec(kind: "list", variant: name, example: ["heights", header.map { "\(Int($0))" }, footer.map { "\(Int($0))" }].compactMap { $0 }.joined(separator: "-"),
              source: "UITableView.sectionHeaderHeight, sectionFooterHeight", slots: ["content": sections], make: {
                let table = RowsTable(style, sections: 2, titled: true)
                if let header { table.sectionHeaderHeight = header }
                if let footer { table.sectionFooterHeight = footer }
                table.reloadData()
                table.sized()
                return table
              })
}

private typealias Options = (UICellAccessory.LayoutDimension) -> UICellAccessory

/// An accessory in the room that the application keeps for it.
private func reserved(_ example: String, _ source: String, _ numbers: Facts, _ width: UICellAccessory.LayoutDimension, _ make: @escaping Options) -> Spec {
  Spec(kind: "list-row", variant: nil, example: "reserved-\(example)", source: "UICellAccessory.\(source).reservedLayoutWidth", slots: ["title": ["Title"]], numbers: numbers, make: {
    let cell = UICollectionViewListCell(frame: CGRect(x: 0, y: 0, width: 320, height: 60))
    var content = UIListContentConfiguration.cell()
    content.text = "Title"
    cell.contentConfiguration = content
    cell.accessories = [make(width)]
    cell.frame.size.height = cell.systemLayoutSizeFitting(CGSize(width: 320, height: 0), withHorizontalFittingPriority: .required, verticalFittingPriority: .fittingSizeLevel).height
    return cell
  })
}

private let ends: [(String, String, Options)] = [
  ("disclosure", "DisclosureIndicatorOptions", { .disclosureIndicator(options: .init(reservedLayoutWidth: $0)) }),
  ("checkmark", "CheckmarkOptions", { .checkmark(options: .init(reservedLayoutWidth: $0)) }),
  ("multiselect", "MultiselectOptions", { .multiselect(displayed: .always, options: .init(reservedLayoutWidth: $0)) }),
  ("delete", "DeleteOptions", { .delete(displayed: .always, options: .init(reservedLayoutWidth: $0)) }),
  ("insert", "InsertOptions", { .insert(displayed: .always, options: .init(reservedLayoutWidth: $0)) }),
  ("reorder", "ReorderOptions", { .reorder(displayed: .always, options: .init(reservedLayoutWidth: $0)) }),
  ("outline", "OutlineDisclosureOptions", { .outlineDisclosure(displayed: .always, options: .init(reservedLayoutWidth: $0)) }),
  ("label", "LabelOptions", { .label(text: "Two", displayed: .always, options: .init(reservedLayoutWidth: $0)) }),
]

let setValueSpecs: [Spec] = fills + [
  Spec(kind: "button", variant: "glass", example: "clear", source: "UIButton.Configuration.clearGlass()", sizes: [.medium], states: pressable, numbers: ["clear": 1], make: { button(.clearGlass()) }),
  Spec(kind: "button", variant: "prominent-glass", example: "clear", source: "UIButton.Configuration.prominentClearGlass()", sizes: [.medium], states: pressable, numbers: ["clear": 1], make: { button(.prominentClearGlass()) }),
  Spec(kind: "search-field", variant: nil, example: "token-ground", source: "UISearchTextField.tokenBackgroundColor",
       slots: ["tokens": [inner("chip", ["label": ["One"]]).merging(["given": ["background": RED]]) { $1 }]], make: { tokens() }),
  Spec(kind: "search-field", variant: "bar", example: "cancel", source: "UISearchBar.showsCancelButton", slots: ["placeholder": ["Search"]], numbers: ["cancel": 1], inset: 0, make: { cancelled() }),
  Spec(kind: "search-field", variant: "bar", example: "cancel-minimal", source: "UISearchBar.showsCancelButton", slots: ["placeholder": ["Search"]], numbers: ["cancel": 1, "minimal": 1], inset: 0,
       make: { cancelled { $0.searchBarStyle = .minimal } }),
  words("link", "NSAttributedString.Key.link", ["link": 1], false),
  words("link-own", "UITextView.linkTextAttributes", ["color": RED, "underline": 1], true),
  heights("plain", .plain, 50, nil), heights("plain", .plain, 50, 40), heights("grouped", .grouped, 60, 40), heights("inset-grouped", .insetGrouped, 60, 40),
] + ends.flatMap { name, source, make in
  [reserved("\(name)-wide", source, [name: 1, "reserved": 60], .custom(60), make), reserved("\(name)-actual", source, [name: 1, "reserved": 0], .actual, make),
   reserved("\(name)-standard", source, [name: 1], .standard, make)]
}
