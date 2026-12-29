// The frames that AppKit's compositional layout gives the views of the layouts in a file, for
// tools/check/examples/motion/recorders.rs. The window of each collection view is never shown.
import AppKit
typealias J = [String: Any]
let input = try! JSONSerialization.jsonObject(with: Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1]))) as! J
let view = input["view"] as! J
func num(_ v: Any?) -> CGFloat { CGFloat((v as? NSNumber)?.doubleValue ?? 0) }
func args(_ v: Any?) -> J { (v as? J)?["arguments"] as? J ?? [:] }
func kind(_ v: Any?) -> String { ((v as? J)?["type"] as? String ?? "").split(separator: ".").last.map(String.init) ?? "" }
func dimension(_ v: Any?) -> NSCollectionLayoutDimension {
  let n = num(args(v)["_"])
  switch kind(v) { case "fractionalWidth": return .fractionalWidth(n); case "fractionalHeight": return .fractionalHeight(n); case "absolute": return .absolute(n); default: return .estimated(n) }
}
func size(_ v: Any?) -> NSCollectionLayoutSize { let a = args(v); return .init(widthDimension: dimension(a["widthDimension"]), heightDimension: dimension(a["heightDimension"])) }
func spacing(_ v: Any?) -> NSCollectionLayoutSpacing? { guard v is J else { return nil }; let n = num(args(v)["_"]); return kind(v) == "flexible" ? .flexible(n) : .fixed(n) }
func insets(_ v: Any?) -> NSDirectionalEdgeInsets { let a = v as? J ?? [:]; return .init(top: num(a["top"]), leading: num(a["leading"]), bottom: num(a["bottom"]), trailing: num(a["trailing"])) }
func edges(_ v: Any?) -> NSDirectionalRectEdge { (v as? [String] ?? []).reduce(into: []) { $0.insert(["top": .top, "leading": .leading, "bottom": .bottom, "trailing": .trailing][$1]!) } }
func point(_ v: Any?) -> CGPoint { let a = v as! [Any]; return CGPoint(x: num(a[0]), y: num(a[1])) }
func anchor(_ v: Any?) -> NSCollectionLayoutAnchor {
  let a = args(v)
  if a["absoluteOffset"] != nil { return .init(edges: edges(a["edges"]), absoluteOffset: point(a["absoluteOffset"])) }
  if a["fractionalOffset"] != nil { return .init(edges: edges(a["edges"]), fractionalOffset: point(a["fractionalOffset"])) }
  return .init(edges: edges(a["edges"]))
}
func supplementary(_ v: Any) -> NSCollectionLayoutSupplementaryItem {
  let a = args(v), kind = a["elementKind"] as! String
  if a["itemAnchor"] != nil { return .init(layoutSize: size(a["layoutSize"]), elementKind: kind, containerAnchor: anchor(a["containerAnchor"]), itemAnchor: anchor(a["itemAnchor"])) }
  return .init(layoutSize: size(a["layoutSize"]), elementKind: kind, containerAnchor: anchor(a["containerAnchor"]))
}
let sides: [String: NSRectAlignment] = ["top": .top, "bottom": .bottom, "leading": .leading, "trailing": .trailing, "topLeading": .topLeading, "topTrailing": .topTrailing, "bottomLeading": .bottomLeading, "bottomTrailing": .bottomTrailing]
func boundary(_ v: Any) -> NSCollectionLayoutBoundarySupplementaryItem {
  let a = args(v), kind = a["elementKind"] as! String, side = sides[a["alignment"] as! String]!
  let one: NSCollectionLayoutBoundarySupplementaryItem = a["absoluteOffset"] == nil ? .init(layoutSize: size(a["layoutSize"]), elementKind: kind, alignment: side) : .init(layoutSize: size(a["layoutSize"]), elementKind: kind, alignment: side, absoluteOffset: point(a["absoluteOffset"]))
  if let extends = a["extendsBoundary"] as? Bool { one.extendsBoundary = extends }
  return one
}
func item(_ v: Any?) -> NSCollectionLayoutItem {
  let a = args(v), layoutSize = size(a["layoutSize"])
  let made: NSCollectionLayoutItem
  switch kind(v) {
  case "horizontal", "vertical":
    let group: NSCollectionLayoutGroup, across = kind(v) == "horizontal"
    if let list = a["subitems"] as? [Any] {
      group = across ? .horizontal(layoutSize: layoutSize, subitems: list.map(item)) : .vertical(layoutSize: layoutSize, subitems: list.map(item))
    } else {
      let inner = item(a["subitem"] ?? a["repeatingSubitem"]), count = Int(num(a["count"]))
      group = across ? .horizontal(layoutSize: layoutSize, subitem: inner, count: count) : .vertical(layoutSize: layoutSize, subitem: inner, count: count)
    }
    group.interItemSpacing = spacing(a["interItemSpacing"])
    made = group
  case "custom":
    let frames = a["itemProvider"] as! [J]
    made = NSCollectionLayoutGroup.custom(layoutSize: layoutSize) { _ in frames.map { one in
      let f = one["frame"] as! [Any]
      return .init(frame: CGRect(x: num(f[0]), y: num(f[1]), width: num(f[2]), height: num(f[3])), zIndex: Int(num(one["zIndex"])))
    } }
  default:
    made = NSCollectionLayoutItem(layoutSize: layoutSize, supplementaryItems: (a["supplementaryItems"] as? [Any] ?? []).map(supplementary))
  }
  made.contentInsets = insets(a["contentInsets"])
  if let e = a["edgeSpacing"] as? J { made.edgeSpacing = .init(leading: spacing(e["leading"]), top: spacing(e["top"]), trailing: spacing(e["trailing"]), bottom: spacing(e["bottom"])) }
  return made
}
func layout(_ v: Any?) -> NSCollectionViewCompositionalLayout {
  let a = args(v), s = args(a["section"])
  let section = NSCollectionLayoutSection(group: item(s["group"]) as! NSCollectionLayoutGroup)
  section.contentInsets = insets(s["contentInsets"])
  section.interGroupSpacing = num(s["interGroupSpacing"])
  if s["orthogonalScrollingBehavior"] != nil { section.orthogonalScrollingBehavior = .continuous }
  if let follows = s["supplementariesFollowContentInsets"] as? Bool { section.supplementariesFollowContentInsets = follows }
  section.boundarySupplementaryItems = (s["boundarySupplementaryItems"] as? [Any] ?? []).map(boundary)
  let made = NSCollectionViewCompositionalLayout(section: section)
  if let c = a["configuration"] as? J {
    let configuration = NSCollectionViewCompositionalLayoutConfiguration()
    configuration.interSectionSpacing = num(c["interSectionSpacing"])
    if c["scrollDirection"] as? String == "horizontal" { configuration.scrollDirection = .horizontal }
    configuration.boundarySupplementaryItems = (c["boundarySupplementaryItems"] as? [Any] ?? []).map(boundary)
    made.configuration = configuration
  }
  return made
}
final class Item: NSCollectionViewItem { override func loadView() { view = NSView() } }
final class Extra: NSView, NSCollectionViewElement {}
final class Source: NSObject, NSCollectionViewDataSource {
  let counts: [Int]
  init(_ counts: [Int]) { self.counts = counts }
  func numberOfSections(in _: NSCollectionView) -> Int { counts.count }
  func collectionView(_: NSCollectionView, numberOfItemsInSection section: Int) -> Int { counts[section] }
  func collectionView(_ view: NSCollectionView, itemForRepresentedObjectAt path: IndexPath) -> NSCollectionViewItem { view.makeItem(withIdentifier: .init("item"), for: path) }
  func collectionView(_ view: NSCollectionView, viewForSupplementaryElementOfKind kind: String, at path: IndexPath) -> NSView { view.makeSupplementaryView(ofKind: kind, withIdentifier: .init("extra"), for: path) }
}
_ = NSApplication.shared
NSApplication.shared.setActivationPolicy(.prohibited)
var out: J = [:]
for (name, value) in (input["cases"] as! J).sorted(by: { $0.key < $1.key }) {
  let one = value as! J
  let frame = NSRect(x: 0, y: 0, width: num(view["width"]), height: num(view["height"]))
  let list = NSCollectionView(frame: frame), source = Source((one["items"] as! [Any]).map { Int(num($0)) })
  list.collectionViewLayout = layout(one["layout"])
  list.dataSource = source
  let scroll = NSScrollView(frame: frame)
  scroll.hasVerticalScroller = false; scroll.hasHorizontalScroller = false; scroll.drawsBackground = false
  scroll.documentView = list
  let window = NSWindow(contentRect: frame, styleMask: [.borderless], backing: .buffered, defer: true)
  window.isReleasedWhenClosed = false
  window.contentView = scroll
  list.register(Item.self, forItemWithIdentifier: .init("item"))
  for kind in input["kinds"] as! [String] { list.register(Extra.self, forSupplementaryViewOfKind: kind, withIdentifier: .init("extra")) }
  list.reloadData()
  scroll.layoutSubtreeIfNeeded()
  let found = list.collectionViewLayout!.layoutAttributesForElements(in: NSRect(x: 0, y: 0, width: 2000, height: 2000))
  out[name] = found.map { one -> [Any] in
    let path = one.indexPath?.count ?? 0 > 1 ? one.indexPath : nil, f = one.frame
    let frame: [Any] = [f.minX, f.minY, f.width, f.height].map { (Double($0) * 1000).rounded() / 1000 }
    let place: [Any] = [one.representedElementKind ?? "item", path?.section ?? 0, path?.item ?? 0]
    return place + frame + [one.zIndex as Any]
  }
  withExtendedLifetime(source) {}
}
try! JSONSerialization.data(withJSONObject: out, options: [.sortedKeys, .withoutEscapingSlashes]).write(to: URL(fileURLWithPath: CommandLine.arguments[2]))
print("frames \(out.count)")
