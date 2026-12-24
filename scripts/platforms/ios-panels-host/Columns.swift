// The columns of a split view and the bar of tabs of an iPad, in a window that is wide enough for them.
// An iPhone shows one column alone. The display mode is always a given one, because the usual one
// follows the width of the window.
import SwiftUI
import UIKit

private let blue = UIColor(red: 0.2, green: 0.4, blue: 1, alpha: 1)

/// A picture whose ends say where the bar puts it.
@MainActor private func square() -> UIImage {
  let size = CGSize(width: 20, height: 20)
  return UIGraphicsImageRenderer(size: size).image { $0.fill(CGRect(origin: .zero, size: size)) }.withRenderingMode(.alwaysTemplate)
}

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

@MainActor private func placed(_ mode: UITabBarController.Mode = .tabSidebar, bar: (UITabBarController) -> Void = { _ in }, page: @escaping (UIViewController) -> UIViewController = { $0 }, _ change: ([UITab]) -> Void = { _ in }) -> UIViewController {
  let controller = UITabBarController()
  controller.mode = mode
  controller.sidebar.isHidden = true
  let tabs = ["One", "Two", "Three"].map { title in UITab(title: title, image: UIImage(systemName: "star"), identifier: title) { _ in page(column(title, .systemBackground)) } }
  change(tabs)
  controller.tabs = tabs
  bar(controller)
  return controller
}

/// The page of a tab under a navigation bar, which stands in one row with the tabs.
@MainActor private func titled(_ page: UIViewController) -> UIViewController {
  page.navigationItem.leftBarButtonItem = UIBarButtonItem(title: "Edit", style: .plain, target: nil, action: nil)
  page.navigationItem.rightBarButtonItem = UIBarButtonItem(title: "Done", style: .plain, target: nil, action: nil)
  return UINavigationController(rootViewController: page)
}

/// Two columns of SwiftUI, whose side column has a title over its rows.
private struct Folders: View {
  var isSearched = false
  @State private var words = ""
  private var rows: some View { List { Text("Tea"); Text("Milk") }.navigationTitle("Drinks") }
  var body: some View {
    NavigationSplitView(columnVisibility: .constant(.all)) {
      if isSearched { rows.searchable(text: $words, placement: .sidebar) } else { rows }
    } detail: { Text("Page") }
  }
}

/// The older name of the same columns.
private struct OlderFolders: View {
  var body: some View {
    NavigationView {
      List { Text("Tea"); Text("Milk") }.navigationTitle("Drinks")
      Text("Page")
    }.navigationViewStyle(.columns)
  }
}

/// The tabs of SwiftUI with what they say about their place, in the style that can show a sidebar.
private struct PlacedTabs: View {
  var isGrouped = false
  var body: some View {
    TabView {
      Tab("One", systemImage: "star") { Text("Page") }
      if isGrouped {
        TabSection("More") {
          Tab("Two", systemImage: "star") { Text("Page") }
          Tab("Three", systemImage: "star") { Text("Page") }
        }
      } else {
        Tab("Two", systemImage: "star") { Text("Page") }.tabPlacement(.sidebarOnly)
        Tab("Three", systemImage: "star") { Text("Page") }.tabPlacement(.pinned)
        Tab("Four", systemImage: "star") { Text("Page") }
      }
    }.tabViewStyle(.sidebarAdaptable)
  }
}

private struct Tabs: View {
  var body: some View {
    TabView {
      Tab("One", systemImage: "star") { Text("Page") }
      Tab("Two", systemImage: "star") { Text("Page") }
      Tab("Three", systemImage: "star") { Text("Page") }
    }
  }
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
  PanelCase(id: "tabs-top-pinned", source: "UITab.preferredPlacement", isFull: true) { placed { $0[1].preferredPlacement = .pinned; $0[1].image = square() } },
  PanelCase(id: "tabs-top-sidebar", source: "UITab.preferredPlacement", isFull: true) { placed { $0[1].preferredPlacement = .sidebarOnly } },
  PanelCase(id: "tabs-top-plain", source: "UITabBarController.Mode.tabBar", isFull: true) { placed(.tabBar) },
  PanelCase(id: "tabs-top-usual", source: "UITabBarController.Mode.automatic", isFull: true) { placed(.automatic) },
  PanelCase(id: "tabs-top-titled", source: "UITabBarController.Mode.tabBar", isFull: true) { placed(.tabBar, page: titled) },
  PanelCase(id: "tabs-top-states", source: "UITab.badgeValue", isFull: true) { placed(.tabBar) { $0[1].badgeValue = "3"; $0[2].isEnabled = false } },
  PanelCase(id: "tabs-top-search", source: "UISearchTab", isFull: true) { placed(.tabBar, bar: { $0.tabs.append(UISearchTab { _ in column("Search", .systemBackground) }) }) },
  PanelCase(id: "tabs-top-swiftui", source: "SwiftUI.TabView", isFull: true) { UIHostingController(rootView: Tabs()) },
  PanelCase(id: "tabs-top-optional", source: "UITab.Placement.optional", isFull: true) { placed { $0[1].preferredPlacement = .optional } },
  PanelCase(id: "tabs-top-placed", source: "SwiftUI.TabContent.tabPlacement(_:)", isFull: true) { UIHostingController(rootView: PlacedTabs()) },
  PanelCase(id: "tabs-top-grouped", source: "SwiftUI.TabSection", isFull: true) { UIHostingController(rootView: PlacedTabs(isGrouped: true)) },
  PanelCase(id: "tabs-sidebar", source: "UITabBarController.Sidebar.preferredLayout", isFull: true) { placed(bar: { $0.sidebar.isHidden = false }) },
  PanelCase(id: "tabs-sidebar-tile", source: "UITabBarController.Sidebar.preferredLayout", isFull: true) { placed(bar: { $0.sidebar.preferredLayout = .tile; $0.sidebar.isHidden = false }) },
  PanelCase(id: "tabs-sidebar-overlap", source: "UITabBarController.Sidebar.preferredLayout", isFull: true) { placed(bar: { $0.sidebar.preferredLayout = .overlap; $0.sidebar.isHidden = false }) },
  PanelCase(id: "columns-titled", source: "SwiftUI.NavigationSplitView", isFull: true) { UIHostingController(rootView: Folders()) },
  PanelCase(id: "columns-older", source: "SwiftUI.NavigationViewStyle.columns", isFull: true) { UIHostingController(rootView: OlderFolders()) },
  PanelCase(id: "columns-searched", source: "SwiftUI.SearchFieldPlacement.sidebar", isFull: true) { UIHostingController(rootView: Folders(isSearched: true)) },
]
