// The columns of a split view and the bar of tabs of an iPad, in a window that is wide enough for them.
// An iPhone shows one column alone. The display mode is always a given one, because the usual one
// follows the width of the window.
import UIKit

private let blue = UIColor(red: 0.2, green: 0.4, blue: 1, alpha: 1)

@MainActor private func column(_ title: String, _ color: UIColor?) -> UIViewController {
  let page = UIViewController()
  page.title = title
  if let color { page.view.backgroundColor = color }
  return page
}

@MainActor private func split(_ style: UISplitViewController.Style = .doubleColumn, _ mode: UISplitViewController.DisplayMode = .oneBesideSecondary, _ change: (UISplitViewController) -> Void = { _ in }) -> UIViewController {
  let controller = UISplitViewController(style: style)
  controller.setViewController(column("First", nil), for: .primary)
  if style == .tripleColumn { controller.setViewController(column("Middle", nil), for: .supplementary) }
  controller.setViewController(column("Page", .systemBackground), for: .secondary)
  controller.preferredDisplayMode = mode
  change(controller)
  return controller
}

@MainActor private func placed(_ change: ([UITab]) -> Void = { _ in }) -> UIViewController {
  let controller = UITabBarController()
  controller.mode = .tabSidebar
  controller.sidebar.isHidden = true
  let tabs = ["One", "Two", "Three"].map { title in UITab(title: title, image: UIImage(systemName: "star"), identifier: title) { _ in column(title, .systemBackground) } }
  change(tabs)
  controller.tabs = tabs
  return controller
}

@MainActor let columnCases: [PanelCase] = [
  PanelCase(id: "columns", source: "UISplitViewController.DisplayMode.oneBesideSecondary", isFull: true) { split() },
  PanelCase(id: "columns-hidden", source: "UISplitViewController.DisplayMode.secondaryOnly", isFull: true) { split(.doubleColumn, .secondaryOnly) },
  PanelCase(id: "columns-over", source: "UISplitViewController.DisplayMode.oneOverSecondary", isFull: true) { split(.doubleColumn, .oneOverSecondary) },
  PanelCase(id: "columns-overlay", source: "UISplitViewController.preferredSplitBehavior", isFull: true) { split(.doubleColumn, .oneOverSecondary) { $0.preferredSplitBehavior = .overlay } },
  PanelCase(id: "columns-displace", source: "UISplitViewController.preferredSplitBehavior", isFull: true) { split(.doubleColumn, .oneBesideSecondary) { $0.preferredSplitBehavior = .displace } },
  PanelCase(id: "columns-end", source: "UISplitViewController.primaryEdge", isFull: true) { split { $0.primaryEdge = .trailing } },
  PanelCase(id: "columns-plain", source: "UISplitViewController.primaryBackgroundStyle", isFull: true) { split { $0.primaryBackgroundStyle = .none } },
  PanelCase(id: "columns-sidebar", source: "UISplitViewController.primaryBackgroundStyle", isFull: true) { split { $0.primaryBackgroundStyle = .sidebar } },
  PanelCase(id: "columns-no-button", source: "UISplitViewController.displayModeButtonVisibility", isFull: true) { split { $0.displayModeButtonVisibility = .never } },
  PanelCase(id: "columns-hidden-no-button", source: "UISplitViewController.displayModeButtonVisibility", isFull: true) { split(.doubleColumn, .secondaryOnly) { $0.displayModeButtonVisibility = .never } },
  PanelCase(id: "columns-three", source: "UISplitViewController.init(style:)", isFull: true) { split(.tripleColumn, .twoBesideSecondary) },
  PanelCase(id: "columns-three-one", source: "UISplitViewController.init(style:)", isFull: true) { split(.tripleColumn, .oneBesideSecondary) },
  PanelCase(id: "columns-three-button", source: "UISplitViewController.showsSecondaryOnlyButton", isFull: true) { split(.tripleColumn, .oneBesideSecondary) { $0.showsSecondaryOnlyButton = true } },
  PanelCase(id: "columns-wide", source: "UISplitViewController.preferredPrimaryColumnWidth", isFull: true) { split { $0.preferredPrimaryColumnWidth = 250 } },
  PanelCase(id: "tabs-top", source: "UITabBarController.mode", isFull: true) { placed() },
  PanelCase(id: "tabs-top-pinned", source: "UITab.preferredPlacement", isFull: true) { placed { $0[1].preferredPlacement = .pinned } },
  PanelCase(id: "tabs-top-sidebar", source: "UITab.preferredPlacement", isFull: true) { placed { $0[1].preferredPlacement = .sidebarOnly } },
]
