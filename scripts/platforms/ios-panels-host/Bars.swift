// The bars around a page, with what an application gives their background: a color, a picture, a
// line under or over them, a mark behind the chosen tab.
import SwiftUI
import UIKit

private let blue = UIColor(red: 0.2, green: 0.4, blue: 1, alpha: 1)
/// A picture in two halves, so that it shows whether it is stretched or repeated.
@MainActor private func halves(_ width: CGFloat, _ height: CGFloat) -> UIImage {
  UIGraphicsImageRenderer(size: CGSize(width: width, height: height)).image { context in
    UIColor.red.setFill()
    context.fill(CGRect(x: 0, y: 0, width: width / 2, height: height))
    blue.setFill()
    context.fill(CGRect(x: width / 2, y: 0, width: width / 2, height: height))
  }
}

@MainActor private func paper() -> UIViewController {
  let page = UIViewController()
  page.view.backgroundColor = .systemBackground
  page.title = "Title"
  return page
}

/// A bar under the status bar, with a button at each end.
@MainActor private func navigation(_ change: (UINavigationBarAppearance) -> Void = { _ in }, bar: (UINavigationController) -> Void = { _ in }) -> UIViewController {
  let page = paper()
  page.navigationItem.leftBarButtonItem = UIBarButtonItem(title: "Edit", style: .plain, target: nil, action: nil)
  let controller = UINavigationController(rootViewController: page)
  let appearance = UINavigationBarAppearance()
  change(appearance)
  controller.navigationBar.standardAppearance = appearance
  controller.navigationBar.scrollEdgeAppearance = appearance
  bar(controller)
  return controller
}

@MainActor private func tools(_ change: (UIToolbarAppearance) -> Void = { _ in }) -> UIViewController {
  let page = paper()
  page.toolbarItems = [UIBarButtonItem(title: "One", style: .plain, target: nil, action: nil), .flexibleSpace(), UIBarButtonItem(title: "Two", style: .plain, target: nil, action: nil)]
  let controller = UINavigationController(rootViewController: page)
  let appearance = UIToolbarAppearance()
  change(appearance)
  controller.isToolbarHidden = false
  controller.toolbar.standardAppearance = appearance
  controller.toolbar.scrollEdgeAppearance = appearance
  return controller
}

@MainActor private func tabs(_ change: (UITabBarAppearance) -> Void = { _ in }) -> UIViewController {
  let controller = UITabBarController()
  controller.viewControllers = ["One", "Two", "Three"].map { title in
    let page = paper()
    page.tabBarItem = UITabBarItem(title: title, image: halves(20, 20).withRenderingMode(.alwaysTemplate), tag: 0)
    return page
  }
  let appearance = UITabBarAppearance()
  change(appearance)
  controller.tabBar.standardAppearance = appearance
  controller.tabBar.scrollEdgeAppearance = appearance
  return controller
}

@MainActor let barCases: [PanelCase] = [
  PanelCase(id: "navigation-bar", source: "UINavigationBar", isFull: true) { navigation() },
  PanelCase(id: "navigation-bar-opaque", source: "UIBarAppearance.configureWithOpaqueBackground()", isFull: true) { navigation { $0.configureWithOpaqueBackground() } },
  PanelCase(id: "navigation-bar-color", source: "UIBarAppearance.backgroundColor", isFull: true) { navigation { $0.backgroundColor = blue } },
  PanelCase(id: "navigation-bar-image", source: "UIBarAppearance.backgroundImage", isFull: true) { navigation { $0.backgroundImage = halves(40, 30) } },
  PanelCase(id: "navigation-bar-line", source: "UIBarAppearance.shadowColor", isFull: true) { navigation { $0.shadowColor = .red } },
  PanelCase(id: "navigation-bar-shadow", source: "UIBarAppearance.shadowImage", isFull: true) { navigation { $0.shadowImage = halves(40, 6) } },
  PanelCase(id: "navigation-bar-dark", source: "UINavigationBar.barStyle", isFull: true) { navigation(bar: { $0.navigationBar.barStyle = .black }) },
  PanelCase(id: "navigation-bar-back", source: "UINavigationBarAppearance.setBackIndicatorImage(_:transitionMaskImage:)", isFull: true) {
    navigation({ $0.setBackIndicatorImage(halves(12, 20).withRenderingMode(.alwaysOriginal), transitionMaskImage: halves(12, 20)) }, bar: { $0.pushViewController(paper(), animated: false) })
  },
  PanelCase(id: "navigation-bar-large", source: "UINavigationBar.prefersLargeTitles", isFull: true) { navigation(bar: { $0.navigationBar.prefersLargeTitles = true }) },
  PanelCase(id: "toolbar", source: "UIToolbar", isFull: true) { tools() },
  PanelCase(id: "toolbar-color", source: "UIBarAppearance.backgroundColor", isFull: true) { tools { $0.backgroundColor = blue } },
  PanelCase(id: "toolbar-image", source: "UIBarAppearance.backgroundImage", isFull: true) { tools { $0.backgroundImage = halves(40, 30) } },
  PanelCase(id: "toolbar-shadow", source: "UIBarAppearance.shadowImage", isFull: true) { tools { $0.shadowImage = halves(40, 6) } },
  PanelCase(id: "tab-bar", source: "UITabBar", isFull: true) { tabs() },
  PanelCase(id: "tab-bar-color", source: "UIBarAppearance.backgroundColor", isFull: true) { tabs { $0.backgroundColor = blue } },
  PanelCase(id: "tab-bar-image", source: "UIBarAppearance.backgroundImage", isFull: true) { tabs { $0.backgroundImage = halves(40, 30) } },
  PanelCase(id: "tab-bar-shadow", source: "UIBarAppearance.shadowImage", isFull: true) { tabs { $0.shadowImage = halves(40, 6) } },
  PanelCase(id: "tab-bar-indicator", source: "UITabBarAppearance.selectionIndicatorImage", isFull: true) { tabs { $0.selectionIndicatorImage = halves(60, 40) } },
  PanelCase(id: "tab-bar-inline", source: "UITabBarAppearance.inlineLayoutAppearance", isFull: true) { tabs { $0.stackedLayoutAppearance = UITabBarItemAppearance(style: .inline) } },
]
