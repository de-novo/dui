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

/// AppKit centers the title in the whole window, not in the button, so the window has no title bar,
/// as the one in the menu bar has none.
private func statusSpec(_ part: String?, title: String?, hasImage: Bool, isEnabled: Bool = true, looksDisabled: Bool = false) -> Spec {
  var given: Facts = [:]
  if let title { given["label"] = [title] }
  if hasImage { given["icon"] = [block(side, side)] }
  return Spec(
    kind: "status-item", variant: nil, source: "NSStatusItem.button", states: [isEnabled && !looksDisabled ? [] : ["disabled"]], part: part, given: given,
    words: { view in
      guard title != nil, let cell = (view as? NSButton)?.cell as? NSButtonCell else { return [] }
      return [cell.titleRect(forBounds: view.bounds)]
    },
    stage: { scene in
      let button = statusButton(title, hasImage ? blockImage(side) : nil)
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
]
