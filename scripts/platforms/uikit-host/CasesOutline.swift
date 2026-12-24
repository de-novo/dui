// Rows that hold other rows: the group of SwiftUI that opens under its title, alone and in the
// lists of each style, which is also how a list or a group with `children` shows its data.
import SwiftUI

private struct Entry: Identifiable {
  let id: String
  var children: [Entry]? = nil
}

private let tree = [Entry(id: "Fruit", children: [Entry(id: "Apple"), Entry(id: "Pear")]), Entry(id: "Last")]

private func row(_ title: String, depth: Int = 0, open: Bool? = nil) -> Facts {
  var numbers: [String: Int] = depth == 0 ? [:] : ["depth": depth]
  if open != nil { numbers["children"] = 1 }
  return inner("list-row", state: open == true ? ["expanded"] : [], ["content": [title]]).merging(["numbers": numbers]) { $1 }
}

@ViewBuilder private func styled(_ list: some View, _ variant: String) -> some View {
  switch variant {
  case "grouped": list.listStyle(.grouped)
  case "plain": list.listStyle(.plain)
  case "inset": list.listStyle(.inset)
  default: list.listStyle(.insetGrouped)
  }
}

/// Each row's text, the arrow at its end and the line under it, after what every list is asked.
private func outlineRowProbes(_ view: UIView) -> [String: Probe] {
  guard let list = view as? HostedList else { return [:] }
  var probes = listSectionProbes(list)
  for (at, row) in (list.places["rows"] ?? []).enumerated() {
    let clear = CGPoint(x: row.midX, y: row.midY)
    probes["title.\(at)"] = .mark(CGRect(x: row.minX + 6, y: row.minY + 6, width: row.width / 2 - 8, height: row.height - 12), background: clear)
    probes["arrow.\(at)"] = .mark(CGRect(x: row.maxX - 50, y: row.minY + 6, width: 46, height: row.height - 12), background: clear)
    probes["line.\(at)"] = .extent(CGPoint(x: row.midX, y: row.maxY - 0.75))
  }
  return probes
}

private func groupProbes(_ view: UIView) -> [String: Probe] {
  let (width, clear) = (view.bounds.width, CGPoint(x: view.bounds.midX - 60, y: 1))
  let (title, content) = (CGRect(x: 0, y: 0, width: 60, height: 26), CGRect(x: 0, y: 26, width: width, height: view.bounds.height - 26))
  let probes: [String: Probe] = ["words.title": .text(title, "More"), "arrow": .mark(CGRect(x: width - 40, y: 0, width: 40, height: 26), background: clear)]
  return content.height > 8 ? probes.merging(["words.content": .text(content, "All")]) { $1 } : probes
}

private func list(_ variant: String, _ example: String, _ rows: [Facts], _ make: @escaping () -> some View) -> Spec {
  let content = [inner("list-section", variant: variant, ["content": rows])]
  return Spec(
    kind: "list", variant: variant, example: example, source: "SwiftUI.DisclosureGroup",
    ownProbes: outlineRowProbes, slots: ["content": content], numbers: ["sections": 1], make: { HostedList(styled(make(), variant), shows: content) })
}

private func cases(_ variant: String) -> [Spec] {
  let open = [row("Fruit", open: true), row("Apple", depth: 1), row("Pear", depth: 1, open: true), row("Seed", depth: 2), row("Last")]
  return [
    list(variant, "outline-closed", [row("Fruit", open: false), row("Last")]) { List(tree, children: \.children) { Text($0.id) } },
    list(variant, "outline-open", open) {
      List {
        DisclosureGroup("Fruit", isExpanded: .constant(true)) {
          Text("Apple")
          DisclosureGroup("Pear", isExpanded: .constant(true)) { Text("Seed") }
        }
        Text("Last")
      }
    },
  ]
}

private func group(_ isOpen: Bool) -> Spec {
  Spec(
    kind: "expander", variant: nil, source: "SwiftUI.DisclosureGroup", states: isOpen ? [["expanded"]] : [[]], ownProbes: groupProbes, slots: ["title": ["More"], "content": isOpen ? ["All"] : []],
    make: { hosted(DisclosureGroup("More", isExpanded: .constant(isOpen)) { Text("All") }.frame(width: 240)) })
}

let outlineSpecs: [Spec] = ["inset-grouped", "grouped", "plain", "inset"].flatMap(cases) + [group(false), group(true)]
