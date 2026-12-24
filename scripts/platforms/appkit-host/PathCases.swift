// The path controls the host draws: the way to a file, or its last step with the arrows of a menu.
import AppKit

private struct PathCase {
  var name: String? = nil
  var style: NSPathControl.Style = .standard
  var steps = ["Disk", "Users", "Notes"]
  var pictures: [CGFloat] = [16, 16, 16]
  var placeholder: String? = nil
  var width: CGFloat = 260
  var sizes: [NSControl.ControlSize] = [.regular]
  var states: [[String]] = [[]]
}

private func path(_ one: PathCase) -> NSPathControl {
  let control = NSPathControl()
  control.pathStyle = one.style
  control.pathItems = zip(one.steps, one.pictures).map { title, side in
    let item = NSPathControlItem()
    item.title = title
    if side > 0 { item.image = blockImage(side) }
    return item
  }
  control.placeholderString = one.placeholder
  return control
}

private func given(_ one: PathCase) -> Facts {
  if let placeholder = one.placeholder { return ["placeholder": [placeholder]] }
  return ["content": zip(one.steps, one.pictures).map { title, side in
    var slots: Facts = ["label": [title]]
    if side > 0 { slots["icon"] = [["block": ["color": "#008080"]]] }
    return ["kind": "path-item", "slots": slots] as Facts
  }]
}

/// The first step: its picture, and the color of the titles and of the marks between them; and
/// the arrows at the end of the pop-up style.
func pathParts(_ view: NSView) -> [String: Probe] {
  let (width, height) = (view.frame.width, view.frame.height)
  // The mark after the first step stands at the end of its room.
  let first = (view as? NSPathControl)?.cell.flatMap { $0 as? NSPathCell }.flatMap { cell in
    cell.pathComponentCells.first.map { cell.rect(of: $0, withFrame: view.bounds, in: view) }
  }
  let end = first?.maxX ?? 0
  return [
    "picture": .extent(13, height / 2),
    "chevron": .mark(NSRect(x: end - 7, y: 2, width: 7, height: height - 4), background: nil),
    "ink": .mark(NSRect(x: 4, y: 2, width: 60, height: height - 4), background: nil),
    "arrows": .mark(NSRect(x: width - 24, y: 2, width: 22, height: height - 4), background: nil),
    "upArrow": .fineMark(NSRect(x: width - 24, y: 2, width: 22, height: height / 2 - 2)),
    "downArrow": .fineMark(NSRect(x: width - 24, y: height / 2, width: 22, height: height / 2 - 2)),
  ]
}

private let threeSizes: [NSControl.ControlSize] = [.mini, .small, .regular]
private let pathCases: [PathCase] = [
  PathCase(sizes: allSizes), PathCase(states: [["disabled"]]), PathCase(name: "one", steps: ["Disk"]),
  PathCase(name: "texts", pictures: [0, 0, 0]), PathCase(name: "mixed", pictures: [16, 0, 16]),
  PathCase(name: "large-picture", steps: ["Disk", "Users"], pictures: [32, 32]),
  PathCase(name: "empty", steps: [], placeholder: "No file", width: 160, sizes: threeSizes),
  PathCase(style: .popUp, width: 200, sizes: threeSizes), PathCase(name: "text", style: .popUp, pictures: [0, 0, 0], width: 200),
  PathCase(name: "empty", style: .popUp, steps: [], placeholder: "No file", width: 160, sizes: threeSizes),
]

let pathSpecs: [Spec] = pathCases.map { one in
  Spec(
    kind: "path-control", variant: one.style == .popUp ? "pop-up" : nil,
    source: "NSPathControl.Style.\(one.style == .popUp ? "popUp" : "standard")", sizes: one.sizes, states: one.states,
    part: one.name, width: one.width, given: given(one),
    words: { view in
      guard let control = view as? NSPathControl, let cell = control.cell as? NSPathCell else { return [] }
      let (width, height) = (view.frame.width, view.frame.height)
      if one.placeholder != nil { return [NSRect(x: 4, y: 0, width: width - 30, height: height)] }
      let shown = one.style == .popUp ? Array(cell.pathComponentCells.suffix(1)) : cell.pathComponentCells
      let pictures = one.style == .popUp ? Array(one.pictures.suffix(1)) : one.pictures
      return zip(shown, pictures).map { step, side in
        let rect = cell.rect(of: step, withFrame: view.bounds, in: view)
        let before = side > 0 ? control.controlSize == .mini ? 18.0 : control.controlSize == .small ? 20 : 22 : 0
        return NSRect(x: rect.minX + before, y: 0, width: rect.width - before, height: height)
      }
    },
    unshown: one.style == .popUp ? max(0, one.steps.count - 1) : 0,
    make: { path(one) })
}
