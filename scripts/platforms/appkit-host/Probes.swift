// Where each control's picture is read for what AppKit does not answer. Points are from
// the control frame's top left.
import AppKit

/// The probes of a kind of control.
func probes(for kind: String) -> (NSView) -> [String: Probe] {
  switch kind {
  case "button", "toggle-button": return bezel
  case "drop-down-list", "menu-button": return popUp
  case "checkbox", "radio-button": return choice
  case "switch": return toggle
  case "slider": return slider
  case "progress-bar": return bar
  case "search-field": return { view in field(view).merging(magnifier(view)) { $1 }.merging(clearButton(view)) { $1 } }
  case "text-field": return { $0 is NSForm ? formProbes($0) : field($0) }
  case "password-field": return { view in field(view).merging(bullets(view)) { $1 } }
  case "autocomplete-field": return { view in field(view).merging(comboButton(view)) { $1 } }
  case "segmented-control": return segments
  case "color-button": return wells
  case "expander": return disclosure
  case "split-button": return comboParts
  case "path-control": return pathParts
  case "date-picker": return dateField
  case "calendar": return monthGrid
  case "stepper": return stepper
  case "group-box": return box
  case "progress-ring": return ring
  case "gauge": return level
  case "rating-bar": return stars
  case "list-row":
    return { view in
      let (x, y) = (view.frame.width / 2, view.frame.height / 2)
      return [
        "fill": .color(x, 2), "selection": .extent(x, y),
        "corner": .corner(fill: (x, y), column: x),
      ]
    }
  case "scrollbar": return scrollerParts
  case "divider": return { view in ["line": .extent(view.frame.width / 2, 2)] }
  default: return { _ in [:] }
  }
}

/// A flat bezel with a title: its fill and corner, read left of the title, and the whole
/// filled shape on the window, whose covered area gives the corner of any bezel, a circle
/// included. A bezel without a title shows a symbol on its fill.
func bezel(_ view: NSView) -> [String: Probe] {
  let size = view.frame.size
  let title = (view as? NSControl)?.cell?.titleRect(forBounds: view.bounds).minX ?? size.height
  let x = max(2, min(title - 1.5, size.height / 2))
  var probes: [String: Probe] = [
    "fill": .color(x, size.height / 2),
    "corner": .corner(fill: (x, size.height / 2), column: size.width / 2),
    "shape": .fill(view.bounds, background: (-margin / 2, -margin / 2)),
  ]
  if let button = view as? NSButton, button.title.isEmpty {
    probes["symbol"] = .markOnFill(view.bounds.insetBy(dx: 2, dy: 2))
  }
  // Down the middle, the parts of the help button's question mark: its hook, stem and dot.
  if let button = view as? NSButton, button.bezelStyle == .helpButton {
    probes["symbolRuns"] = .runs(x: size.width / 2, top: 2, bottom: size.height - 2)
  }
  if let button = view as? NSButton, [.toolbar, .smallSquare].contains(button.bezelStyle) {
    probes.merge(edges(view)) { $1 }
  }
  if let button = view as? NSButton, button.bezelStyle == .glass { probes.merge(glassEdge(size)) { $1 } }
  return probes
}

/// The light along the edge of glass, two lines half a point wide, and how dark its shadow
/// makes the window above and below its middle.
func glassEdge(_ size: NSSize) -> [String: Probe] {
  let middle = size.width / 2
  var probes: [String: Probe] = ["rim": .color(middle, 0.25), "rimInner": .color(middle, 0.75)]
  for step in 0..<4 {
    let away = CGFloat(step) * 2 + 0.75
    probes["shadowOver\(step)"] = .color(middle, -away)
    probes["shadowUnder\(step)"] = .color(middle, size.height + away)
  }
  return probes
}

/// The four edges of a bezel that outlines its box inside the frame, each read along the
/// frame's middle row or column, clear of the title.
func edges(_ view: NSView) -> [String: Probe] {
  let size = view.frame.size
  let title = (view as? NSControl)?.cell?.titleRect(forBounds: view.bounds).minX ?? size.width / 2
  let column = max(2, min(title - 1.5, size.width / 2))
  return [
    "leftEdge": .edge(.left, along: size.height / 2), "rightEdge": .edge(.right, along: size.height / 2),
    "topEdge": .edge(.top, along: column), "bottomEdge": .edge(.bottom, along: column),
  ]
}

/// A stepper: its bezel and both arrows, read apart from the line that a large stepper
/// draws between them, and that line, read just above the middle.
func stepper(_ view: NSView) -> [String: Probe] {
  let size = view.frame.size
  return bezel(view).merging(arrows(view, from: 2, apart: 1, onFill: true)) { $1 }.merging(
    [
      "middle": .extent(size.width / 2, size.height / 2 - 0.25),
      "middleUpper": .color(size.width / 2, size.height / 2 - 0.25),
      "middleLower": .color(size.width / 2, size.height / 2 + 0.25),
    ]) { $1 }
}

