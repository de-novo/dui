// Groups of radio buttons as SwiftUI lays out the choices of a picker: beside its label, one below
// the other or in a row.
import AppKit
import SwiftUI

private let choices = ["Tea", "Milk", "Coffee"]
private let chosen = "Milk"

private func picker(_ change: (AnyView) -> AnyView) -> NSHostingView<AnyView> {
  let picker = Picker("Drink", selection: .constant(chosen)) { ForEach(choices, id: \.self) { Text($0).tag($0) } }
  // At the top left: SwiftUI would center it in a frame of whole points.
  return NSHostingView(rootView: AnyView(change(AnyView(picker)).fixedSize().frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)))
}

private func buttons(in view: NSView) -> [NSButton] {
  view.subviews.flatMap { ($0 as? NSButton).map { [$0] } ?? buttons(in: $0) }
}

/// The label before the first circle, and the title after each one, which SwiftUI draws itself.
private func words(labelled: Bool) -> (NSView) -> [NSRect] {
  { view in
    let circles = buttons(in: view).map { place($0, in: view) }
    let titles = circles.enumerated().map { at, circle in
      let next = circles.dropFirst(at + 1).first { $0.minY == circle.minY }?.minX ?? view.bounds.width
      return NSRect(x: circle.maxX, y: circle.minY, width: next - circle.maxX, height: circle.height)
    }
    guard labelled, let first = circles.first else { return titles }
    return [NSRect(x: 0, y: first.minY, width: first.minX, height: first.height)] + titles
  }
}

private func group(
  _ part: String?, variant: String? = nil, labelled: Bool = true, sizes: [NSControl.ControlSize] = [], states: [[String]] = [[]],
  _ change: @escaping (AnyView) -> AnyView
) -> Spec {
  let shown: [Facts] = choices.map { ["kind": "radio-item", "states": $0 == chosen ? ["checked"] : [], "slots": ["label": [$0]]] }
  let slots: Facts = labelled ? ["caption": ["Drink"], "content": shown] : ["content": shown]
  return Spec(
    kind: "radio-group", variant: variant, source: "SwiftUI.RadioGroupPickerStyle", sizes: sizes, states: states, part: part,
    given: slots, words: words(labelled: labelled), reads: (labelled ? ["Drink"] : []) + choices, make: { picker(change) })
}

let radioSpecs: [Spec] = [
  group(nil, sizes: [.mini, .small, .regular, .large], states: [[], ["disabled"]]) { AnyView($0.pickerStyle(.radioGroup)) },
  group("inline") { AnyView($0.pickerStyle(.inline)) },
  group("bare", labelled: false) { AnyView($0.pickerStyle(.radioGroup).labelsHidden()) },
  group(nil, variant: "horizontal") { AnyView($0.pickerStyle(.radioGroup).horizontalRadioGroupLayout()) },
]
