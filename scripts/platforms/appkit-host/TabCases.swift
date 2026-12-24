// Tab views: the segments that choose a page, over the edge of the box that holds the page.
import AppKit
import SwiftUI

private struct TabCase {
  var variant: String? = nil
  var type: NSTabView.TabType = .topTabsBezelBorder
  var size: NSControl.ControlSize = .regular
  var selected = 1
  /// SwiftUI makes the tab view.
  var swiftUI = false
  var area = NSSize(width: 246, height: 124)
}

private let titles = ["One", "Two", "Three"]

private final class Page: NSView {
  override var isFlipped: Bool { true }
}

private func tabView(_ one: TabCase) -> NSTabView {
  let view = NSTabView()
  view.tabViewType = one.type
  view.controlSize = one.size
  view.font = NSFont.systemFont(ofSize: NSFont.systemFontSize(for: one.size))
  for title in titles {
    let item = NSTabViewItem(identifier: title)
    item.label = title
    let page = Page()
    page.addSubview(blockView(40, 20))
    item.view = page
    view.addTabViewItem(item)
  }
  view.selectTabViewItem(at: one.selected)
  return view
}

private struct Pages: View {
  let one: TabCase
  @State var selected: Int
  var body: some View {
    TabView(selection: $selected) {
      ForEach(titles.indices, id: \.self) { at in
        Tab(titles[at], systemImage: "star", value: at) {
          Color(nsColor: blockColor).frame(width: 40, height: 20).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
      }
    }
  }
}

/// The view inside its alignment rect, which is the frame Auto Layout and SwiftUI give it.
private func aligned(_ one: TabCase) -> NSView {
  let holder = NSView(frame: NSRect(origin: .zero, size: one.area))
  let view = one.swiftUI ? NSHostingView(rootView: Pages(one: one, selected: one.selected)) : tabView(one)
  view.frame = one.swiftUI ? holder.bounds : view.frame(forAlignmentRect: holder.bounds)
  holder.addSubview(view)
  return holder
}

private func page(in view: NSView) -> NSView? {
  (view as? Page) ?? view.subviews.lazy.compactMap(page).first
}

/// The rect AppKit gives the chosen page.
func pageParts(_ view: NSView) -> Facts {
  page(in: view).map { ["page": rect(place($0, in: view))] } ?? [:]
}

/// How far the segments reach from the middle of their side, less the room before a title.
private let reach: [NSControl.ControlSize: CGFloat] = [.mini: 57, .small: 67, .regular: 76, .large: 72]

/// The track of the segments, beside the first title, and in the half of it that lies over the box.
private func trackProbes(_ one: TabCase, _ width: CGFloat, _ height: CGFloat) -> [String: Probe] {
  let end = reach[one.size]!
  switch one.type {
  case .topTabsBezelBorder:
    // A row that crosses neither the rim of the box nor a round corner.
    let middle: CGFloat = switch one.size { case .mini: 5; case .small: 10; case .large: 17; default: 11 }
    return ["track": .extent(width / 2 - end, 14), "trackStart": .extent(width / 2 - end, middle), "chosen": .extent(width / 2 - 15, middle)]
  case .bottomTabsBezelBorder: return ["track": .extent(width / 2 - end, height - 14)]
  case .leftTabsBezelBorder: return ["track": .extent(6, height / 2 - end), "trackOver": .extent(18, height / 2 - end)]
  case .rightTabsBezelBorder: return ["track": .extent(width - 6, height / 2 - end), "trackOver": .extent(width - 18, height / 2 - end)]
  default: return [:]
  }
}

/// The box, its rim of two halves, the size of its round corners, and where the page begins.
private func pageProbes(_ one: TabCase, _ view: NSView) -> [String: Probe] {
  let (width, height) = (view.bounds.width, view.bounds.height)
  let inside = page(in: view).map { place($0, in: view) } ?? NSRect(x: 3, y: 27, width: 0, height: 0)
  // Beside the segments, which hide a part of the rim.
  let beside = one.variant == "left" || one.variant == "right" ? height - 10 : height / 2 + 20
  return trackProbes(one, width, height).merging([
    "content": .extent(inside.minX + 20, inside.minY + 10),
    "fill": .color(width - 30, height / 2 + 20), "area": .extent(width - 30, beside),
    "rim": .color(width / 2 - 50, height - 0.25), "rimInner": .color(width / 2 - 50, height - 0.75),
    "upperRim": .color(width / 2 - 50, 0.25), "upperRimInner": .color(width / 2 - 50, 0.75),
    "box": .fill(NSRect(x: -4, y: height / 2, width: width + 8, height: height / 2 + 4), background: (-3, height / 2 + 2)),
  ]) { $1 }
}

/// Where the titles stand: in the middle of the segments, over the side with the tabs.
private func words(_ one: TabCase) -> (NSView) -> [NSRect] {
  { view in
    let (width, height) = (view.bounds.width, view.bounds.height)
    let track: CGFloat = switch one.size { case .mini: 16; case .small: 20; case .large: 28; default: 24 }
    // The bar is a segmented control with more room around its labels, but for the large one,
    // and stands across the edge of the box: at the bottom and the right two points outside.
    let long = segmentedLength(titles, size: one.size) + (one.size == .large ? 0 : 12)
    let top: CGFloat = one.size == .large ? 3 : 0
    let bar = { (area: NSRect) in segmentWords(titles, size: one.size, in: area) }
    switch one.type {
    case .topTabsBezelBorder: return bar(NSRect(x: (width - long) / 2, y: top, width: long, height: track))
    case .bottomTabsBezelBorder: return bar(NSRect(x: (width - long) / 2, y: height - track + 2, width: long, height: track))
    case .leftTabsBezelBorder: return bar(NSRect(x: 0, y: (height - long) / 2, width: track, height: long))
    case .rightTabsBezelBorder: return bar(NSRect(x: width - track + 2, y: (height - long) / 2, width: track, height: long))
    default: return []
    }
  }
}

private func given(_ one: TabCase) -> Facts {
  var given: Facts = ["content": [block(40, 20)]]
  if ["bezel", "line"].contains(one.variant) { return given }
  let items = titles.enumerated().map { at, title in
    ["kind": "tab-bar-item", "state": at == one.selected ? ["selected"] : [], "slots": ["label": [title]]] as Facts
  }
  var bar: Facts = ["kind": "tab-bar", "slots": ["content": items]]
  if let variant = one.variant { bar["variant"] = variant }
  if one.size != .regular { bar["size"] = controlSizeName(one.size) }
  given["tab-bar"] = [bar]
  return given
}

private let tabCases: [TabCase] = [
  TabCase(), TabCase(size: .mini), TabCase(size: .small), TabCase(size: .large), TabCase(selected: 0, swiftUI: true),
  TabCase(variant: "bottom", type: .bottomTabsBezelBorder), TabCase(variant: "bottom", type: .bottomTabsBezelBorder, size: .small),
  TabCase(variant: "left", type: .leftTabsBezelBorder, area: NSSize(width: 246, height: 200)),
  TabCase(variant: "right", type: .rightTabsBezelBorder, area: NSSize(width: 246, height: 200)),
  TabCase(variant: "bezel", type: .noTabsBezelBorder), TabCase(variant: "line", type: .noTabsLineBorder),
]

let tabSpecs: [Spec] = tabCases.map { one in
  Spec(
    kind: "page", variant: one.variant, source: one.swiftUI ? "SwiftUI.TabView" : "NSTabView", sizes: one.size == .regular ? [] : [one.size],
    part: one.swiftUI ? "swiftui" : nil, probes: { pageProbes(one, $0) }, given: given(one), words: words(one),
    stage: { stagedLayers(aligned(one), in: $0) }, make: { NSView() })
}
