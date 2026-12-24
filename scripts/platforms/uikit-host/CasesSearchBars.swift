// The styles of a search bar, and the pictures an application puts behind its parts.
import UIKit

/// A plain picture in its own color, which UIKit stretches where it needs to.
func plate(_ red: CGFloat, _ green: CGFloat, _ blue: CGFloat, _ size: CGSize = CGSize(width: 20, height: 20)) -> UIImage {
  UIGraphicsImageRenderer(size: size).image { context in
    UIColor(red: red, green: green, blue: blue, alpha: 1).setFill()
    context.fill(CGRect(origin: .zero, size: size))
  }.withRenderingMode(.alwaysOriginal)
}

private func bar(_ change: (UISearchBar) -> Void) -> UIView {
  let bar = UISearchBar()
  bar.placeholder = "Search"
  change(bar)
  bar.frame.size = CGSize(width: 320, height: bar.sizeThatFits(CGSize(width: 320, height: 0)).height)
  return bar
}

private func scoped(_ bar: UISearchBar) {
  bar.scopeButtonTitles = ["One", "Two"]
  bar.showsScopeBar = true
}

/// The colors of the bar beside its field, inside the field, and of the scope bar: beside it, behind
/// the chosen and the other scope, and between the two.
private func partsOfBar(_ view: UIView) -> [String: Probe] {
  let middle = view.bounds.midX
  var probes: [String: Probe] = [
    "bar": .color(CGPoint(x: 2, y: 20)), "bottom": .color(CGPoint(x: middle, y: view.bounds.maxY - 0.5)), "top": .color(CGPoint(x: 2, y: 0.25)),
  ]
  if let field = (view as? UISearchBar)?.searchTextField {
    let frame = field.convert(field.bounds, to: view)
    probes["fill"] = .color(CGPoint(x: frame.midX, y: frame.midY))
    probes["corner"] = .color(CGPoint(x: frame.minX + 1, y: frame.minY + 1))
    probes["magnifier"] = .markOnFill(CGRect(x: frame.minX + 10, y: frame.minY + 3, width: 27, height: frame.height - 6))
  }
  guard let one = labelFrame("One", in: view), let two = labelFrame("Two", in: view) else { return probes }
  probes["scopes"] = .color(CGPoint(x: 2, y: one.midY))
  probes["chosen"] = .color(CGPoint(x: one.minX - 6, y: one.midY))
  probes["other"] = .color(CGPoint(x: two.maxX + 6, y: two.midY))
  probes["between"] = .extent(CGPoint(x: (one.midX + two.midX) / 2, y: one.midY))
  return probes
}

/// A block that fills the place it is in, as UIKit stretches a picture.
private func filling(_ slot: String, _ color: String) -> [String: [Any]] { [slot: [["box": ["color": color]]]] }

private func barSpec(_ example: String, _ source: String, numbers: Facts = [:], scopes: Bool = false, slots: [String: [Any]] = [:], _ change: @escaping (UISearchBar) -> Void) -> Spec {
  Spec(kind: "search-field", variant: "bar", example: example, source: "UISearchBar.\(source)", ownProbes: partsOfBar,
       slots: ["placeholder": ["Search"]].merging(scopes ? ["scopes": ["One", "Two"]] : [:]) { $1 }.merging(slots) { $1 },
       numbers: numbers.merging(scopes ? ["scope": 0] : [:]) { $1 }, inset: 0,
       make: {
         bar {
           if scopes { scoped($0) }
           change($0)
         }
       })
}

