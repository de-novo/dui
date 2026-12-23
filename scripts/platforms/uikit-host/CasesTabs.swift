// UITabBar with a chosen item, a badge and an item that is off.
import UIKit

private func tabItem(_ title: String, _ tag: Int, badge: String? = nil, isEnabled: Bool = true) -> UITabBarItem {
  let item = UITabBarItem(title: title, image: blockImage(24, 20), tag: tag)
  item.badgeValue = badge
  item.isEnabled = isEnabled
  return item
}

private func tab(_ title: String, badge: String? = nil, state: [String] = []) -> Facts {
  var slots: [String: [Any]] = ["icon": [box(24, 20)], "label": [title]]
  if let badge { slots["badge"] = [badge] }
  return inner("tab-bar-item", state: state, slots)
}

private func tabBar(_ items: [UITabBarItem]) -> UIView {
  let bar = UITabBar()
  bar.items = items
  bar.selectedItem = items[0]
  bar.frame.size = CGSize(width: 390, height: bar.sizeThatFits(CGSize(width: 390, height: 0)).height)
  return bar
}

let tabSpecs: [Spec] = [
  Spec(kind: "tab-bar", variant: nil, source: "UITabBar()",
       slots: ["content": [tab("One", state: ["selected"]), tab("Two", badge: "3"), tab("Three", state: ["disabled"])]],
       make: { tabBar([tabItem("One", 0), tabItem("Two", 1, badge: "3"), tabItem("Three", 2, isEnabled: false)]) }),
  Spec(kind: "tab-bar", variant: nil, example: "pair", source: "UITabBar()",
       slots: ["content": [tab("One", state: ["selected"]), tab("Two", badge: "New")]],
       make: { tabBar([tabItem("One", 0), tabItem("Two", 1, badge: "New")]) }),
]
