// Flags of buttons that change how AppKit draws them in one state or one place.
import AppKit

private func button(_ change: (NSButton) -> Void, title: String = "Button", image: NSImage? = nil) -> NSButton {
  let button = image.map { NSButton(title: title, image: $0, target: nil, action: nil) } ?? NSButton(title: title, target: nil, action: nil)
  button.bezelStyle = .push
  change(button)
  return button
}

private let side: CGFloat = 14
private let picture: Facts = ["icon": [block(side, side)]]

/// The picture of a disabled button and the bezel around it, whose colors say how much is left of it.
private func pictureProbes(_ view: NSView) -> [String: Probe] {
  guard let button = view as? NSButton, let cell = button.cell as? NSButtonCell, button.image != nil else { return [:] }
  let place = cell.imageRect(forBounds: button.bounds)
  return ["picture": .color(place.midX, place.midY), "besidePicture": .color(place.minX - 1.5, place.midY)]
}

private func flag(_ part: String, _ source: String, kind: String = "button", variant: String? = nil, states: [[String]] = [[]], width: CGFloat? = nil, given: Facts = [:], image: Bool = false, _ change: @escaping (NSButton) -> Void) -> Spec {
  Spec(
    kind: kind, variant: variant, source: source, states: states, part: part, width: width, probes: { view in probes(for: kind)(view).merging(image ? pictureProbes(view) : [:]) { $1 } }, given: given, counts: [part: 1],
    make: { button(change, image: image ? blockImage(side) : nil) })
}

/// A mask that does not show a state leaves the picture as it is at rest, so there is no case for it.
/// Measured: the sets without `.pushInCellMask` and `.changeGrayCellMask` show no press, and those
/// without `.changeGrayCellMask` and `.changeBackgroundCellMask` do not show that a button is on.
private let pressing: [[String]] = [[], ["pressed"]]
private let checking: [[String]] = [[], ["checked"], ["pressed"]]

private func cell(_ change: @escaping (NSButtonCell) -> Void) -> (NSButton) -> Void {
  { button in (button.cell as? NSButtonCell).map(change) }
}

let flagSpecs: [Spec] = [
  flag("hugging", "NSButton.imageHugsTitle", width: 160, given: picture, image: true) { $0.imageHugsTitle = true },
  flag("hover-border", "NSButton.showsBorderOnlyWhileMouseInside", states: [[], ["disabled"], ["pressed"]]) { $0.showsBorderOnlyWhileMouseInside = true },
  flag("hover-border", "NSButton.showsBorderOnlyWhileMouseInside", variant: "accessory-bar", states: [[], ["disabled"], ["pressed"]]) { ($0.bezelStyle, $0.showsBorderOnlyWhileMouseInside) = (.accessoryBar, true) },
  flag("hover-border", "NSButton.showsBorderOnlyWhileMouseInside", variant: "accessory-bar-action", states: [[], ["disabled"], ["pressed"]]) { ($0.bezelStyle, $0.showsBorderOnlyWhileMouseInside) = (.accessoryBarAction, true) },
  flag("hover-border", "NSButton.showsBorderOnlyWhileMouseInside", variant: "toolbar", states: [[], ["disabled"], ["pressed"]]) { ($0.bezelStyle, $0.showsBorderOnlyWhileMouseInside) = (.toolbar, true) },
  flag("undimmed", "NSButtonCell.imageDimsWhenDisabled", states: [["disabled"]], given: picture, image: true, cell { $0.imageDimsWhenDisabled = false }),
  flag("pressed-in", "NSButtonCell.highlightsBy", states: pressing, cell { $0.highlightsBy = .pushInCellMask }),
  flag("pressed-gray", "NSButtonCell.highlightsBy", states: pressing, cell { $0.highlightsBy = .changeGrayCellMask }),
  flag("checked-gray", "NSButtonCell.showsStateBy", kind: "toggle-button", states: checking) { $0.setButtonType(.pushOnPushOff); ($0.cell as? NSButtonCell)?.showsStateBy = .changeGrayCellMask },
  flag("checked-background", "NSButtonCell.showsStateBy", kind: "toggle-button", states: checking) { $0.setButtonType(.pushOnPushOff); ($0.cell as? NSButtonCell)?.showsStateBy = .changeBackgroundCellMask },
] + dimmedBezels.map { variant, bezel in
  // AppKit pales the picture of a disabled button, whatever its bezel.
  flag("dimmed", "NSButton.isEnabled", variant: variant, states: [["disabled"]], given: picture, image: true) { button in
    if let bezel { button.bezelStyle = bezel } else { button.isBordered = false }
  }
}

private let dimmedBezels: [(String?, NSButton.BezelStyle?)] = [
  (nil, .push), ("borderless", nil), ("toolbar", .toolbar), ("accessory-bar", .accessoryBar), ("accessory-bar-action", .accessoryBarAction), ("small-square", .smallSquare), ("flexible-push", .flexiblePush), ("badge", .badge),
]