let searchBarSpecs: [Spec] = [
  barSpec("default", "searchBarStyle default") { $0.searchBarStyle = .default },
  barSpec("prominent", "searchBarStyle prominent") { $0.searchBarStyle = .prominent },
  barSpec("minimal", "searchBarStyle minimal", numbers: ["minimal": 1]) { $0.searchBarStyle = .minimal },
  barSpec("dark", "barStyle black", numbers: ["dark": 1]) { $0.barStyle = .black },
  barSpec("dark-minimal", "barStyle black, searchBarStyle minimal", numbers: ["dark": 1, "minimal": 1]) { ($0.barStyle, $0.searchBarStyle) = (.black, .minimal) },
  barSpec("opaque", "isTranslucent", numbers: ["opaque": 1]) { $0.isTranslucent = false },
  barSpec("opaque-scopes", "isTranslucent, scopeButtonTitles", numbers: ["opaque": 1], scopes: true) { $0.isTranslucent = false },
  barSpec("tinted", "barTintColor", slots: filling("bar-tint", "#ff0000")) { $0.barTintColor = .red },
  barSpec("tinted-opaque", "barTintColor, isTranslucent", numbers: ["opaque": 1], slots: filling("bar-tint", "#ff0000")) { ($0.barTintColor, $0.isTranslucent) = (.red, false) },
  barSpec("background", "backgroundImage", slots: filling("bar-background", "#ff9900")) { $0.backgroundImage = plate(1, 0.6, 0) },
  barSpec("background-scopes", "backgroundImage, scopeButtonTitles", scopes: true, slots: filling("bar-background", "#ff9900")) { $0.backgroundImage = plate(1, 0.6, 0) },
  barSpec("background-for", "setBackgroundImage(_:for:barMetrics:)", slots: filling("bar-background", "#ff9900")) { $0.setBackgroundImage(plate(1, 0.6, 0), for: .any, barMetrics: .default) },
  barSpec("background-minimal", "backgroundImage, searchBarStyle minimal", numbers: ["minimal": 1], slots: filling("bar-background", "#ff9900")) { ($0.searchBarStyle, $0.backgroundImage) = (.minimal, plate(1, 0.6, 0)) },
  barSpec("field-background", "setSearchFieldBackgroundImage(_:for:)", slots: filling("field-background", "#009966")) { $0.setSearchFieldBackgroundImage(plate(0, 0.6, 0.4), for: .normal) },
  barSpec("field-background-tall", "setSearchFieldBackgroundImage(_:for:)", slots: filling("field-background", "#009966")) { $0.setSearchFieldBackgroundImage(plate(0, 0.6, 0.4, CGSize(width: 20, height: 50)), for: .normal) },
  barSpec("scopes-prominent", "scopeButtonTitles", scopes: true) { _ in },
  barSpec("scopes-background", "scopeBarBackgroundImage", scopes: true, slots: filling("scopes-background", "#ff9900")) { $0.scopeBarBackgroundImage = plate(1, 0.6, 0) },
  barSpec("scope-buttons", "setScopeBarButtonBackgroundImage(_:for:)", numbers: ["bare-scopes": 1], scopes: true) {
    $0.setScopeBarButtonBackgroundImage(plate(0.8, 0.9, 1), for: .normal)
    $0.setScopeBarButtonBackgroundImage(plate(1, 0.6, 0), for: .selected)
  },
  barSpec("scope-divider", "setScopeBarButtonDividerImage(_:forLeftSegmentState:rightSegmentState:)", numbers: ["bare-scopes": 1, "scope-divider": 6], scopes: true) {
    $0.setScopeBarButtonBackgroundImage(plate(0.8, 0.9, 1), for: .normal)
    $0.setScopeBarButtonDividerImage(plate(0.8, 0, 0.4, CGSize(width: 6, height: 20)), forLeftSegmentState: .normal, rightSegmentState: .normal)
  },
  barSpec("scope-divider-alone", "setScopeBarButtonDividerImage(_:forLeftSegmentState:rightSegmentState:)", numbers: ["scope-divider": 6], scopes: true) {
    $0.setScopeBarButtonDividerImage(plate(0.8, 0, 0.4, CGSize(width: 6, height: 20)), forLeftSegmentState: .normal, rightSegmentState: .normal)
  },
]
