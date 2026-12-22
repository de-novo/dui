// What to read from each control's picture where UIKit answers no number, in points from the
// view's top left.
import UIKit

/// A point of the window around the view, for shapes measured on the window's color.
let around = CGPoint(x: -margin / 2, y: -margin / 2)

func probes(_ spec: Spec) -> (UIView) -> [String: Probe] {
  switch spec.kind {
  case "button": return buttonProbes
  case "switch": return toggleProbes
  case "slider": return sliderProbes
  case "segmented-control": return segmentedProbes
  case "stepper": return stepperProbes
  case "progress-bar": return barProbes
  case "text-field": return fieldProbes
  case "search-field": return searchProbes
  default: return rowProbes
  }
}

/// The bezel as one filled shape on the window, its fill and edge as colors, and the title
/// as a mark on it. A glass bezel differs from the window by less than the shape's limit, so
/// its fill and edge are read as colors: left of the title and on the top row.
func buttonProbes(_ view: UIView) -> [String: Probe] {
  var probes: [String: Probe] = ["shape": .fill(view.bounds, background: around)]
  probes.merge(surfaceProbes(view, clearX: 6)) { first, _ in first }
  if let label = (view as? UIButton)?.titleLabel, label.frame.width > 0 {
    probes["title"] = .markOnFill(label.frame.insetBy(dx: -1, dy: -1))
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

/// The track as a filled shape, and the selected segment, read right of its title.
func segmentedProbes(_ view: UIView) -> [String: Probe] {
  let size = view.bounds.size
  return [
    "track": .fill(view.bounds, background: around),
    "selected": .extent(CGPoint(x: size.width / 3 - 6, y: size.height / 2)),
  ]
}

/// The bezel, and the minus and plus on its two halves.
func stepperProbes(_ view: UIView) -> [String: Probe] {
  let (left, right) = view.bounds.insetBy(dx: 2, dy: 2).divided(
    atDistance: view.bounds.width / 2 - 2, from: .minXEdge)
  return [
    "shape": .fill(view.bounds, background: around),
    "minus": .markOnFill(left), "plus": .markOnFill(right),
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
  return probes
}
