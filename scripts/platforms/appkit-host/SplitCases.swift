// Split views: panes with a divider between them, and the panes of a split view controller,
// whose sidebar floats on glass and whose inspector stands at the trailing edge.
import AppKit
import SwiftUI

/// A view for one pane, with a plain square at its top left that shows where the pane begins.
private final class Pane: NSView {
  override var isFlipped: Bool { true }
}
private func pane(_ width: CGFloat = 40, _ height: CGFloat = 20) -> NSView {
  let view = Pane(frame: NSRect(x: 0, y: 0, width: 100, height: 100))
  view.addSubview(blockView(width, height))
  return view
}

private struct DividerCase {
  let variant: String
  let style: NSSplitView.DividerStyle
  var stacked = false
}

/// A divider's middle, along the divider and across it.
private func across(_ one: DividerCase, _ at: CGFloat, _ along: CGFloat) -> (CGFloat, CGFloat) {
  one.stacked ? (along, at) : (at, along)
}

private func dividerSpec(_ one: DividerCase) -> Spec {
  let first: CGFloat = 60
  let content: [Facts] = one.stacked ? [block(40, first), block(40, 20)] : [block(first, 20), block(40, 20)]
  return Spec(
    kind: "split-view", variant: one.variant, source: "NSSplitView", part: one.stacked ? "stacked" : nil,
    probes: { view in
      let split = view as! NSSplitView
      let (length, middle) = (one.stacked ? view.bounds.width : view.bounds.height, first + split.dividerThickness / 2)
      let place = across(one, middle, length / 2)
      let line = { (at: CGFloat) in Probe.color(across(one, at, 40).0, across(one, at, 40).1) }
      return [
        "divider": .extent(place.0, place.1), "start": line(first + 0.25), "afterStart": line(first + 0.75), "fill": line(middle),
        "beforeEnd": line(first + split.dividerThickness - 0.75), "end": line(first + split.dividerThickness - 0.25),
        "innerStart": line(first + 1.25), "innerEnd": line(first + split.dividerThickness - 1.25),
      ]
    },
    given: ["content": content], counts: one.stacked ? ["stacked": 1] : [:],
    stage: { scene in
      let split = NSSplitView(frame: NSRect(x: 0, y: 0, width: 220, height: 120))
      split.isVertical = !one.stacked
      split.dividerStyle = one.style
      split.addArrangedSubview(one.stacked ? pane(40, first) : pane(first, 20))
      split.addArrangedSubview(pane())
      split.adjustSubviews()
      split.setPosition(first, ofDividerAt: 0)
      return stagedLayers(split, in: scene)
    }, make: { NSView() })
}

private struct PanesCase {
  var part: String? = nil
  var sidebar = false
  var list = false
  var inspector = false
}

/// The controllers live as long as the views they own.
private var controllers: [NSViewController] = []

private func panes(_ one: PanesCase) -> NSView {
  let split = NSSplitViewController()
  let add = { (item: NSSplitViewItem, width: CGFloat) in
    item.minimumThickness = width
    item.maximumThickness = width
    split.addSplitViewItem(item)
  }
  let controller = { () -> NSViewController in
    let own = NSViewController()
    own.view = pane()
    return own
  }
  if one.sidebar { add(NSSplitViewItem(sidebarWithViewController: controller()), 160) }
  if one.list { add(NSSplitViewItem(contentListWithViewController: controller()), 100) }
  split.addSplitViewItem(NSSplitViewItem(viewController: controller()))
  if one.inspector { add(NSSplitViewItem(inspectorWithViewController: controller()), 140) }
  controllers.append(split)
  split.view.frame = NSRect(x: 0, y: 0, width: 480, height: 200)
  return split.view
}

