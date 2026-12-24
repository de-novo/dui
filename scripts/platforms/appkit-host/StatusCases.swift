// The button of a status item. Its place in the menu bar belongs to the window server, but the
// button is a view that draws in any window, without what the menu bar puts behind it.
import AppKit

private let side: CGFloat = 16

private func statusButton(_ title: String?, _ image: NSImage?) -> NSStatusBarButton {
  let button = NSStatusBarButton(frame: NSRect(x: 0, y: 0, width: 60, height: NSStatusBar.system.thickness))
  button.title = title ?? ""
  button.image = image
  button.imagePosition = image == nil ? .noImage : title == nil ? .imageOnly : .imageLeading
  return button
}

private func picture(_ color: [Int]) -> NSImage {
  NSImage(size: NSSize(width: side, height: side), flipped: false) { area in
    let parts = color.map { CGFloat($0) / 255 }
    NSColor(srgbRed: parts[0], green: parts[1], blue: parts[2], alpha: 1).setFill()
    area.fill()
    return true
  }
}

/// AppKit centers the title in the whole window, not in the button, so the window has no title bar,
/// as the one in the menu bar has none.
private func statusSpec(_ part: String?, title: String?, hasImage: Bool, isEnabled: Bool = true, looksDisabled: Bool = false, colored color: [Int]? = nil) -> Spec {
  var given: Facts = [:]
  if let title { given["label"] = [title] }
  if hasImage { given["icon"] = [color.map { ["block": ["width": number(side), "height": number(side), "color": hex($0)]] } ?? block(side, side)] }
  return Spec(
    kind: "status-item", variant: nil, source: "NSStatusItem.button", states: [isEnabled && !looksDisabled ? [] : ["disabled"]], part: part, given: given,
    words: { view in
      guard title != nil, let cell = (view as? NSButton)?.cell as? NSButtonCell else { return [] }
      return [cell.titleRect(forBounds: view.bounds)]
    },
    stage: { scene in
      let button = statusButton(title, hasImage ? color.map(picture) ?? blockImage(side) : nil)
      button.isEnabled = isEnabled
      button.appearsDisabled = looksDisabled
      button.setFrameSize(button.fittingSize)
      return stagedLayers(button, in: scene, style: [.borderless])
    }, make: { NSView() })
}

let statusSpecs: [Spec] = [
  statusSpec(nil, title: "Words", hasImage: false), statusSpec(nil, title: "Words", hasImage: false, isEnabled: false),
  statusSpec("picture", title: nil, hasImage: true), statusSpec("both", title: "Words", hasImage: true),
  statusSpec("dimmed", title: "Words", hasImage: true, looksDisabled: true), statusSpec("both-disabled", title: "Words", hasImage: true, isEnabled: false),
] + [("black", [0, 0, 0, 255]), ("white", [255, 255, 255, 255]), ("red", [255, 0, 0, 255]), ("green", [0, 255, 0, 255]), ("blue", [0, 0, 255, 255])].map { name, color in
  // How AppKit pales a picture, whatever its color.
  statusSpec("\(name)-picture", title: nil, hasImage: true, isEnabled: false, colored: color)
}
