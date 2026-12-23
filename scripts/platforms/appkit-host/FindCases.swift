// The find bar of a text view: the bar AppKit puts over the text, with its own field and buttons.
import AppKit

private struct FindCase {
  var name: String? = nil
  var text = ""
  var replaces = false
}

private let width: CGFloat = 420

private func first<Kind: NSView>(_ kind: Kind.Type, in view: NSView) -> Kind? {
  (view as? Kind) ?? view.subviews.lazy.compactMap { first(kind, in: $0) }.first
}

private var kept: [NSView] = []

/// The bar alone, over a text it would search.
private func staged(_ one: FindCase, _ scene: Scene) -> Staged {
  let scroll = NSTextView.scrollableTextView()
  scroll.frame = NSRect(x: 0, y: 0, width: width, height: 120)
  kept.append(scroll)
  guard let text = scroll.documentView as? NSTextView else { fatalError("no text view") }
  text.usesFindBar = true
  let action = NSMenuItem()
  action.tag = (one.replaces ? NSTextFinder.Action.showReplaceInterface : .showFindInterface).rawValue
  text.performTextFinderAction(action)
  let staged = stagedLayers(scroll, in: scene)
  guard let bar = scroll.findBarView, let field = first(NSSearchField.self, in: bar) else { fatalError("no find bar") }
  // AppKit may fill the field with what was last searched for on this Mac.
  field.stringValue = one.text
  staged.window.makeFirstResponder(nil)
  settle(staged.window)
  // The fill and the line under the bar belong to the scroll view.
  return Staged(window: staged.window, frame: bar, layers: [scroll])
}

private func probes(_ one: FindCase) -> [String: Probe] {
  let height: CGFloat = one.replaces ? 58 : 32
  let arrows = { (x: CGFloat) in Probe.markOnFill(NSRect(x: x, y: 9, width: 12, height: 14)) }
  var probes: [String: Probe] = [
    "line": .extent(200, height - 0.5), "menuArrow": .mark(NSRect(x: 26, y: 12.5, width: 7, height: 6), background: nil),
    "previous": arrows(257), "next": arrows(275), "between": .extent(272, 16), "track": .fill(NSRect(x: 252, y: 3, width: 40, height: 26), background: (253, 4)),
  ]
  // The fields: their round box with its border, the fill inside it, and the marks in it.
  probes.merge([
    "field": .fill(NSRect(x: 4, y: 3, width: 247, height: 25), background: (4.5, 3.5)), "fieldBorder": .color(150, 5.5), "fieldFill": .color(150, 8),
    "magnifier": .mark(NSRect(x: 14, y: 8, width: 12, height: 16), background: nil), "placeholder": .mark(NSRect(x: 35, y: 9, width: 30, height: 14), background: nil),
  ]) { $1 }
  if !one.text.isEmpty {
    probes["clear"] = .mark(NSRect(x: 228, y: 8, width: 15, height: 16), background: nil)
    probes["cross"] = .markOnFill(NSRect(x: 232.5, y: 13, width: 6, height: 6))
  }
  if one.replaces {
    probes["replaceField"] = .fill(NSRect(x: 4, y: 28, width: 247, height: 26), background: (4.5, 28.25))
    probes["replaceEdge"] = .edgeStart(y: 29.5, x: 4, at: (150, 29.5))
    probes["replaceTrack"] = .fill(NSRect(x: 252, y: 28, width: 100, height: 26), background: (253, 29))
  }
  return probes
}

private func words(_ one: FindCase) -> [NSRect] {
  let first = [NSRect(x: 34, y: 8, width: 60, height: 16), NSRect(x: 304, y: 8, width: 34, height: 16), NSRect(x: 368, y: 8, width: 46, height: 16)]
  return first + (one.replaces ? [NSRect(x: 13, y: 33, width: 60, height: 16), NSRect(x: 262, y: 33, width: 46, height: 16), NSRect(x: 322, y: 33, width: 24, height: 16)] : [])
}

let findSpecs: [Spec] = [FindCase(), FindCase(name: "text", text: "milk"), FindCase(name: "replace", replaces: true)].map { one in
  Spec(
    kind: "find-bar", variant: nil, source: "NSTextView.usesFindBar", part: one.name, probes: { _ in probes(one) },
    given: one.text.isEmpty ? [:] : ["text": [one.text]], counts: one.replaces ? ["replaces": 1] : [:], words: { _ in words(one) },
    stage: { staged(one, $0) }, make: { NSView() })
}
