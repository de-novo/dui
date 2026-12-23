// The tabs of a window: windows that share one title bar, with a track under it on which the
// tab of the window in front stands. None of the windows is ever ordered in.
import AppKit

private struct WindowTabCase {
  var name: String? = nil
  var count = 2
  var selected = 0
  var accessory = false
  /// Three tabs come out in whole points here. Of two tabs AppKit makes the first the smaller
  /// one, by half a point to a point more than an equal share, whatever the width is.
  var width: CGFloat { count == 3 ? 481 : 480 }
}

private let titles = ["Alpha", "Beta", "Gamma"]
private let height: CGFloat = 28
private var kept: [NSWindow] = []

private func window(_ title: String, _ width: CGFloat, _ scene: Scene) -> BarWindow {
  let window = BarWindow(
    contentRect: NSRect(x: 0, y: 0, width: width, height: 60), styleMask: [.titled, .closable, .resizable],
    backing: .buffered, defer: true)
  window.isReleasedWhenClosed = false
  window.isActive = scene.active
  window.appearance = scene.appearance
  window.title = title
  window.tabbingMode = .preferred
  kept.append(window)
  return window
}

/// The bar with the tabs, by its size: AppKit names no view for it.
private func bar(in view: NSView, _ width: CGFloat) -> NSView? {
  view.frame.size == NSSize(width: width, height: height) ? view : view.subviews.lazy.compactMap { bar(in: $0, width) }.first
}

private func staged(_ one: WindowTabCase, _ scene: Scene) -> Staged {
  let windows = titles.prefix(one.count).map { window($0, one.width, scene) }
  let front = windows[one.selected]
  if one.accessory { windows.last!.tab.accessoryView = blockView(12, 12).sized() }
  for (at, other) in windows.enumerated() where at != one.selected {
    // `below` puts a tab right before the front one, `above` right after it.
    if at < one.selected { front.addTabbedWindow(other, ordered: .below) }
  }
  for other in windows[(one.selected + 1)...].reversed() { front.addTabbedWindow(other, ordered: .above) }
  if scene.active {
    front.becomeKey()
    front.becomeMain()
  }
  settle(front)
  guard let bar = bar(in: front.contentView!.superview!, one.width) else { fatalError("the window shows no tabs") }
  return Staged(window: front, frame: bar, layers: [bar])
}

private func middle(_ one: WindowTabCase, _ at: Int) -> CGFloat {
  let room = (one.width - 19) / CGFloat(one.count)
  return 9.5 + room * (CGFloat(at) + 0.5)
}

private func probes(_ one: WindowTabCase) -> [String: Probe] {
  let (chosen, other) = (middle(one, one.selected), middle(one, one.selected == 0 ? 1 : 0))
  let ink = { (x: CGFloat) in NSRect(x: x - 24, y: 7, width: 48, height: 15) }
  var probes: [String: Probe] = [
    "pill": .extent(chosen + 30, 14), "pillRim": .color(chosen, 2.25), "pillRimInner": .color(chosen, 2.75), "chosenInk": .markOnFill(ink(chosen)),
    "track": .color(other + 60, 14), "ink": .markOnFill(ink(other)), "shape": .fill(NSRect(x: -4, y: -4, width: 40, height: 36), background: (2, 2)),
  ]
  // The shadow of the front tab on the track beside it.
  let edge = one.selected == 0 ? 9 + (one.width - 20) / CGFloat(one.count) : 0
  if edge > 0 { for (at, x) in ([0.5, 2, 4, 7, 11, 16, 22, 30] as [CGFloat]).enumerated() { probes["shade\(at)"] = .color(edge + x, 14) } }
  if one.count == 3 && one.selected == 0 { probes["between"] = .extent(9.5 + (one.width - 19) * 2 / 3, 14) }
  if one.accessory { probes["accessory"] = .extent(one.width - 20, 14) }
  return probes
}

private func given(_ one: WindowTabCase) -> Facts {
  ["content": titles.prefix(one.count).enumerated().map { at, title in
    var slots: Facts = ["label": [title]]
    if one.accessory && at == one.count - 1 { slots["accessory"] = [block(12, 12)] }
    return ["kind": "tab-bar-item", "state": at == one.selected ? ["selected"] : [], "slots": slots] as Facts
  }]
}

let windowTabSpecs: [Spec] = [
  WindowTabCase(), WindowTabCase(name: "three", count: 3), WindowTabCase(name: "middle", count: 3, selected: 1), WindowTabCase(name: "last", selected: 1),
  WindowTabCase(name: "accessory", accessory: true),
].map { one in
  Spec(
    kind: "tab-bar", variant: "window", source: "NSWindow.addTabbedWindow(_:ordered:)", part: one.name, probes: { _ in probes(one) }, given: given(one),
    words: { _ in (0..<one.count).map { NSRect(x: middle(one, $0) - 26, y: 6, width: 52, height: 16) } },
    stage: { staged(one, $0) }, make: { NSView() })
}
