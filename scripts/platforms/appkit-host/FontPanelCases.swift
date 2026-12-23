// The font panel before a font is chosen, never ordered in. A panel of its own comes out empty,
// so the host takes the shared one. The families it lists are those of the machine and reach its
// layers only on a screen, so the list stays empty here.
import AppKit

private var given: NSView?

private func staged(_ accessory: NSSize?, _ scene: Scene) -> Staged {
  let panel = NSFontPanel.shared
  panel.appearance = scene.appearance
  // The panel is wider with an accessory, and stays so once one was given or taken away. The case
  // without one runs in another process of the host.
  if let accessory, given == nil {
    given = blockView(accessory.width, accessory.height)
    panel.accessoryView = given
  }
  let frame = stagedPanel(panel, scene).frame
  settle(panel, frame)
  // The glass fades from the scene before to this one.
  RunLoop.main.run(until: Date().addingTimeInterval(1))
  // The backdrop of the whole window lets nothing of it through offscreen.
  return Staged(window: panel, frame: frame, layers: [panel.contentView!] + stagedBar(panel).layers)
}

private func probes(_ view: NSView) -> [String: Probe] {
  let end = view.frame.width - 38
  return [
    "sizes": .mark(NSRect(x: 269, y: 12, width: 18, height: 14), background: nil),
    "magnifier": .mark(NSRect(x: 306, y: 11, width: 14, height: 16), background: nil),
    "words": .mark(NSRect(x: 323, y: 11, width: 48, height: 16), background: nil),
    "pill": .color(end, 19), "pillRim": .color(end, 8.25),
    "shadowOver": .color(end, 7.25), "shadowOver2": .color(end, 4.25), "shadowUnder": .color(end, 30.75), "shadowUnder2": .color(end, 35.75), "shadowUnder3": .color(end, 40.75),
    "sheetOver": .color(125, 37.25), "sheetOver2": .color(125, 34.25), "sheetUnder": .color(125, 492.75), "sheetUnder2": .color(125, 496.25), "sheetUnder3": .color(125, 499.25),
  ]
}

private func fontPanelSpec(_ accessory: NSSize?) -> Spec {
  let slots: Facts = accessory.map { ["accessory": [block($0.width, $0.height)]] } ?? [:]
  return Spec(
    kind: "font-picker", variant: nil, source: "NSFontPanel", part: accessory == nil ? nil : "accessory", probes: probes,
    given: slots, scenes: Scene.all.reversed(), stage: { staged(accessory, $0) }, make: { NSView() })
}

let fontPanelSpecs = [fontPanelSpec(nil), fontPanelSpec(NSSize(width: 300, height: 30))]