/// The fill, edges and shadow of the glass under a sidebar, and of an inspector's pane.
private func paneProbes(_ one: PanesCase) -> (NSView) -> [String: Probe] {
  { view in
    let width = view.bounds.width
    var probes: [String: Probe] = [:]
    if one.sidebar {
      probes = ["glass": .extent(100, 100), "rim": .color(8.25, 100), "rimInner": .color(8.75, 100), "box": .fill(NSRect(x: 0, y: 100, width: 176, height: 100), background: (2, 102))]
      let outside: [CGFloat] = [-7, -4, -1, 2, 5, 7, 193, 195, 198, 201, 204, 207]
      for (at, y) in outside.enumerated() { probes["shadow\(at)"] = .color(100, y) }
    }
    if one.list { probes["line"] = .extent(268.5, 100) }
    if one.inspector {
      let start = width - 140
      probes.merge(["pane": .extent(width - 60, 100), "paneLine": .color(start - 0.5, 100), "paneRim": .color(start + 0.25, 100), "paneRimInner": .color(start + 0.75, 100)]) { $1 }
      probes["paneCorner"] = .fill(NSRect(x: width - 80, y: 0, width: 80, height: 60), background: (width - 0.25, 0.25))
    }
    return probes
  }
}

private func panesSpec(_ one: PanesCase) -> Spec {
  var given: Facts = ["content": one.list ? [["width": 100, "holds": [block(40, 20)]] as Facts, block(40, 20)] : [block(40, 20)]]
  if one.sidebar { given["pane"] = [["width": 160, "holds": [block(40, 20)]] as Facts] }
  if one.inspector { given["inspector"] = [["width": 140, "holds": [block(40, 20)]] as Facts] }
  return Spec(
    kind: "split-view", variant: nil, source: "NSSplitViewController", part: one.part, probes: paneProbes(one), given: given,
    stage: { stagedLayers(panes(one), in: $0) }, make: { NSView() })
}

/// The search field of SwiftUI at the top of a sidebar, in the room that AppKit keeps around it. The
/// pane begins 8 points under the edge of a window without a bar, and is that much narrower on both sides.
private func searchSpec(_ part: String, _ text: String) -> Spec {
  let field: Facts = [
    "kind": "search-field", "variant": "sidebar", "size": "large", "given": ["width": 120, "top": 1, "start": 10],
    "slots": text.isEmpty ? ["placeholder": ["Find"]] : ["text": [text]],
  ]
  return Spec(
    kind: "split-view", variant: nil, source: "SearchFieldPlacement.sidebar", part: part, probes: { _ in ["searchFill": .color(110, 31), "searchWords": .markOnFill(NSRect(x: 45, y: 22, width: 30, height: 18)), "searchMark": .markOnFill(NSRect(x: 26, y: 22, width: 16, height: 18))] }, given: ["content": [], "pane": [["width": 140, "holds": [field]] as Facts]],
    stage: { scene in
      let view = NavigationSplitView {
        Color.clear.navigationSplitViewColumnWidth(160).searchable(text: .constant(text), placement: .sidebar, prompt: "Find")
      } detail: {
        Color.clear
      }
      let host = NSHostingView(rootView: view)
      host.frame = NSRect(x: 0, y: 0, width: 480, height: 200)
      return stagedLayers(host, in: scene)
    }, make: { NSView() })
}

let splitSpecs: [Spec] = [searchSpec("search", ""), searchSpec("search-text", "milk")] + [
  DividerCase(variant: "thick", style: .thick), DividerCase(variant: "thick", style: .thick, stacked: true),
  DividerCase(variant: "thin", style: .thin), DividerCase(variant: "thin", style: .thin, stacked: true),
  DividerCase(variant: "pane-splitter", style: .paneSplitter), DividerCase(variant: "pane-splitter", style: .paneSplitter, stacked: true),
].map(dividerSpec) + [
  PanesCase(part: "sidebar", sidebar: true), PanesCase(part: "list", sidebar: true, list: true), PanesCase(part: "inspector", inspector: true),
  PanesCase(part: "all", sidebar: true, inspector: true),
].map(panesSpec)
