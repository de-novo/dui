// What to read from each control's picture where UIKit answers no number, in points from the
// view's top left.
import UIKit

/// A point of the window around the view, for shapes measured on the window's color.
let around = CGPoint(x: -margin / 2, y: -margin / 2)

func probes(_ spec: Spec) -> (UIView) -> [String: Probe] {
  switch spec.kind {
  case "button": return joined(buttonProbes, spec.example == nil ? nil : spec.example == "touch" ? touchProbes : buttonPartProbes)
  case "switch": return toggleProbes
  case "slider": return joined(sliderProbes, spec.example == nil ? nil : sliderPartProbes)
  case "segmented-control": return segmentedProbes
  case "stepper": return spec.example == nil ? stepperProbes : { ["words.label": .text(CGRect(x: 0, y: 0, width: 60, height: $0.bounds.height), "Label")] }
  case "progress-bar": return spec.example == nil ? barProbes : barWordProbes
  case "progress-ring": return spec.example == "label" || spec.example == "value" ? joined(ringProbes, ringWordProbes) : ringProbes
  case "split-view": return spec.variant == "inspector" ? inspectorProbes : rowProbes
  case "find-bar": return findProbes
  case "text-field": return joined(fieldProbes, spec.example == nil ? nil : fieldIconProbes)
  case "search-field": return spec.variant == "bar" ? searchBarProbes : searchProbes
  case "list": return spec.slots["index"] == nil ? listProbes : indexProbes
  case "list-row": return listRowProbes
  case "calendar": return calendarProbes
  case "date-picker", "picker-wheel": return datePickerProbes
  case "empty-state": return emptyProbes
  case "alert-dialog": return alertProbes
  case "tab-bar": return spec.example == "accessory" ? accessoryProbes : tabProbes
  case "tab-sidebar": return tabSidebarProbes
  case "table": return tableProbes
  case "gauge": return gaugeProbes
  case "navigation-bar", "toolbar": return glassBarProbes
  case "color-button": return wellProbes
  case "page-indicator": return dotProbes
  case "group-box": return boxProbes
  default: return rowProbes
  }
}

/// Both sets of probes, for a control whose parts have probes of their own.
private func joined(_ first: @escaping (UIView) -> [String: Probe], _ second: ((UIView) -> [String: Probe])?) -> (UIView) -> [String: Probe] {
  guard let second else { return first }
  return { view in first(view).merging(second(view)) { $1 } }
}

/// The bezel as one filled shape on the window, its fill and edge as colors, and the title
/// as a mark on it. A glass bezel differs from the window by less than the shape's limit, so
/// its fill and edge are read as colors: left of the title and on the top row.
func buttonProbes(_ view: UIView) -> [String: Probe] {
  var probes: [String: Probe] = ["shape": .fill(view.bounds, background: around)]
  probes.merge(surfaceProbes(view, clearX: 6)) { first, _ in first }
  if let label = (view as? UIButton)?.titleLabel, label.frame.width > 0 {
    // The white title of prominent glass is close to the glass of an inactive window.
    probes["title"] = .markOnFill(label.frame.insetBy(dx: -1, dy: -1), least: 6)
  }
  return probes
}

/// The fill at `clearX` on the middle row, and the edge's color in the middle of the top row.
func surfaceProbes(_ view: UIView, clearX: CGFloat) -> [String: Probe] {
  let size = view.bounds.size
  return [
    "fill": .color(CGPoint(x: clearX, y: size.height / 2)),
    "edge": .color(CGPoint(x: size.width / 2, y: 0.25)),
  ]
}

/// The track as a filled shape, and the knob: a flat color at the end the state gives.
func toggleProbes(_ view: UIView) -> [String: Probe] {
  let size = view.bounds.size
  let on = (view as? UISwitch)?.isOn == true
  let knob = on ? size.width - size.height / 2 : size.height / 2
  return [
    "track": .fill(view.bounds, background: around),
    "trackEnd": .color(CGPoint(x: on ? 3 : size.width - 3, y: size.height / 2)),
    "knob": .extent(CGPoint(x: knob, y: size.height / 2)),
  ]
}

/// The filled and the empty track, read clear of the thumb, and the thumb.
func sliderProbes(_ view: UIView) -> [String: Probe] {
  guard let slider = view as? UISlider else { return [:] }
  let track = slider.trackRect(forBounds: slider.bounds)
  let thumb = slider.thumbRect(forBounds: slider.bounds, trackRect: track, value: slider.value)
  return [
    "filled": .extent(CGPoint(x: track.minX + 2, y: track.midY)),
    "empty": .extent(CGPoint(x: track.maxX - 2, y: track.midY)),
    "thumb": .extent(CGPoint(x: thumb.midX, y: thumb.midY)),
  ]
}