/// The box or circle of a checkbox or radio button, and the mark inside it.
func choice(_ view: NSView) -> [String: Probe] {
  guard let box = (view as? NSControl)?.cell?.imageRect(forBounds: view.bounds) else { return [:] }
  return [
    "fill": .color(box.minX + 2.5, box.midY),
    "corner": .corner(fill: (box.midX, box.midY), column: box.midX),
    "mark": .extent(box.midX, box.midY),
    "check": .mark(box.insetBy(dx: 2, dy: 2), background: nil),
  ]
}

/// A pop-up or pull-down button: its bezel, and the arrows right of the title. A pop-up
/// shows one chevron up and one down, a pull-down one chevron down.
func popUp(_ view: NSView) -> [String: Probe] {
  guard let title = (view as? NSControl)?.cell?.titleRect(forBounds: view.bounds) else { return [:] }
  return bezel(view).merging(arrows(view, from: title.maxX + 1)) { $1 }
}

/// The ink right of `x`, inside the bezel's height, as a whole and in its upper and lower
/// halves, which leave `apart` points between them. With `onFill`, each half is read on the
/// color in the middle of the gap's side, which lies on the fill between the arrows rather
/// than at a round bezel's corner.
func arrows(
  _ view: NSView, from x: CGFloat, apart: CGFloat = 0, onFill: Bool = false
) -> [String: Probe] {
  let size = view.frame.size
  let area = NSRect(x: x, y: 2, width: size.width - x - 2, height: size.height - 4)
  var (upper, lower) = area.divided(atDistance: area.height / 2, from: .minYEdge)
  upper.size.height -= apart / 2
  lower = lower.insetBy(dx: 0, dy: apart / 4).offsetBy(dx: 0, dy: apart / 4)
  let gap = { (x: CGFloat, y: CGFloat) -> (CGFloat, CGFloat)? in onFill ? (x, y) : nil }
  return [
    "arrow": .mark(area, background: nil),
    "upArrow": .mark(upper, background: gap(upper.midX, upper.maxY - 0.5)),
    "downArrow": .mark(lower, background: gap(lower.midX, lower.minY + 0.5)),
  ]
}

/// The arrow button at the end of a combo box: the filled shape right of the title, on the
/// field's own color above it, and the arrow on the button's fill. The area keeps clear of the
/// field's rounded end, whose edge would count as covered.
func comboButton(_ view: NSView) -> [String: Probe] {
  guard let title = (view as? NSControl)?.cell?.titleRect(forBounds: view.bounds) else { return [:] }
  let size = view.frame.size
  let area = NSRect(
    x: title.maxX + 1, y: 2, width: size.width - title.maxX - 3.5, height: size.height - 4)
  let field: (CGFloat, CGFloat) = (area.minX, 1)
  return ["button": .fill(area, background: field), "arrow": .markOnFill(area)]
}

/// The magnifier of a search field, left of where its text starts.
func magnifier(_ view: NSView) -> [String: Probe] {
  guard let title = (view as? NSControl)?.cell?.titleRect(forBounds: view.bounds) else { return [:] }
  let size = view.frame.size
  return ["magnifier": .mark(
      NSRect(x: 2, y: 2, width: title.minX - 3, height: size.height - 4), background: nil)]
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
  var probes: [String: Probe] = [
    "filled": .color(bar.minX + 4, bar.midY),
    "rest": .color(bar.maxX - 4, bar.midY),
    "barCorner": .corner(fill: (bar.minX + bar.height / 2, bar.midY), column: bar.minX + 8),
    "knob": .extent(knob.midX, knob.midY),
  ]
  // The marks under the bar at both ends, which the knob leaves clear unless it stands
  // there; AppKit spaces the others evenly between them.
  if slider.numberOfTickMarks > 0 {
    let below = NSRect(
      x: 0, y: bar.maxY, width: knob.width, height: view.frame.height - bar.maxY)
    probes["firstTick"] = .mark(below, background: nil)
    probes["lastTick"] = .mark(below.offsetBy(dx: view.frame.width - knob.width, dy: 0), background: nil)
  }
  return probes
}

func bar(_ view: NSView) -> [String: Probe] {
  let size = view.frame.size
  if (view as? NSProgressIndicator)?.isIndeterminate == true { return [:] }
  return [
    "filled": .color(4, size.height / 2),
    "rest": .color(size.width - 4, size.height / 2),
    "track": .extent(size.width - 4, size.height / 2),
    "edge": .edge(.top, along: size.width - 12),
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
  if (view as? NSProgressIndicator)?.isIndeterminate == true { return ["spoke": .color(size.width / 2, size.height / 8)] }
  return [
    "filled": .color(size.width / 2 + 1, 1),
    "rest": .color(size.width / 2, size.height - 1.5),
    "stroke": .extent(size.width / 2, size.height - 1.5),
  ]
}
