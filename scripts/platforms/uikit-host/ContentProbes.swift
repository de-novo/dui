// What to read from the pictures of controls that hold the application's content.
import UIKit

/// The background of a cell, which a chosen one fills with a shape, its title's color, and the
/// arrow at its end.
func listRowProbes(_ view: UIView) -> [String: Probe] {
  let size = view.bounds.size
  var probes: [String: Probe] = [
    "background": .extent(CGPoint(x: size.width / 2, y: size.height / 2)),
    "corner": .extent(CGPoint(x: size.width / 2, y: 0.25)),
    "chevron": .markOnFill(CGRect(x: size.width - 24, y: 4, width: 22, height: size.height - 8)),
  ]
  if let title = labelFrame("Title", in: view) { probes["title"] = .markOnFill(title) }
  let accessories = (view as? UICollectionViewListCell)?.accessories.map(\.accessoryType) ?? []
  if accessories.contains(.multiselect) {
    probes["choose"] = .fill(CGRect(x: 2, y: 6, width: 36, height: size.height - 12), background: CGPoint(x: 3, y: 7))
    probes["check"] = .markOnFill(CGRect(x: 13, y: size.height / 2 - 7, width: 14, height: 14))
  }
  if accessories.contains(.reorder) { probes["handle"] = .markOnFill(CGRect(x: size.width - 44, y: size.height / 2 - 12, width: 42, height: 24)) }
  if let picture = pictureFrames(in: view).first { probes["icon"] = .color(CGPoint(x: picture.midX, y: picture.midY)) }
  return probes
}

/// The grounds of a table and of its rows, the line under the first row and the edge above it,
/// the disc before a row that is edited, with the sign on it, and the handle at its end.
func listProbes(_ view: UIView) -> [String: Probe] {
  if let list = view as? HostedList { return listSectionProbes(list) }
  guard let table = view as? UITableView, let title = labelFrame("Title", in: view) else { return [:] }
  let row = table.rectForRow(at: IndexPath(row: 0, section: 0))
  let last = table.rectForRow(at: IndexPath(row: 1, section: 0))
  var probes: [String: Probe] = [
    "ground": .color(CGPoint(x: 1, y: view.bounds.height - 1)),
    "row": .color(CGPoint(x: 240, y: title.midY)),
    "top": .extent(CGPoint(x: 240, y: row.minY + 0.25)),
    // The corner is a smooth curve: a circle through its middle is closest to it.
    "corner": .extent(CGPoint(x: 240, y: row.minY + 7.75)),
    "line": .extent(CGPoint(x: 240, y: row.maxY - 0.75)),
    "bottom": .extent(CGPoint(x: 240, y: last.maxY - 0.25)),
  ]
  if table.isEditing {
    let disc = CGRect(x: 8, y: row.minY + 6, width: 36, height: 36)
    probes["disc"] = .fill(disc, background: disc.origin)
    probes["sign"] = .markOnFill(CGRect(x: 21, y: title.midY - 7, width: 14, height: 14))
    let handle = CGRect(x: row.maxX - 48, y: title.midY - 14, width: 40, height: 28)
    probes["handle"] = .mark(handle, background: handle.origin)
  }
  return probes
}

/// The disc of a chosen day, and the chevrons of the header.
func calendarProbes(_ view: UIView) -> [String: Probe] {
  let width = view.bounds.width
  var probes: [String: Probe] = [
    "previous": .mark(CGRect(x: width - 80, y: 18, width: 36, height: 34), background: CGPoint(x: width - 80, y: 18)),
    "next": .mark(CGRect(x: width - 40, y: 18, width: 40, height: 34), background: CGPoint(x: width - 40, y: 18)),
  ]
  if let title = labelFrame("January 2026", in: view) {
    let rest = CGRect(x: title.maxX + 1, y: title.minY, width: 20, height: title.height)
    probes["menu"] = .mark(rest, background: rest.origin)
  }
  if let day = labelFrame("15", in: view) {
    let cell = CGRect(x: day.midX - 23, y: day.midY - 23, width: 46, height: 46)
    probes["selected"] = .fill(cell, background: cell.origin)
  }
  if view is UICalendarView, let day = labelFrame("11", in: view), day.midX < 50 {
    probes["week"] = .extent(CGPoint(x: 5, y: day.midY))
    probes["week.corner"] = .extent(CGPoint(x: day.midX, y: day.midY - 18.75))
    for (at, size) in ["small", "medium", "large"].enumerated() {
      let room = CGRect(x: day.midX + 40 + CGFloat(at) * 50, y: day.midY - 48, width: 20, height: 18)
      probes["dot.\(size)"] = .fill(room, background: room.origin)
    }
    // The view of the application under day 20 is larger than its room.
    probes["room"] = .extent(CGPoint(x: day.midX + 100, y: day.midY + 118))
  }
  return probes
}

