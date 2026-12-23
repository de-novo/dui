// The disclosure triangle: alone as AppKit's button, and before the label of SwiftUI's group with
// what the group shows once it is open.
import AppKit
import SwiftUI

extension EnvironmentValues {
  /// Whether the group is open, which `apply` sets for the state `expanded`.
  @Entry var isDisclosed = false
}

private struct Group: View {
  @Environment(\.isDisclosed) private var isDisclosed
  var body: some View {
    DisclosureGroup("Details", isExpanded: .constant(isDisclosed)) { Text("Inside") }.frame(width: 160)
  }
}

private func group(_ states: [[String]], _ given: Facts, rows: [NSRect]) -> Spec {
  Spec(
    kind: "expander", variant: "group", source: "SwiftUI.DisclosureGroup", states: states, given: given, words: { _ in rows },
    make: { NSHostingView(rootView: AnyView(Group())) })
}

private let title = NSRect(x: 11, y: 0, width: 140, height: 24)

let disclosureSpecs: [Spec] = [
  Spec(
    kind: "expander", variant: nil, source: "NSButton.BezelStyle.disclosure", sizes: allSizes, states: [[], ["expanded"], ["disabled"]],
    make: {
      let button = NSButton(title: "", target: nil, action: nil)
      button.bezelStyle = .disclosure
      button.setButtonType(.onOff)
      return button
    }),
  group([[], ["disabled"]], ["title": ["Details"]], rows: [title]),
  group([["expanded"], ["disabled", "expanded"]], ["title": ["Details"], "content": ["Inside"]], rows: [title, NSRect(x: 40, y: 24, width: 80, height: 16)]),
]

/// The triangle, alone or at the start of the first row, and the label beside it.
func disclosure(_ view: NSView) -> [String: Probe] {
  if view is NSButton { return ["mark": .mark(view.bounds, background: nil)] }
  return ["mark": .mark(NSRect(x: -2, y: 0, width: 12, height: title.height), background: nil), "title": .mark(title, background: nil)]
}