/// The track as a filled shape and as a color, and the selected segment, read above its
/// title, as an extent.
func segmentedProbes(_ view: UIView) -> [String: Probe] {
  guard let control = view as? UISegmentedControl, control.numberOfSegments > 0 else { return [:] }
  let size = view.bounds.size
  let segment = size.width / CGFloat(control.numberOfSegments)
  let selected = CGFloat(max(control.selectedSegmentIndex, 0))
  var probes: [String: Probe] = [
    "track": .fill(view.bounds, background: around),
    "trackColor": .color(CGPoint(x: size.width - 1.5, y: size.height / 2)),
    "selected": .extent(CGPoint(x: segment * (selected + 0.5), y: 5)),
  ]
  // The labels report one font; the selected title is drawn in its own weight.
  let titles = labelViews(in: control)
  if titles.indices.contains(Int(selected)) {
    let (label, frame) = titles[Int(selected)]
    probes["selectedWeight"] = .weight(
      frame.insetBy(dx: -1, dy: 0), text: label.text ?? "", size: label.font.pointSize)
  }
  return probes
}

/// The bezel, the divider between its halves, and the minus and plus, each read inside its
/// own half clear of the divider.
func stepperProbes(_ view: UIView) -> [String: Probe] {
  let size = view.bounds.size
  let half = CGRect(x: 4, y: 4, width: size.width / 2 - 8, height: size.height - 8)
  return [
    "shape": .fill(view.bounds, background: around),
    "fill": .color(CGPoint(x: 8, y: size.height / 2)),
    "divider": .extent(CGPoint(x: size.width / 2 - 0.25, y: size.height / 2)),
    "minus": .markOnFill(half), "plus": .markOnFill(half.offsetBy(dx: size.width / 2, dy: 0)),
  ]
}

/// The progress and the track beyond it.
func barProbes(_ view: UIView) -> [String: Probe] {
  let size = view.bounds.size
  return [
    "progress": .color(CGPoint(x: 2, y: size.height / 2)),
    "track": .color(CGPoint(x: size.width - 2, y: size.height / 2)),
    "shape": .fill(view.bounds, background: around),
  ]
}

func ringProbes(_ view: UIView) -> [String: Probe] {
  ringProbes(of: pictureFrames(in: view).first ?? view.bounds)
}

/// The tick at the top of a ring, and the color of each of its eight ticks, clockwise from the
/// top. `box` is the picture UIKit draws the ring in.
func ringProbes(of box: CGRect) -> [String: Probe] {
  let size = box.width
  let top = CGRect(x: box.minX + size * 0.42, y: box.minY, width: size * 0.16, height: size * 0.36)
  var probes: [String: Probe] = ["tick": .mark(top, background: around)]
  for turn in 0..<8 {
    let (angle, radius) = (CGFloat(turn) * .pi / 4, size * 0.35)
    probes["tick\(turn)"] = .color(
      CGPoint(x: box.midX + radius * sin(angle) - 0.25, y: box.midY - radius * cos(angle) - 0.25))
  }
  return probes
}

/// A bordered field: its fill, its border and its outline as a shape.
func fieldProbes(_ view: UIView) -> [String: Probe] {
  let size = view.bounds.size
  return [
    "fill": .color(CGPoint(x: size.width - 4, y: size.height / 2)),
    "border": .extent(CGPoint(x: size.width / 2, y: 0.25)),
    "shape": .fill(view.bounds, background: around),
  ]
}

/// A search field: its filled shape, and the magnifier left of where its text starts.
func searchProbes(_ view: UIView) -> [String: Probe] {
  guard let field = view as? UITextField else { return [:] }
  let text = field.textRect(forBounds: field.bounds)
  let size = view.bounds.size
  var probes: [String: Probe] = [
    "shape": .fill(view.bounds, background: around),
    "magnifier": .markOnFill(CGRect(x: 2, y: 2, width: text.minX - 3, height: size.height - 4)),
  ]
  probes.merge(surfaceProbes(view, clearX: size.width - size.height / 2)) { first, _ in first }
  for words in ["One", "Two"] {
    guard let label = labelFrame(words, in: view) else { continue }
    probes["token.\(words)"] = .extent(CGPoint(x: label.minX - 2, y: label.midY))
    // The words the person typed follow the last token, and no label answers for them.
    if words == "Two" { probes["words.text"] = .text(CGRect(x: label.maxX + 5, y: text.minY, width: 60, height: text.height), "Text") }
  }
  return probes
}

/// Ink runs across the middle of a view. A split view's two panes are flat colors, so
/// their extents give the sidebar's width.
func rowProbes(_ view: UIView) -> [String: Probe] {
  let size = view.frame.size
  if size.width >= 1000 {
    return ["sidebar": .extent(CGPoint(x: 24, y: size.height * 0.6)),
            "detail": .extent(CGPoint(x: size.width - 4, y: size.height / 2))]
  }
  return ["segments": .segments(size.height / 2)]
}