/// The color UIKit gives the picture, or the ring that shows while content loads.
func emptyProbes(_ view: UIView) -> [String: Probe] {
  guard let picture = pictureFrames(in: view).first else { return [:] }
  if labelFrame("Loading…", in: view) != nil { return ringProbes(of: picture) }
  return ["icon": .color(CGPoint(x: picture.midX, y: picture.midY))]
}

/// The panel, each button's fill beside its title, and the color of each text.
func alertProbes(_ view: UIView) -> [String: Probe] {
  var probes: [String: Probe] = [
    "surface": .color(CGPoint(x: view.bounds.midX, y: 8)),
    "edge": .extent(CGPoint(x: view.bounds.midX, y: 0.25)),
  ]
  for (label, frame) in labelViews(in: view) {
    guard let text = label.text else { continue }
    probes["ink.\(text)"] = .markOnFill(CGRect(x: frame.minX, y: frame.minY, width: min(frame.width, 60), height: frame.height))
    guard frame.minY > 60 else { continue }
    probes["button.\(text)"] = .extent(CGPoint(x: 70, y: frame.midY))
    probes["corner.\(text)"] = .extent(CGPoint(x: view.bounds.midX, y: frame.midY - 23.75))
  }
  return probes
}

/// The glass behind the items, read left of the first one and on its top row, the capsule
/// behind the chosen item, the badge, and the colors of the pictures and texts.
func tabProbes(_ view: UIView) -> [String: Probe] {
  guard let platter = platterFrame(view), let chosen = labelFrame("One", in: view) else { return [:] }
  var probes: [String: Probe] = [
    "fill": .color(CGPoint(x: platter.maxX - 2, y: platter.midY)),
    "edge": .color(CGPoint(x: platter.midX, y: platter.minY + 0.25)),
    "selected": .extent(CGPoint(x: chosen.midX, y: 7)),
  ]
  for picture in pictureFrames(in: view) { probes["icon.\(Int(picture.midX))"] = .extent(CGPoint(x: picture.minX + 3, y: picture.midY + 3)) }
  for text in ["One", "Two", "Three"] {
    if let frame = labelFrame(text, in: view) { probes["ink.\(text)"] = .mark(frame, background: CGPoint(x: frame.minX - 2, y: frame.midY)) }
  }
  for text in ["3", "New"] {
    guard let frame = labelFrame(text, in: view) else { continue }
    probes["badge"] = .extent(CGPoint(x: frame.minX - 1, y: frame.midY))
    probes["badgeTop"] = .extent(CGPoint(x: frame.midX, y: frame.minY + 0.5))
  }
  return probes
}

/// The glass an accessory stands on above a tab bar, right of its text and on its top row.
func accessoryProbes(_ view: UIView) -> [String: Probe] {
  guard let frame = labelFrame("Playing", in: view) else { return [:] }
  return [
    "accessory": .color(CGPoint(x: frame.midX, y: frame.midY)),
    "accessoryEdge": .color(CGPoint(x: frame.midX, y: frame.minY + 0.25)),
    "ink.Playing": .markOnFill(CGRect(x: frame.minX, y: frame.midY - 10, width: 60, height: 20)),
  ]
}

/// The glass of a sidebar of tabs, read right of its texts and on its top row, the shape behind
/// the chosen row, the arrow of a group, and the colors of the texts and pictures.
func tabSidebarProbes(_ view: UIView) -> [String: Probe] {
  guard let chosen = labelFrame("One", in: view) else { return [:] }
  guard let group = labelFrame("Group", in: view) else {
    return ["words.header": .text(CGRect(x: 24, y: 20, width: 120, height: 36), "Header"), "words.bottom": .text(CGRect(x: 60, y: view.bounds.maxY - 34, width: 180, height: 24), "Bottom")]
  }
  var probes: [String: Probe] = [
    "glass": .extent(CGPoint(x: 200, y: group.midY)),
    "corner": .extent(CGPoint(x: view.bounds.midX, y: 12)),
    "edge": .color(CGPoint(x: view.bounds.midX, y: 10.75)),
    "selected": .extent(CGPoint(x: 200, y: chosen.midY)),
    "selectedCorner": .extent(CGPoint(x: 200, y: chosen.midY - 20)),
    "arrow": .markOnFill(CGRect(x: 240, y: group.midY - 12, width: 34, height: 24)),
  ]
  for (label, frame) in labelViews(in: view) {
    if let text = label.text { probes["ink.\(text)"] = .markOnFill(frame.insetBy(dx: -1, dy: 0)) }
  }
  for (name, picture) in zip(["icon.One", "icon.Two"], pictureFrames(in: view)) {
    probes[name] = .color(CGPoint(x: picture.midX, y: picture.midY))
  }
  return probes
}

