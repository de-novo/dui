// Palettes: menus whose items stand beside each other in one row of another menu, as discs of a color
// or as pictures.
import AppKit

private let discColors: [[Double]] = [[1, 0, 0], [0, 0.6, 0], [0, 0, 1], [1, 0.8, 0], [0.6, 0, 0.6], [0, 0.6, 0.6], [0.4, 0.4, 0.4], [0.8, 0.4, 0]]

private struct PaletteCase {
  var part: String
  var count = 3
  var chosen: Int? = nil
  var last = "Paste as text"
  /// The size of the pictures that stand in place of the discs.
  var picture: (width: CGFloat, height: CGFloat)? = nil
  var isEnabled = true
}

private func swatches(_ one: PaletteCase) -> [Facts] {
  discColors.prefix(one.count).enumerated().map { at, color in
    let states: Facts = ["kind": "menu-swatch", "states": (at == one.chosen ? ["checked"] : []) + (one.isEnabled ? [] : ["disabled"])]
    let shown: Facts = one.picture.map { ["slots": ["icon": [block($0.width, $0.height)]]] } ?? ["given": ["accentColor": hex(color.map { Int(($0 * 255).rounded()) } + [255])]]
    return states.merging(shown) { $1 }
  }
}

private func palette(_ one: PaletteCase) -> NSMenu {
  guard let picture = one.picture else { return .palette(colors: discColors.prefix(one.count).map { NSColor(srgbRed: $0[0], green: $0[1], blue: $0[2], alpha: 1) }) }
  let menu = NSMenu(title: "")
  menu.presentationStyle = .palette
  menu.autoenablesItems = false
  for _ in 0..<one.count {
    let item = NSMenuItem(title: "", action: nil, keyEquivalent: "")
    item.image = blockImage(picture.width, picture.height)
    item.isEnabled = one.isEnabled
    menu.addItem(item)
  }
  return menu
}

private func shown(_ one: PaletteCase, in scene: Scene) -> Staged {
  let own = palette(one)
  if let chosen = one.chosen { own.items[chosen].state = .on }
  let menu = NSMenu(title: "")
  let holder = NSMenuItem(title: "Color", action: nil, keyEquivalent: "")
  holder.submenu = own
  for item in [NSMenuItem(title: "Cut", action: nil, keyEquivalent: ""), holder, NSMenuItem(title: one.last, action: nil, keyEquivalent: "")] { menu.addItem(item) }
  return openMenu(menu, in: scene, highlight: 0)
}

/// Where the row of the palette is, under the first item of the menu, and its first two discs.
private let middle: CGFloat = 44.5
private func palettes(_ one: PaletteCase) -> [String: Probe] {
  let mark: [String: Probe] = one.chosen == nil ? [:] : ["mark": .markOnFill(NSRect(x: 52.5, y: middle - 6, width: 12, height: 12))]
  if one.picture != nil { return ["discs": .segments(middle), "ground": .color(55, 48)] }
  if one.count > 3 { return ["discs": .segments(middle)] }
  return mark.merging([
    "discs": .segments(middle), "disc": .fill(NSRect(x: 14, y: middle - 11, width: 24, height: 22), background: (14, middle)), "inside": .extent(26.5, middle),
  ]) { $1 }
}

let paletteSpecs: [Spec] = [
  PaletteCase(part: "palette"), PaletteCase(part: "palette-chosen", chosen: 1), PaletteCase(part: "palette-wide", last: "Paste without its own style"),
  PaletteCase(part: "palette-many", count: 8), PaletteCase(part: "palette-two", count: 2), PaletteCase(part: "palette-pictures", chosen: 1, picture: (16, 16)),
  PaletteCase(part: "palette-pictures-disabled", chosen: 1, picture: (16, 16), isEnabled: false),
  PaletteCase(part: "palette-pictures-wide", chosen: 1, picture: (32, 16)), PaletteCase(part: "palette-pictures-small", chosen: 1, picture: (8, 12)),
].map { one in
  let item = { (title: String) in ["kind": "menu-item", "slots": ["label": [title]]] as Facts }
  let group: Facts = ["kind": "menu-palette", "slots": ["content": swatches(one)]]
  return Spec(
    kind: "menu", variant: nil, source: "NSMenu.palette(colors:titles:template:onSelectionChange:)", part: one.part, probes: { _ in palettes(one) },
    given: ["content": [item("Cut"), group, item(one.last)]], stage: { shown(one, in: $0) }, make: { NSView() })
}
