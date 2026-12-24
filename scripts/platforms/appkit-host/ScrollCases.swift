// The scrollers of a scroll view: `legacy` takes room beside the content, `overlay` lies over it
// and is seen only while the content scrolls. AppKit draws that one's knob after its
// control size changes, which the host does last, so these pictures show it as it looks then.
import AppKit

/// What an application asks of a scroller besides its style.
private struct ScrollerLook {
  let part: String
  var knob = NSScroller.KnobStyle.default
  /// AppKit draws neither the tint nor the arrows any more: these cases look like the plain one.
  var asksForMore = false
  /// AppKit draws a scroller across when it is wider than high.
  var isAcross = false
}

private func scroller(_ style: NSScroller.Style, extent: Double = 0.3, value: Double = 0.2, look: ScrollerLook? = nil) -> Spec {
  let isAcross = look?.isAcross == true
  let isPlain = extent == 0.3 && (look == nil || isAcross)
  var counts: Facts = ["extent": extent, "value": value]
  if let knob = look?.knob, knob != .default { counts[knob == .dark ? "dark-knob" : "light-knob"] = 1 }
  if isAcross { counts["across"] = 1 }
  return Spec(
    kind: "scrollbar", variant: style == .legacy ? "legacy" : "overlay", source: "NSScroller.Style.\(style == .legacy ? "legacy" : "overlay")",
    sizes: isPlain ? [.mini, .small, .regular] : [.regular], states: isPlain ? [[], ["disabled"]] : [[]], part: look?.part ?? (isPlain ? nil : "least"),
    counts: counts,
    make: {
      let scroller = NSScroller(frame: isAcross ? NSRect(x: 0, y: 0, width: 120, height: 1) : NSRect(x: 0, y: 0, width: 1, height: 120))
      scroller.controlSize = .large
      scroller.scrollerStyle = style
      scroller.knobProportion = extent
      scroller.doubleValue = value
      scroller.isEnabled = true
      scroller.knobStyle = look?.knob ?? .default
      if look?.asksForMore == true { askForMore(scroller) }
      return scroller
    })
}

@available(macOS, deprecated: 11.0)
private func askForMore(_ scroller: NSScroller) {
  scroller.controlTint = .graphiteControlTint
  scroller.arrowsPosition = .scrollerArrowsMinEnd
}

private let looks = [ScrollerLook(part: "dark-knob", knob: .dark), ScrollerLook(part: "light-knob", knob: .light), ScrollerLook(part: "tint-and-arrows", asksForMore: true), ScrollerLook(part: "across", isAcross: true)]

/// The last of the first three is shorter than AppKit lets a knob become.
let scrollSpecs = [scroller(.legacy), scroller(.overlay), scroller(.legacy, extent: 0.05, value: 0.7)] + [NSScroller.Style.legacy, .overlay].flatMap { style in looks.map { scroller(style, look: $0) } }

/// The slot below the knob, the knob, and the shape of both together.
func scrollerParts(_ view: NSView) -> [String: Probe] {
  let scroller = view as! NSScroller
  let (slot, knob) = (scroller.rect(for: .knobSlot), scroller.rect(for: .knob))
  if view.bounds.width > view.bounds.height {
    return [
      "slot": .fill(NSRect(x: knob.maxX + 1, y: 0, width: view.bounds.width - knob.maxX - 1, height: view.bounds.height), background: (1, 1)),
      "knob": .fill(knob, background: (slot.maxX - slot.height, slot.midY)),
    ]
  }
  return [
    "slot": .fill(NSRect(x: 0, y: knob.maxY + 1, width: view.bounds.width, height: view.bounds.height - knob.maxY - 1), background: (1, 1)),
    "knob": .fill(knob, background: (slot.midX, slot.maxY - slot.width)),
  ]
}