/// The frame of the glass that floats inside a bar: its first subview that is narrower.
func platterFrame(_ view: UIView) -> CGRect? {
  view.subviews.first { $0.frame.width < view.bounds.width && $0.frame.height > 20 }?.frame
}

/// A search bar's field and scope bar: the glass of each and the chosen scope.
func searchBarProbes(_ view: UIView) -> [String: Probe] {
  var probes: [String: Probe] = [
    "fill": .color(CGPoint(x: view.bounds.midX, y: 18)),
    "edge": .color(CGPoint(x: view.bounds.midX, y: 0.25)),
    "magnifier": .markOnFill(CGRect(x: 18, y: 3, width: 27, height: 30)),
  ]
  if let row = labelFrame("Pear", in: view) {
    let line = { (y: CGFloat) in Probe.extent(CGPoint(x: view.bounds.midX, y: y)) }
    probes["rowFill"] = .color(CGPoint(x: view.bounds.midX, y: row.midY))
    probes["rowIcon"] = .color(CGPoint(x: 26, y: row.midY))
    probes["rowTop"] = line(79.25)
    probes["rowLine"] = line(129.25)
    probes["rowEnd"] = line(179.75)
  }
  guard let scope = labelFrame("One", in: view), let other = labelFrame("Two", in: view) else { return probes }
  probes["scopeFill"] = .color(CGPoint(x: other.maxX + 10, y: other.midY))
  probes["scopeEdge"] = .extent(CGPoint(x: view.bounds.midX, y: 51.25))
  probes["scopeSelected"] = .extent(CGPoint(x: scope.minX - 6, y: scope.midY))
  probes["scopeInk"] = .markOnFill(other)
  probes["scopeWeight.One"] = .weight(scope.insetBy(dx: -1, dy: 0), text: "One", size: 15)
  probes["scopeWeight.Two"] = .weight(other.insetBy(dx: -1, dy: 0), text: "Two", size: 15)
  return probes
}

/// A table of two columns: its header with the arrow of a sorted column, its rows, the lines
/// under the first two, the arrow of a row that holds others, and the chosen row.
func tableProbes(_ view: UIView) -> [String: Probe] {
  let half = view.bounds.width / 2
  let row = { (line: Int, column: CGFloat) in
    CGRect(x: 4 + column * (half - 8), y: 43 + CGFloat(line) * 44, width: half - 12, height: 40)
  }
  let line = { (y: CGFloat) in
    Probe.mark(CGRect(x: 4, y: y - 2, width: view.bounds.width - 8, height: 6), background: CGPoint(x: 4, y: y - 2))
  }
  var probes: [String: Probe] = [
    "header.1": .text(CGRect(x: 4, y: 6, width: half - 40, height: 30), "Name"),
    "header.2": .text(CGRect(x: half - 8, y: 6, width: half, height: 30), "Color"),
    "cell.1": .text(row(0, 0), "One"), "cell.2": .text(row(0, 1), "Red"),
    "next.1": .text(row(1, 0), "Four"),
    "line": line(84), "next.line": line(128),
    "line.color": .color(CGPoint(x: half, y: 84.25)),
    "sort": .mark(CGRect(x: 70, y: 6, width: 40, height: 30), background: CGPoint(x: 70, y: 6)),
    "disclosure": .mark(CGRect(x: 420, y: 46, width: 56, height: 34), background: CGPoint(x: 420, y: 46)),
    "selected": .extent(CGPoint(x: 17, y: 107)),
  ]
  // Where the words are, for the comparison: SwiftUI has no labels to ask.
  for line in 0..<3 {
    for column in 0..<2 {
      probes["words.\(line).\(column)"] = .markOnFill(row(line, CGFloat(column)).insetBy(dx: 14, dy: 4))
    }
  }
  return probes
}
