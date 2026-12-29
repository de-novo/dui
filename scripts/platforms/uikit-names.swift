// What UIKit itself shows for the names an application writes: the title and the symbol of
// each system tab item, and the symbols of the accessories of a list cell. Prints JSON for
// tools/check/examples/motion/recorders.rs. The name of a symbol is in the description of its image.
import UIKit

struct Entry: Encodable {
  var label: String?
  var symbols: [String]
}

func symbol(of image: UIImage?) -> String? {
  guard let text = image.map({ "\($0)" }), let start = text.range(of: "symbol(system: ") else { return nil }
  return String(text[start.upperBound...].prefix { $0 != ")" })
}

/// The symbols inside a view, from its start edge to its end edge.
func symbols(in view: UIView) -> [String] {
  let own = (view as? UIImageView).flatMap { symbol(of: $0.image) }.map { [$0] } ?? []
  let inside = view.subviews.sorted { $0.convert($0.bounds, to: nil).minX < $1.convert($1.bounds, to: nil).minX }
  return own + inside.flatMap(symbols)
}

func shown(_ cell: UIView, on page: UIView) -> Entry {
  cell.frame = CGRect(x: 0, y: 0, width: 320, height: 44)
  page.addSubview(cell)
  cell.layoutIfNeeded()
  defer { cell.removeFromSuperview() }
  return Entry(symbols: symbols(in: cell))
}

let tabs: [(String, UITabBarItem.SystemItem)] = [
  ("more", .more), ("favorites", .favorites), ("featured", .featured), ("topRated", .topRated),
  ("recents", .recents), ("contacts", .contacts), ("history", .history), ("bookmarks", .bookmarks),
  ("search", .search), ("downloads", .downloads), ("mostRecent", .mostRecent), ("mostViewed", .mostViewed),
]
let cells: [(String, UITableViewCell.AccessoryType)] = [
  ("none", .none), ("disclosureIndicator", .disclosureIndicator), ("checkmark", .checkmark),
  ("detailButton", .detailButton), ("detailDisclosureButton", .detailDisclosureButton),
]

func accessories() -> [(String, UICellAccessory)] {
  [
    ("outlineDisclosure", .outlineDisclosure()), ("disclosureIndicator", .disclosureIndicator()),
    ("checkmark", .checkmark()), ("multiselect", .multiselect(displayed: .always)),
    ("popUpMenu", .popUpMenu(UIMenu(children: [UIAction(title: "One", state: .on) { _ in }]))),
  ]
}

final class Host: UIResponder, UIApplicationDelegate {
  var window: UIWindow?

  func application(_: UIApplication, didFinishLaunchingWithOptions _: [UIApplication.LaunchOptionsKey: Any]? = nil) -> Bool {
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
    let root = UIViewController()
    (window.rootViewController, window.isHidden) = (root, false)
    self.window = window
    var names: [String: [String: Entry]] = [:]
    names["tabBarItem"] = Dictionary(uniqueKeysWithValues: tabs.map { name, item in
      let entry = UITabBarItem(tabBarSystemItem: item, tag: 0)
      return (name, Entry(label: entry.title, symbols: [symbol(of: entry.image)].compactMap { $0 }))
    })
    let search = UISearchTab { _ in UIViewController() }
    names["searchTab"] = ["search": Entry(label: search.title, symbols: [symbol(of: search.image)].compactMap { $0 })]
    names["cellAccessory"] = Dictionary(uniqueKeysWithValues: cells.map { name, type in
      let cell = UITableViewCell(style: .default, reuseIdentifier: nil)
      cell.accessoryType = type
      return (name, shown(cell, on: root.view))
    })
    names["UICellAccessory"] = Dictionary(uniqueKeysWithValues: accessories().map { name, accessory in
      let cell = UICollectionViewListCell()
      cell.accessories = [accessory]
      return (name, shown(cell, on: root.view))
    })
    let encoder = JSONEncoder()
    encoder.outputFormatting = .sortedKeys
    print((try? encoder.encode(names)).map { String(decoding: $0, as: UTF8.self) } ?? "")
    exit(0)
  }
}

UIApplicationMain(CommandLine.argc, CommandLine.unsafeArgv, nil, NSStringFromClass(Host.self))
