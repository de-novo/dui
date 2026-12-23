// The drawer of a window, open at each of its edges. Neither the window nor the drawer is ever
// ordered in, and the drawer still slides to its open state.
import AppKit

private let content = NSSize(width: 120, height: 90)
private var kept: [(NSWindow, NSDrawer)] = []

private func staged(_ edge: NSRectEdge, _ scene: Scene) -> Staged {
  let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 166, height: 122), styleMask: [.titled], backing: .buffered, defer: false)
  window.isReleasedWhenClosed = false
  window.appearance = scene.appearance
  let drawer = NSDrawer(contentSize: content, preferredEdge: edge)
  let view = blockView(content.width, content.height)
  drawer.contentView = view
  drawer.parentWindow = window
  kept.append((window, drawer))
  let sheet = view.window!
  sheet.appearance = scene.appearance
  if scene.active { window.becomeMain(); window.becomeKey() }
  drawer.open(on: edge)
  for _ in 0..<40 where drawer.state != NSDrawer.State.openState.rawValue { RunLoop.main.run(until: Date().addingTimeInterval(0.05)) }
  return stagedPanel(sheet, scene)
}

/// The lines of the bevel, each half a point thick, and the faces between them.
private func probes(_ view: NSView) -> [String: Probe] {
  let (x, y, end) = (CGFloat(40), CGFloat(30), view.frame.height)
  return [
    "lit": .color(x, 0.25), "litInner": .color(x, 0.75), "shade": .color(x, end - 0.25), "shadeInner": .color(x, end - 0.75),
    "side": .color(0.25, y), "sideInner": .color(0.75, y), "band": .color(2.5, y), "page": .color(6.5, y),
    "pageTop": .color(x, 5.25), "pageBottom": .color(x, end - 5.25), "grip": .color(view.frame.width - 2.5, end / 2),
  ]
}

let drawerSpecs: [Spec] = [(nil, NSRectEdge.maxX), ("left", .minX), ("top", .maxY), ("bottom", .minY)].map { variant, edge in
  Spec(kind: "drawer", variant: variant, source: "NSDrawer", probes: probes, given: ["content": [block(content.width, content.height)]], stage: { staged(edge, $0) }, make: { NSView() })
}
