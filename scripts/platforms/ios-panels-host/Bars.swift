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

/// A bar with a value of its own from before the appearances. It has none of those.
@MainActor private func older(_ set: (UINavigationBar) -> Void) -> UIViewController {
  let controller = navigation()
  guard let bar = (controller as? UINavigationController)?.navigationBar else { return controller }
  bar.standardAppearance = UINavigationBarAppearance()
  bar.scrollEdgeAppearance = nil
  set(bar)
  return controller
}

/// A page after one with the title "Home", and the bar over both.
@MainActor private func pushed(_ change: (UINavigationBarAppearance) -> Void = { _ in }, item: (UIBarButtonItem) -> Void = { _ in }) -> UIViewController {
  let controller = navigation(change) { bar in
    let back = UIBarButtonItem(title: "Home", style: .plain, target: nil, action: nil)
    item(back)
    bar.topViewController?.navigationItem.backBarButtonItem = back
    bar.pushViewController(paper(), animated: false)
  }
  return controller
}

/// A bar whose button "Edit" is made by the case.
@MainActor private func edited(_ change: (UINavigationBarAppearance) -> Void = { _ in }, item: (UIBarButtonItem) -> Void = { _ in }) -> UIViewController {
  navigation(change) { controller in
    if let button = controller.topViewController?.navigationItem.leftBarButtonItem { item(button) }
  }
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
  PanelCase(id: "navigation-bar-standard", source: "UINavigationBar.standardAppearance", isFull: true) {
    older { $0.standardAppearance.backgroundColor = blue; $0.standardAppearance.shadowColor = .red }
  },
  PanelCase(id: "navigation-bar-item", source: "UINavigationItem.scrollEdgeAppearance", isFull: true) {
    navigation({ $0.backgroundColor = .red }) { controller in
      let own = UINavigationBarAppearance()
      own.backgroundColor = blue
      controller.topViewController?.navigationItem.scrollEdgeAppearance = own
    }
  },
  PanelCase(id: "navigation-bar-opaque-page", source: "UIBarAppearance.configureWithOpaqueBackground()", isFull: true) {
    navigation({ $0.configureWithOpaqueBackground() }) { $0.topViewController?.view.backgroundColor = blue }
  },
  PanelCase(id: "navigation-bar-older-image", source: "UINavigationBar.setBackgroundImage(_:for:)", isFull: true) { older { $0.setBackgroundImage(halves(40, 30), for: .default) } },
  PanelCase(id: "navigation-bar-older-shadow", source: "UINavigationBar.shadowImage", isFull: true) {
    older { $0.setBackgroundImage(halves(40, 30), for: .default); $0.shadowImage = halves(40, 6) }
  },
  PanelCase(id: "navigation-bar-older-tint", source: "UINavigationBar.barTintColor", isFull: true) { older { $0.barTintColor = blue } },
  PanelCase(id: "navigation-bar-back-named", source: "UINavigationItem.backBarButtonItem", isFull: true) { pushed() },
  PanelCase(id: "navigation-bar-back-named-image", source: "UINavigationBarAppearance.backIndicatorImage", isFull: true) {
    pushed({ $0.setBackIndicatorImage(halves(12, 20).withRenderingMode(.alwaysOriginal), transitionMaskImage: halves(12, 20)) })
  },
  PanelCase(id: "navigation-bar-back-ground", source: "UIBarButtonItem.setBackButtonBackgroundImage(_:for:barMetrics:)", isFull: true) {
    pushed(item: { $0.setBackButtonBackgroundImage(halves(40, 30), for: .normal, barMetrics: .default) })
  },
  PanelCase(id: "navigation-bar-button-ground", source: "UIBarButtonItem.setBackgroundImage(_:for:barMetrics:)", isFull: true) {
    edited(item: { $0.setBackgroundImage(halves(40, 30), for: .normal, barMetrics: .default) })
  },
  PanelCase(id: "navigation-bar-button-look", source: "UIBarButtonItemStateAppearance.backgroundImage", isFull: true) {
    edited({ $0.buttonAppearance.normal.backgroundImage = halves(40, 30) })
  },
  PanelCase(id: "navigation-bar-button-titles", source: "UIBarButtonItem.possibleTitles", isFull: true) { edited(item: { $0.possibleTitles = ["Edit", "A longer title"] }) },
  PanelCase(id: "navigation-bar-button-image", source: "UIBarItem.image", isFull: true) {
    edited(item: { $0.title = nil; $0.image = halves(20, 20).withRenderingMode(.alwaysOriginal) })
  },
  PanelCase(id: "navigation-bar-button-insets", source: "UIBarItem.imageInsets", isFull: true) {
    edited(item: { $0.title = nil; $0.image = halves(20, 20).withRenderingMode(.alwaysOriginal); $0.imageInsets = UIEdgeInsets(top: 6, left: 0, bottom: -6, right: 0) })
  },
  PanelCase(id: "toolbar-dark", source: "UIToolbar.barStyle", isFull: true) {
    let controller = tools()
    (controller as? UINavigationController)?.toolbar.barStyle = .black
    return controller
  },
  PanelCase(id: "toolbar-older-image", source: "UIToolbar.setBackgroundImage(_:forToolbarPosition:barMetrics:)", isFull: true) {
    let controller = tools()
    let bar = (controller as? UINavigationController)?.toolbar
    bar?.scrollEdgeAppearance = nil
    bar?.setBackgroundImage(halves(40, 30), forToolbarPosition: .any, barMetrics: .default)
    bar?.setShadowImage(halves(40, 6), forToolbarPosition: .any)
    return controller
  },
  PanelCase(id: "tab-bar-older-image", source: "UITabBar.backgroundImage", isFull: true) {
    let controller = tabs()
    let bar = (controller as? UITabBarController)?.tabBar
    bar?.scrollEdgeAppearance = nil
    bar?.backgroundImage = halves(40, 30)
    bar?.shadowImage = halves(40, 6)
    bar?.selectionIndicatorImage = halves(60, 40)
    return controller
  },
  PanelCase(id: "tab-bar-compact", source: "UITabBarItemAppearance.init(style:)", isFull: true) { tabs { $0.stackedLayoutAppearance = UITabBarItemAppearance(style: .compactInline) } },
]
