// The scrubber: a strip of items that the finger slides along, one of them chosen.
import AppKit

private struct ScrubberCase {
  var name: String? = nil
  var chosen = -1
  var outlined = false
  var filled = false
  var isBacked = false
  var isTouched = false
  var hasArrows = false
  /// How many items fill the strip, which sets how wide each is.
  var visible: Int? = nil
}

private let area = NSRect(x: 0, y: 0, width: 200, height: 30)
private let titles = ["One", "Two", "Three"]
private let item = NSSize(width: 60, height: 30)
private let spacing: CGFloat = 4
private let arrowWidth: CGFloat = 37
private let teal = 128 / 255 as CGFloat

private final class Items: NSObject, NSScrubberDataSource {
  static let shared = Items()
  static let id = NSUserInterfaceItemIdentifier("item")
  func numberOfItems(for scrubber: NSScrubber) -> Int { titles.count }
  func scrubber(_ scrubber: NSScrubber, viewForItemAt index: Int) -> NSScrubberItemView {
    let view = NSScrubberTextItemView()
    view.title = titles[index]
    return view
  }
}

private func scrubber(_ one: ScrubberCase) -> NSScrubber {
  let view = NSScrubber(frame: area)
  let layout = NSScrubberFlowLayout()
  (layout.itemSize, layout.itemSpacing) = (item, spacing)
  view.scrubberLayout = one.visible.map(NSScrubberProportionalLayout.init(numberOfVisibleItems:)) ?? layout
  view.dataSource = Items.shared
  view.selectionOverlayStyle = one.outlined ? .outlineOverlay : nil
  view.selectionBackgroundStyle = one.filled ? .roundedBackground : nil
  view.showsArrowButtons = one.hasArrows
  if one.isBacked {
    let back = NSView(frame: area)
    back.wantsLayer = true
    back.layer?.backgroundColor = NSColor(srgbRed: 0, green: teal, blue: teal, alpha: 1).cgColor
    view.backgroundView = back
  }
  view.reloadData()
  view.selectedIndex = one.chosen
  if one.isTouched { view.layoutSubtreeIfNeeded(); view.itemViewForItem(at: 0)?.isHighlighted = true }
  return view
}

/// The place of each item, from the scrubber's top left: after the arrow button, if there is one.
private func places(_ one: ScrubberCase) -> [NSRect] {
  let start: CGFloat = one.hasArrows ? arrowWidth : 0
  let room = area.width - 2 * start
  let (width, gap) = one.visible.map { (room / CGFloat($0), 0) } ?? (item.width, spacing)
  return titles.indices.map { NSRect(x: start + CGFloat($0) * (width + gap), y: 0, width: width, height: item.height) }
}

/// The rings of the chosen item, one inside the other, and the round corner of the strip: both
/// show where the strip has a background.
private func ringProbes(_ chosen: NSRect) -> [String: Probe] {
  [
    "ring": .extent(chosen.midX, 0.5), "ringInside": .extent(chosen.midX, 2), "ringOutside": .extent(chosen.minX - 0.5, chosen.midY),
    "ringStart": .edgeStart(y: 0.25, x: chosen.minX - 2, at: (chosen.midX, 0.25)), "corner": .corner(fill: (20, 24), column: 20), "back": .color(chosen.maxX + 2, 15),
  ]
}

private let arrowProbes: [String: Probe] = [
  "arrow": .extent(3, 15), "arrowLine": .extent(36.5, 15), "arrowEnd": .extent(197, 15), "arrowInk": .markOnFill(NSRect(x: 6, y: 4, width: 26, height: 22)),
  "arrowEndInk": .markOnFill(NSRect(x: 168, y: 4, width: 26, height: 22)),
]

private func probes(_ one: ScrubberCase) -> [String: Probe] {
  if one.hasArrows { return one.visible == nil ? arrowProbes : [:] }
  return one.isBacked ? ringProbes(places(one)[one.chosen]) : [:]
}

private func given(_ one: ScrubberCase) -> Facts {
  let items = titles.enumerated().map { at, title in
    ["kind": "carousel-item", "state": at == one.chosen ? ["selected"] : [], "slots": ["content": [title]]] as Facts
  }
  return ["content": items].merging(one.isBacked ? ["background": [["cover": "#008080"]]] : [:]) { $1 }
}

/// The numbers of a case: how wide each item is, or its share of the strip.
private func counts(_ one: ScrubberCase) -> [String: CGFloat] {
  let sizes = one.visible.map { ["share": 1 / CGFloat($0)] } ?? ["gap": spacing, "item-width": item.width]
  return sizes.merging(one.hasArrows ? ["arrows": 1] : [:]) { $1 }
}

let scrubberSpecs: [Spec] = [
  ScrubberCase(), ScrubberCase(name: "chosen", chosen: 1), ScrubberCase(name: "filled", chosen: 1, filled: true), ScrubberCase(name: "touched", isTouched: true),
  ScrubberCase(chosen: 1, outlined: true), ScrubberCase(name: "backed", chosen: 1, outlined: true, isBacked: true), ScrubberCase(name: "arrows", chosen: 1, outlined: true, hasArrows: true),
  ScrubberCase(name: "proportional", visible: 2), ScrubberCase(name: "proportional-arrows", hasArrows: true, visible: 2), ScrubberCase(name: "proportional", chosen: 0, outlined: true, visible: 3),
].map { one in
  Spec(
    kind: "carousel", variant: one.outlined ? "outlined" : nil, source: "NSScrubber", part: one.name, probes: { _ in probes(one) }, given: given(one),
    counts: counts(one), words: { _ in places(one).prefix(one.hasArrows ? 2 : one.visible ?? 3).map { $0.insetBy(dx: 6, dy: 4) } },
    unshown: one.hasArrows || one.visible == 2 ? 1 : 0, stage: { stagedLayers(scrubber(one), in: $0) }, make: { NSView() })
}
