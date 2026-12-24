// The rows of a SwiftUI list while the user edits it: a circle before each row that can be chosen,
// a disc that deletes one, and a handle at the end that moves it.
import SwiftUI

private let names = ["Ada", "Bob", "Cleo"]

/// What the row of one name shows: `kinds` are the numbers of the model's row.
private func row(_ name: String, _ kinds: [String], chosen: Bool) -> Facts {
  let numbers = Dictionary(uniqueKeysWithValues: (kinds + (chosen ? ["chosen"] : [])).map { ($0, 1) })
  return inner("list-row", state: chosen ? ["selected"] : [], ["content": [name]]).merging(["numbers": numbers]) { $1 }
}

/// Each picture of a row: its shape on the row, and the sign on a shape that is filled.
private func editProbes(_ view: UIView) -> [String: Probe] {
  guard let list = view as? HostedList else { return [:] }
  var probes = listSectionProbes(list)
  for (at, frame) in pictureFrames(in: view).enumerated() {
    let around = frame.insetBy(dx: -1, dy: -1)
    probes["edit.\(at)"] = .fill(around, background: around.origin)
    probes["editInk.\(at)"] = .markOnFill(CGRect(x: frame.midX - 7, y: frame.midY - 7, width: 14, height: 14), least: 6)
  }
  return probes
}

private func list(_ variant: String, _ example: String, _ kinds: [String], chosen: String? = nil, _ make: @escaping () -> some View) -> Spec {
  let rows = names.map { row($0, kinds, chosen: $0 == chosen) }
  return Spec(
    kind: "list", variant: variant, example: example, source: "SwiftUI.EnvironmentValues.editMode", ownProbes: editProbes,
    slots: ["content": [inner("list-section", variant: variant, ["content": rows])]], numbers: ["sections": 1],
    make: { HostedList(variant == "plain" ? AnyView(make().listStyle(.plain)) : AnyView(make().listStyle(.insetGrouped))) })
}

private func rows(deletes: Bool, moves: Bool) -> some DynamicViewContent {
  ForEach(names, id: \.self) { Text($0) }.onDelete(perform: deletes ? { _ in } : nil).onMove(perform: moves ? { _, _ in } : nil)
}

private func choosing(deletes: Bool, moves: Bool) -> some View {
  List(selection: .constant(Set(["Bob"]))) { rows(deletes: deletes, moves: moves) }.environment(\.editMode, .constant(.active))
}

private func editing(deletes: Bool, moves: Bool) -> some View {
  List { rows(deletes: deletes, moves: moves) }.environment(\.editMode, .constant(.active))
}

let listEditSpecs: [Spec] = ["inset-grouped", "plain"].flatMap { variant in
  [
    list(variant, "edit-choose", ["choose"], chosen: "Bob") { choosing(deletes: false, moves: false) },
    list(variant, "edit-delete", ["editing", "delete"]) { editing(deletes: true, moves: false) },
    list(variant, "edit-move", ["reorder"]) { editing(deletes: false, moves: true) },
    list(variant, "edit-all", ["choose", "editing", "delete", "reorder"], chosen: "Bob") { choosing(deletes: true, moves: true) },
  ]
}
