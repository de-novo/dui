// Where each control's picture is read for what AppKit does not answer. Points are from
// the control frame's top left.
import AppKit

/// The probes of a kind of control.
func probes(for kind: String) -> (NSView) -> [String: Probe] {
  switch kind {
  case "button", "toggle-button", "drop-down-list", "menu-button", "split-button":
    return bezel
  case "checkbox", "radio-button": return choice
  case "switch": return toggle
  case "slider": return slider
  case "progress-bar": return bar
  case "text-field", "password-field", "search-field", "autocomplete-field": return field
  case "segmented-control": return segments
  case "stepper": return bezel
  case "group-box": return box
  case "progress-ring": return ring
  case "list-row": return { view in ["fill": .color(view.frame.width / 2, 2)] }
  case "divider": return { view in ["line": .extent(view.frame.width / 2, 2)] }
  default: return { _ in [:] }
  }
}

/// A flat bezel with a title: its fill and corner, read left of the title.
func bezel(_ view: NSView) -> [String: Probe] {
  let size = view.frame.size
  let title = (view as? NSControl)?.cell?.titleRect(forBounds: view.bounds).minX ?? size.height
  let x = max(2, min(title - 1.5, size.height / 2))
  return [
    "fill": .color(x, size.height / 2),
    "corner": .corner(fill: (x, size.height / 2), column: size.width / 2),
  ]
}

/// The box or circle of a checkbox or radio button, and the mark inside it.
func choice(_ view: NSView) -> [String: Probe] {
  guard let box = (view as? NSControl)?.cell?.imageRect(forBounds: view.bounds) else { return [:] }
  return [
    "fill": .color(box.minX + 2.5, box.midY),
    "corner": .corner(fill: (box.midX, box.midY), column: box.midX),
    "mark": .extent(box.midX, box.midY),
  ]
}

/// The track at both ends and the knob, which sits at the end the state gives.
func toggle(_ view: NSView) -> [String: Probe] {
  let size = view.frame.size
  let on = (view as? NSSwitch)?.state == .on
  let knob = on ? size.width - size.height / 2 : size.height / 2
  return [
    "trackStart": .color(2.5, size.height / 2),
    "trackEnd": .color(size.width - 2.5, size.height / 2),
    "edgeStart": .edgeStart(y: 0.5, x: 0, at: (size.width / 2, 0.5)),
    "knob": .extent(knob, size.height / 2),
  ]
}

func slider(_ view: NSView) -> [String: Probe] {
  guard let slider = view as? NSSlider, let cell = slider.cell as? NSSliderCell else { return [:] }
  let bar = cell.barRect(flipped: slider.isFlipped)
  let knob = cell.knobRect(flipped: slider.isFlipped)
  return [
    "filled": .color(bar.minX + 4, bar.midY),
    "rest": .color(bar.maxX - 4, bar.midY),
    "barCorner": .corner(fill: (bar.minX + bar.height / 2, bar.midY), column: bar.minX + 8),
    "knob": .extent(knob.midX, knob.midY),
  ]
}

func bar(_ view: NSView) -> [String: Probe] {
  let size = view.frame.size
  return [
    "filled": .color(4, size.height / 2),
    "rest": .color(size.width - 4, size.height / 2),
    "track": .extent(size.width - 4, size.height / 2),
    "corner": .corner(fill: (size.height / 2, size.height / 2), column: 12),
  ]
}

/// A field: its border just outside the frame, the start of its straight top edge, and the
/// background behind the text.
func field(_ view: NSView) -> [String: Probe] {
  let size = view.frame.size
  return [
    "border": .color(size.width / 2, -0.5),
    "edgeStart": .edgeStart(y: -0.5, x: -1, at: (size.width / 2, -0.5)),
    "background": .color(size.width - 6, size.height / 2),
  ]
}

/// The selected first segment, the track and the divider between unselected segments.
func segments(_ view: NSView) -> [String: Probe] {
  guard let control = view as? NSSegmentedControl else { return [:] }
  let size = view.frame.size
  return [
    "selectedEnd": .edgeStart(y: 3, x: 4, at: (size.width - 3, 3)),
    "selected": .color(4, size.height / 2),
    "track": .color(size.width - 3, size.height / 2),
    "corner": .corner(fill: (size.height / 2, size.height / 2), column: control.width(forSegment: 0) / 2 + 4),
  ]
}

/// A box's content area: its fill and corner. AppKit gives `borderRect`.
func box(_ view: NSView) -> [String: Probe] {
  guard let box = view as? NSBox else { return [:] }
  let area = box.borderRect
  let flipped = box.isFlipped ? area : NSRect(
    x: area.minX, y: box.bounds.height - area.maxY, width: area.width, height: area.height)
  return [
    "fill": .color(flipped.midX, flipped.midY),
    "area": .extent(flipped.midX, flipped.midY),
    "corner": .corner(fill: (flipped.minX + 12, flipped.midY), column: flipped.midX),
  ]
}

/// A determinate ring: its track and filled arc, read at twelve and six o'clock, and the
/// width of the stroke at six o'clock.
func ring(_ view: NSView) -> [String: Probe] {
  let size = view.frame.size
  return [
    "filled": .color(size.width / 2 + 1, 1),
    "rest": .color(size.width / 2, size.height - 1.5),
    "stroke": .extent(size.width / 2, size.height - 1.5),
  ]
}
