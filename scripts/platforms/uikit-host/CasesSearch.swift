// What a search field holds besides its words: tokens, a clear button and a scope bar.
import UIKit

private func searchField(_ change: (UISearchTextField) -> Void) -> UIView {
  let field = UISearchTextField()
  field.frame.size = CGSize(width: 320, height: field.intrinsicContentSize.height)
  change(field)
  return field
}

private func token(_ label: String, _ image: Facts? = nil) -> Facts {
  inner("chip", image.map { ["icon": [$0], "label": [label]] } ?? ["label": [label]])
}

private func searchBar(width: CGFloat, _ change: (UISearchBar) -> Void = { _ in }) -> UISearchBar {
  let bar = UISearchBar()
  bar.searchBarStyle = .minimal
  bar.placeholder = "Search"
  change(bar)
  bar.frame.size = CGSize(width: width, height: bar.sizeThatFits(CGSize(width: width, height: 0)).height)
  return bar
}

/// A search bar over the list an active search controller shows its suggestions in. The rows
/// are the controller's own, taken out of it, for its window draws nothing off the screen; the
/// bar stands where the controller put its own, whose field starts 16 points from the edge.
private func activeSearch(_ suggestions: [UISearchSuggestionItem]) -> UIView {
  UIView.setAnimationsEnabled(false)
  defer { UIView.setAnimationsEnabled(true) }
  let root = UIViewController()
  let search = UISearchController(searchResultsController: nil)
  search.searchSuggestions = suggestions
  root.navigationItem.searchController = search
  let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 400))
  window.take(drawnScene)
  window.rootViewController = UINavigationController(rootViewController: root)
  window.isHidden = false
  RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.1))
  search.isActive = true
  RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.4))
  let holder = UIView(frame: CGRect(x: 0, y: 0, width: 390, height: 180))
  let start = search.searchBar.convert(CGPoint.zero, to: window)
  guard let list = firstView(UICollectionView.self, in: window) else { return holder }
  for part in list.subviews where part is UICollectionReusableView && part.frame.minY >= 0 {
    let place = part.convert(part.bounds, to: window)
    holder.addSubview(part)
    part.frame = place.offsetBy(dx: -start.x, dy: -start.y)
  }
  let bar = searchBar(width: 390 - 2 * 8)
  bar.frame.origin.x = 8
  holder.addSubview(bar)
  kept.append(contentsOf: [search, window])
  return holder
}

private var kept: [Any] = []

private func suggestion(_ title: String, _ image: Facts? = nil) -> Facts {
  inner("list-row", variant: "suggestion", ["title": [title]].merging(image.map { ["leading": [$0]] } ?? [:]) { $1 })
}

let searchSpecs: [Spec] = [
  Spec(kind: "search-field", variant: nil, example: "text", source: "UISearchTextField()",
       make: { searchField { $0.text = "Text"; $0.clearButtonMode = .always } }),
  Spec(kind: "search-field", variant: nil, example: "tokens", source: "UISearchToken(icon:text:)",
       slots: ["tokens": [token("One"), token("Two", box(16, 12))]],
       make: {
         searchField {
           $0.tokens = [
             UISearchToken(icon: nil, text: "One"), UISearchToken(icon: blockImage(16, 12), text: "Two"),
           ]
           $0.text = "Text"
           $0.clearButtonMode = .never
         }
       }),
  Spec(kind: "search-field", variant: "bar", example: "scopes", source: "UISearchBar.scopeButtonTitles",
       slots: ["scopes": ["One", "Two"]], numbers: ["scope": 0], inset: 0,
       make: {
         searchBar(width: 320) {
           $0.scopeButtonTitles = ["One", "Two"]
           $0.showsScopeBar = true
         }
       }),
  Spec(kind: "search-field", variant: "bar", example: "icons", source: "UISearchBar.setImage(_:for:state:)",
       slots: ["icon": [box(20, 20)], "trailing": [box(16, 12)]], inset: 0,
       make: {
         searchBar(width: 320) {
           $0.showsBookmarkButton = true
           $0.setImage(blockImage(20, 20), for: .search, state: .normal)
           $0.setImage(blockImage(16, 12), for: .bookmark, state: .normal)
         }
       }),
  Spec(kind: "search-field", variant: "bar", example: "suggestions", source: "UISearchController.searchSuggestions",
       states: [["focused"]],
       slots: ["placeholder": ["Search"], "suggestions": [suggestion("Apple"), suggestion("Pear", box(20, 20))]],
       inset: 8,
       make: {
         activeSearch([
           UISearchSuggestionItem(localizedSuggestion: "Apple"),
           UISearchSuggestionItem(localizedSuggestion: "Pear", localizedDescription: nil, iconImage: blockImage(20, 20)),
         ])
       }),
]
