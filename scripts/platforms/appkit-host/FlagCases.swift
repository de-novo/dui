// Flags of buttons that change how AppKit draws them in one state or one place, and palettes: menus
// whose items stand beside each other.
import AppKit

private func button(_ change: (NSButton) -> Void, title: String = "Button", image: NSImage? = nil) -> NSButton {
  let button = image.map { NSButton(title: title, image: $0, target: nil, action: nil) } ?? NSButton(title: title, target: nil, action: nil)
  button.bezelStyle = .push
  change(button)
  return button
}

private let side: CGFloat = 14
private let picture: Facts = ["icon": [block(side, side)]]

private func flag(_ part: String, _ source: String, kind: String = "button", variant: String? = nil, states: [[String]] = [[]], width: CGFloat? = nil, given: Facts = [:], image: Bool = false, _ change: @escaping (NSButton) -> Void) -> Spec {
  Spec(
    kind: kind, variant: variant, source: source, states: states, part: part, width: width, given: given, counts: [part: 1],
    make: { button(change, image: image ? blockImage(side) : nil) })
}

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
  flag("dimmed", "NSButtonCell.imageDimsWhenDisabled", states: [["disabled"]], given: picture, image: true) { _ in },
  flag("undimmed", "NSButtonCell.imageDimsWhenDisabled", states: [["disabled"]], given: picture, image: true, cell { $0.imageDimsWhenDisabled = false }),
  flag("pressed-unshown", "NSButtonCell.highlightsBy", states: pressing, cell { $0.highlightsBy = [] }),
  flag("pressed-contents", "NSButtonCell.highlightsBy", states: pressing, cell { $0.highlightsBy = .contentsCellMask }),
  flag("pressed-background", "NSButtonCell.highlightsBy", states: pressing, cell { $0.highlightsBy = .changeBackgroundCellMask }),
  flag("pressed-in", "NSButtonCell.highlightsBy", states: pressing, cell { $0.highlightsBy = .pushInCellMask }),
  flag("pressed-gray", "NSButtonCell.highlightsBy", states: pressing, cell { $0.highlightsBy = .changeGrayCellMask }),
  flag("checked-in", "NSButtonCell.showsStateBy", kind: "toggle-button", states: checking) { $0.setButtonType(.pushOnPushOff); ($0.cell as? NSButtonCell)?.showsStateBy = .pushInCellMask },
  flag("checked-gray", "NSButtonCell.showsStateBy", kind: "toggle-button", states: checking) { $0.setButtonType(.pushOnPushOff); ($0.cell as? NSButtonCell)?.showsStateBy = .changeGrayCellMask },
  flag("checked-unshown", "NSButtonCell.showsStateBy", kind: "toggle-button", states: checking) { $0.setButtonType(.pushOnPushOff); ($0.cell as? NSButtonCell)?.showsStateBy = [] },
  flag("checked-contents", "NSButtonCell.showsStateBy", kind: "toggle-button", states: checking) { $0.setButtonType(.pushOnPushOff); ($0.cell as? NSButtonCell)?.showsStateBy = .contentsCellMask },
  flag("checked-background", "NSButtonCell.showsStateBy", kind: "toggle-button", states: checking) { $0.setButtonType(.pushOnPushOff); ($0.cell as? NSButtonCell)?.showsStateBy = .changeBackgroundCellMask },
]

/// The colors of a palette.
private let swatchColors: [[Double]] = [[1, 0, 0], [0, 0.6, 0], [0, 0, 1]]

/// A palette inside a menu, between two items.
private func palette(_ part: String, chosen: Int? = nil) -> Spec {
  let swatches: [Facts] = swatchColors.enumerated().map { at, color in
    ["kind": "menu-item", "variant": "swatch", "states": at == chosen ? ["checked"] : [], "given": ["color": hex(color.map { Int(($0 * 255).rounded()) } + [255])], "slots": ["label": [""]]]
  }
  let group: Facts = ["kind": "menu", "variant": "palette", "slots": ["content": swatches]]
  return Spec(
    kind: "menu", variant: nil, source: "NSMenu.palette(colors:titles:template:onSelectionChange:)", part: part,
    given: ["content": [["kind": "menu-item", "slots": ["label": ["Cut"]]], group, ["kind": "menu-item", "slots": ["label": ["Paste as text"]]]]],
    stage: { scene in
      let own = NSMenu.palette(colors: swatchColors.map { NSColor(srgbRed: $0[0], green: $0[1], blue: $0[2], alpha: 1) })
      if let chosen { own.items[chosen].state = .on }
      let menu = NSMenu(title: "")
      menu.addItem(NSMenuItem(title: "Cut", action: nil, keyEquivalent: ""))
      let holder = NSMenuItem(title: "Color", action: nil, keyEquivalent: "")
      holder.submenu = own
      menu.addItem(holder)
      menu.addItem(NSMenuItem(title: "Paste as text", action: nil, keyEquivalent: ""))
      return openMenu(menu, in: scene, highlight: 0)
    }, make: { NSView() })
}

let paletteSpecs: [Spec] = [palette("palette"), palette("palette-chosen", chosen: 1)]
