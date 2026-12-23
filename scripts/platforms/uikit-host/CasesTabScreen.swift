// What UITabBarController adds to a bar of tabs: an accessory above it, a search tab apart from
// it, and the sidebar an iPad shows in its place.
import SwiftUI
import UIKit

private var kept: [Any] = []

private func page(_ title: String, badge: String? = nil) -> UITab {
  let tab = UITab(title: title, image: blockImage(24, 20), identifier: title) { _ in
    let page = UIViewController()
    page.view = PageView()
    return page
  }
  tab.badgeValue = badge
  return tab
}

/// The bar of a tab bar controller, with what the controller puts beside it. Only a window with
/// a phone's traits lays both out; its container moves into the view that is drawn, as high as
/// `height` from the bottom.
private func bottomTabs(height: CGFloat, _ change: (UITabBarController) -> Void) -> UIView {
  let controller = UITabBarController()
  controller.tabs = [page("One"), page("Two")]
  let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 300))
  window.take(drawnScene)
  window.traitOverrides.horizontalSizeClass = .compact
  window.traitOverrides.userInterfaceIdiom = .phone
  window.rootViewController = controller
  window.isHidden = false
  RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.3))
  change(controller)
  RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.5))
  kept.append(contentsOf: [controller, window])
  let holder = UIView(frame: CGRect(x: 0, y: 0, width: 390, height: height))
  guard let bars = controller.tabBar.superview else { return holder }
  holder.addSubview(bars)
  bars.frame = CGRect(x: 0, y: height - 300, width: 390, height: 300)
  return holder
}

/// The first `width` points of a tab bar controller that shows its sidebar.
private func sidebar(width: CGFloat, height: CGFloat) -> UIView {
  let controller = UITabBarController()
  let group = UITabGroup(title: "Group", image: nil, identifier: "group", children: [page("Three")]) { _ in UIViewController() }
  controller.mode = .tabSidebar
  controller.tabs = [page("One"), page("Two", badge: "3"), group]
  controller.sidebar.isHidden = false
  controller.sidebar.headerContentConfiguration = titled("Header")
  controller.sidebar.footerContentConfiguration = titled("Footer")
  let bottom = UILabel()
  bottom.text = "Bottom"
  controller.sidebar.bottomBarView = bottom
  controller.traitOverrides.horizontalSizeClass = .regular
  controller.traitOverrides.verticalSizeClass = .regular
  kept.append(controller)
  let holder = UIView(frame: CGRect(x: 0, y: 0, width: width, height: height))
  holder.clipsToBounds = true
  controller.view.frame = CGRect(x: 0, y: 0, width: 1000, height: height)
  holder.addSubview(controller.view)
  return holder
}

/// The same sidebar as SwiftUI makes it, with views of the application around the rows.
private func swiftSidebar(width: CGFloat, height: CGFloat) -> UIView {
  let tabs = TabView {
    Tab { Color.clear } label: { Label { Text("One") } icon: { Image(uiImage: blockImage(24, 20)) } }
    Tab { Color.clear } label: { Label { Text("Two") } icon: { Image(uiImage: blockImage(24, 20)) } }
  }
  .tabViewStyle(.sidebarAdaptable)
  .tabViewSidebarHeader { Text("Header") }
  .tabViewSidebarBottomBar { Text("Bottom") }
  let view = hosted(tabs, size: CGSize(width: 1000, height: height))
  view.traitOverrides.horizontalSizeClass = .regular
  view.traitOverrides.verticalSizeClass = .regular
  let holder = UIView(frame: CGRect(x: 0, y: 0, width: width, height: height))
  holder.clipsToBounds = true
  holder.addSubview(view)
  return holder
}

private func titled(_ text: String) -> UIListContentConfiguration {
  var configuration = UIListContentConfiguration.cell()
  configuration.text = text
  return configuration
}

private func tab(_ title: String, state: [String] = []) -> Facts {
  inner("tab-bar-item", state: state, ["icon": [box(24, 20)], "label": [title]])
}

private func row(_ title: String, _ slots: [String: [Any]] = ["icon": [box(24, 20)]], variant: String? = nil, state: [String] = []) -> Facts {
  inner("tab-sidebar-item", variant: variant, state: state, slots.merging(["label": [title]]) { $1 })
}

let tabScreenSpecs: [Spec] = [
  Spec(kind: "tab-bar", variant: nil, example: "accessory", source: "UITabBarController.bottomAccessory",
       slots: ["content": [tab("One", state: ["selected"]), tab("Two")], "accessory": ["Playing"]],
       make: {
         bottomTabs(height: 128) {
           let label = UILabel()
           label.text = "Playing"
           $0.setBottomAccessory(UITabAccessory(contentView: label), animated: false)
         }
       }),
  Spec(kind: "tab-bar", variant: nil, example: "search", source: "UISearchTab(viewControllerProvider:)",
       slots: ["content": [tab("One", state: ["selected"]), tab("Two")], "search": [inner("tab-bar-item", variant: "search", ["icon": [box(24, 20)]])]],
       make: {
         bottomTabs(height: 72) {
           let search = UISearchTab { _ in UIViewController() }
           search.image = blockImage(24, 20)
           $0.tabs.append(search)
         }
       }),
  Spec(kind: "tab-sidebar", variant: nil, source: "UITabBarController.sidebar",
       slots: [
         "header": [row("Header", [:], variant: "header")],
         "content": [
           row("One", state: ["selected"]), row("Two", ["icon": [box(24, 20)], "badge": ["3"]]),
           row("Group", [:], variant: "section", state: ["expanded"]), row("Three"),
         ],
         "footer": [row("Footer", [:], variant: "header")], "bottom-bar": ["Bottom"],
       ],
       make: { sidebar(width: 286, height: 400) }),
  Spec(kind: "tab-sidebar", variant: "centered", source: "SwiftUI.View.tabViewSidebarHeader(content:)",
       slots: [
         "header": [inner("tab-sidebar-item", variant: "header", ["content": ["Header"]])],
         "content": [row("One", state: ["selected"]), row("Two")], "bottom-bar": ["Bottom"],
       ],
       make: { swiftSidebar(width: 286, height: 240) }),
]
