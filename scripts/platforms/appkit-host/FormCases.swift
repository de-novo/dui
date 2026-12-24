// An entry of a form: a title, and a field with the old square bezel beside it. A form gives every
// title the room of the widest one, so a form of one entry shows the entry alone.
import AppKit

/// A form asks for no size of its own, and fitting it takes its cells' height away, so it holds the
/// size its cells were given.
private final class Entry: NSForm {
  override var intrinsicContentSize: NSSize { NSSize(width: 200, height: 22) }
  override func sizeToFit() {}
}

private func form() -> NSForm {
  let form = Entry(frame: NSRect(x: 0, y: 0, width: 200, height: 22))
  form.addEntry("Name:")
  form.cellSize = form.intrinsicContentSize
  form.sizeToCells()
  (form.cell(at: 0) as? NSFormCell)?.stringValue = "Text"
  return form
}

/// The title and the words, and the lines of the bezel from its outer edge inwards.
func formProbes(_ view: NSView) -> [String: Probe] {
  let (x, y, width, height) = (view.frame.width - 30, view.frame.height / 2, view.frame.width, view.frame.height)
  return [
    "title": .mark(NSRect(x: 0, y: 1, width: 45, height: 20), background: nil),
    "words": .mark(NSRect(x: 50, y: 3, width: 60, height: 16), background: (x, y)),
    "inside": .extent(x, y),
    "top": .color(x, 0.25), "topInner": .color(x, 1.25), "topLast": .color(x, 2.25),
    "bottom": .color(x, height - 0.25), "bottomInner": .color(x, height - 1.25),
    "side": .color(width - 0.25, y), "sideInner": .color(width - 1.25, y),
  ]
}

let formSpecs = [
  Spec(
    kind: "text-field", variant: "form", source: "NSFormCell", states: [[], ["disabled"]],
    given: ["label": ["Name:"], "text": ["Text"]], make: { form() })
]
