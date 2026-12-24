// The bar at the top of a window: its three buttons, the title, and the items of a toolbar.
// AppKit lays it out in a window that is never ordered in. The bar's own material shows the
// content behind it, which only the window server can draw, so the views on it are drawn apart.
import AppKit
import SwiftUI

final class BarWindow: NSWindow {
  var isActive = false
  override var isKeyWindow: Bool { isActive }
  override var isMainWindow: Bool { isActive }
}

private final class Items: NSObject, NSToolbarDelegate {
  let items: [NSToolbarItem]
  let selectable: Bool
  init(_ items: [NSToolbarItem], selectable: Bool) { (self.items, self.selectable) = (items, selectable) }
  func toolbarSelectableItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] { selectable ? items.map(\.itemIdentifier) : [] }
  func toolbarAllowedItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] { items.map(\.itemIdentifier) }
  func toolbarDefaultItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] { items.map(\.itemIdentifier) }
  func toolbar(
    _ toolbar: NSToolbar, itemForItemIdentifier identifier: NSToolbarItem.Identifier,
    willBeInsertedIntoToolbar flag: Bool
  ) -> NSToolbarItem? { items.first { $0.itemIdentifier == identifier } }
}

struct BarCase {
  var kind = "navigation-bar"
  var source = "NSWindow.toolbar"
  var variant: String? = nil
  var name: String? = nil
  var width: CGFloat = 480
  var subtitle: String? = nil
  var items: (() -> [NSToolbarItem])? = nil
  var selected: String? = nil
  var displayMode = NSToolbar.DisplayMode.iconOnly
  /// Where a view stands in the title bar, or a SwiftUI page that makes the bar itself.
  var accessory: NSLayoutConstraint.Attribute? = nil
  var page: AnyView? = nil
  var mask: NSWindow.StyleMask = [.titled, .closable, .miniaturizable, .resizable]
  /// What else the window says of its bar.
  var says: (NSWindow) -> Void = { _ in }
  var counts: Facts = [:]
  var given: Facts = [:]
  var probes: [String: Probe] = [:]
}

/// A window with this title and toolbar, told whether it is key.
func barWindow(_ one: BarCase, _ scene: Scene) -> BarWindow {
  let window = BarWindow(
    contentRect: NSRect(x: 0, y: 0, width: one.width, height: 120),
    styleMask: one.mask, backing: .buffered, defer: true)
  window.isReleasedWhenClosed = false
  window.isActive = scene.active
  window.appearance = scene.appearance
  window.title = "Notes"
  window.subtitle = one.subtitle ?? ""
  if let items = one.items {
    let delegate = Items(items(), selectable: one.selected != nil)
    // AppKit keeps the toolbars of one identifier alike, so each window has its own.
    let toolbar = NSToolbar(identifier: .init("bar-\(keptBars.count)"))
    toolbar.delegate = delegate
    toolbar.displayMode = one.displayMode
    window.toolbar = toolbar
    toolbar.selectedItemIdentifier = one.selected.map { .init($0) }
    keptBars.append(delegate)
  }
  if let side = one.accessory {
    let controller = NSTitlebarAccessoryViewController()
    controller.view = blockView(60, 20)
    controller.layoutAttribute = side
    window.addTitlebarAccessoryViewController(controller)
  }
  if let page = one.page {
    window.styleMask.insert(.fullSizeContentView)
    window.contentViewController = NSHostingController(rootView: page.frame(width: one.width, height: 120))
    window.setContentSize(NSSize(width: one.width, height: 120))
  }
  one.says(window)
  if scene.active {
    window.becomeKey()
    window.becomeMain()
  }
  settle(window)
  keptBars.append(window)
  return window
}
private var keptBars: [AnyObject] = []

/// Lets AppKit lay out what it leaves for a later turn of the run loop.
func settle(_ window: NSWindow) {
  window.layoutIfNeeded()
  RunLoop.main.run(until: Date().addingTimeInterval(0.03))
  window.layoutIfNeeded()
}

/// Waits until nothing under `view` moves: a slider lets its knob glide to its place.
func settle(_ window: NSWindow, _ view: NSView) {
  let places = { () -> [NSRect] in
    var all: [NSRect] = []
    func visit(_ view: NSView) {
      all.append(view.frame)
      view.subviews.forEach(visit)
    }
    visit(view)
    return all
  }
  settle(window)
  for _ in 0..<40 {
    let before = places()
    settle(window)
    if places() == before { return }
  }
}

/// The bar of a window and the views that stand on it: the buttons, and what holds the title.
func stagedBar(_ window: NSWindow) -> Staged {
  let buttons: [NSView] = [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton].compactMap { window.standardWindowButton($0) }
  let bar = buttons.first?.superview ?? titleBar(of: window)
  let holders = bar.subviews.filter { !$0.isHidden && !buttons.contains($0) && (holdsText($0) || holdsItems($0)) }
  let accessories = window.titlebarAccessoryViewControllers.filter { !$0.isHidden }.map(\.view)
  return Staged(window: window, frame: bar, layers: holders + accessories + buttons + separators(in: bar))
}

/// The bar of a window without buttons: what holds its title.
private func titleBar(of window: NSWindow) -> NSView {
  let frame = window.contentView!.superview!
  let above = frame.subviews.first { $0 !== window.contentView && holdsText($0) }!
  return above.subviews.first(where: holdsText) ?? above
}

/// The line along the lower edge of a bar that has one.
private func separators(in view: NSView) -> [NSView] {
  if view.isHidden { return [] }
  if view.frame.height == 1 && view.subviews.isEmpty { return [view] }
  return view.subviews.flatMap(separators)
}

/// The items of a toolbar stand apart from the title in some styles of the bar.
private func holdsItems(_ view: NSView) -> Bool {
  view is NSButton || view.subviews.contains(where: holdsItems)
}

private func holdsText(_ view: NSView) -> Bool {
  view is NSTextField || view.subviews.contains(where: holdsText)
}

extension NSView {
  /// The view, holding the size of its frame against its window's layout.
  func sized() -> Self {
    widthAnchor.constraint(equalToConstant: frame.width).isActive = true
    heightAnchor.constraint(equalToConstant: frame.height).isActive = true
    return self
  }
}
