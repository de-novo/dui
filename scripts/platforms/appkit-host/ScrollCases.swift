// The scrollers of a scroll view: `legacy` takes room beside the content, `overlay` lies over it
// and is seen only while the content scrolls. AppKit draws that one's knob after its
// control size changes, which the host does last, so these pictures show it as it looks then.
import AppKit

private func scroller(_ style: NSScroller.Style, extent: Double = 0.3, value: Double = 0.2) -> Spec {
  Spec(
    kind: "scrollbar", variant: style == .legacy ? "legacy" : "overlay", source: "NSScroller.Style.\(style == .legacy ? "legacy" : "overlay")",
    sizes: extent == 0.3 ? [.mini, .small, .regular] : [.regular], states: extent == 0.3 ? [[], ["disabled"]] : [[]], part: extent == 0.3 ? nil : "least",
    counts: ["extent": extent, "value": value],
    make: {
      let scroller = NSScroller(frame: NSRect(x: 0, y: 0, width: 1, height: 120))
      scroller.controlSize = .large
      scroller.scrollerStyle = style
      scroller.knobProportion = extent
      scroller.doubleValue = value
      scroller.isEnabled = true
      return scroller
    })
}

/// The last one is shorter than AppKit lets a knob become.
let scrollSpecs = [scroller(.legacy), scroller(.overlay), scroller(.legacy, extent: 0.05, value: 0.7)]

/// The slot below the knob, the knob, and the shape of both together.
func scrollerParts(_ view: NSView) -> [String: Probe] {
  let scroller = view as! NSScroller
  let (slot, knob) = (scroller.rect(for: .knobSlot), scroller.rect(for: .knob))
  return [
    "slot": .fill(NSRect(x: 0, y: knob.maxY + 1, width: view.bounds.width, height: view.bounds.height - knob.maxY - 1), background: (1, 1)),
    "knob": .fill(knob, background: (slot.midX, slot.maxY - slot.width)),
  ]
}
