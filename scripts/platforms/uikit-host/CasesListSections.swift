// The List of SwiftUI in its styles: sections with and without a title and a footer, rows of
// several heights, a chosen row and a link. SwiftUI makes it from a collection view, which
// answers for the places of the rows, titles, footers and lines; the texts are SwiftUI's own.
import SwiftUI
import UIKit

/// A list as tall as its content. The controller stays with its view.
final class HostedList: UIView {
  /// What stands in the list, as its case says it.
  let words: ListWords
  private let controller: UIHostingController<AnyView>

  init(_ list: some View, shows content: [Facts]) {
    words = ListWords(content)
    controller = UIHostingController(rootView: appTint.map { AnyView(list.tint(Color(cgColor: $0))) } ?? AnyView(list))
    super.init(frame: CGRect(x: 0, y: 0, width: 320, height: 1000))
    controller.safeAreaRegions = []
    controller.view.frame = bounds
    controller.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    addSubview(controller.view)
    measureHeight()
  }
  required init?(coder: NSCoder) { nil }

  /// SwiftUI fills its collection view only in a window that shows.
  private func measureHeight() {
    let window = UIWindow(frame: bounds)
    window.addSubview(self)
    window.isHidden = false
    settle()
    frame.size.height = firstView(UICollectionView.self, in: self)?.contentSize.height ?? 0
    settle()
    removeFromSuperview()
    window.isHidden = true
  }

  private func settle() {
    layoutIfNeeded()
    RunLoop.main.run(until: .now + 0.1)
    layoutIfNeeded()
  }

  /// The places the layout gives, by what stands there, from top to bottom.
  var places: [String: [CGRect]] {
    guard let layout = firstView(UICollectionView.self, in: self)?.collectionViewLayout else { return [:] }
    let names = [
      UICollectionView.elementKindSectionHeader: "headers", UICollectionView.elementKindSectionFooter: "footers",
    ]
    let found = (layout.layoutAttributesForElements(in: bounds) ?? []).compactMap { one -> (String, CGRect)? in
      guard let kind = one.representedElementKind else { return ("rows", one.frame) }
      return names[kind].map { ($0, one.frame) }
    }
    return Dictionary(grouping: found) { $0.0 }.mapValues { $0.map(\.1).sorted { $0.minY < $1.minY } }
  }
}

/// The texts at the start of the rows of a list, of its titles and of its footers, from top to
/// bottom. A row that shows anything else has none.
struct ListWords {
  /// A text, and how far from the start of its place the pictures before it have ended.
  private struct Word {
    var text: String
    var start: CGFloat = 12
  }
  private var rows: [Word?] = []
  /// The rows with the footers among them, as a plain list has them.
  private var plain: [Word?] = []
  private var headers: [Word?] = []
  private var footers: [Word?] = []

  init(_ sections: [Facts]) {
    for section in sections {
      headers += contents(section, "title").compactMap { $0 as? String }.map { Word(text: $0) }
      let (ending, own) = (contents(section, "footer").compactMap { $0 as? String }.map { Word(text: $0) }, contents(section, "content").map { row in ListWords.word(contents(row, "content").first) })
      footers += ending
      rows += own
      plain += own + ending
    }
  }

  /// The text of a row, also when it stands beside a picture 20 points wide.
  private static func word(_ content: Any?) -> Word? {
    if let text = content as? String { return Word(text: text) }
    guard let text = contents(content, "label").first as? String else { return nil }
    return Word(text: text, start: 38)
  }

  /// Where to look for each text: the rects of a list hold more than the text, such as a line.
  func probes(_ places: [String: [CGRect]]) -> [String: Probe] {
    var found: [String: Probe] = [:]
    let shown = places["footers"] == nil ? plain : rows
    for (name, words, top) in [("row", shown, 4.0), ("header", headers, 1), ("footer", footers, 1)] {
      let rects = places["\(name)s"] ?? []
      guard words.count == rects.count else { continue }
      for (at, (word, rect)) in zip(words, rects).enumerated() {
        guard let word else { continue }
        let place = CGRect(x: rect.minX + word.start, y: rect.minY + top, width: 180 - word.start, height: rect.height - top - 4)
        found["words.\(name).\(at)"] = .text(place, word.text)
      }
    }
    return found
  }
}

/// What stands in a slot of a control that a case describes.
private func contents(_ control: Any?, _ slot: String) -> [Any] {
  ((control as? Facts)?["slots"] as? [String: [Any]])?[slot] ?? []
}

/// What a list shows in one place of a page.
private struct Part {
  var title: String? = nil
  var rows: [String]
  var footer: String? = nil
}

private let mixed = [
  Part(title: "Vegetables", rows: ["Alpha", "Beta"]), Part(rows: ["Gamma"], footer: "Foot"), Part(rows: ["Delta"]),
  Part(title: "Four", rows: ["Epsilon"], footer: "Last"),
]

private struct Sections: View {
  let parts: [Part]
  var body: some View {
    ForEach(parts.indices, id: \.self) { at in
      let part = parts[at]
      Section {
        ForEach(part.rows, id: \.self) { Text($0) }
      } header: {
        if let title = part.title { Text(title) }
      } footer: {
        if let footer = part.footer { Text(footer) }
      }
    }
  }
}

@ViewBuilder private func styled(_ list: some View, _ variant: String) -> some View {
  switch variant {
  case "grouped": list.listStyle(.grouped)
  case "plain": list.listStyle(.plain)
  case "inset": list.listStyle(.inset)
  default: list.listStyle(.insetGrouped)
  }
}

/// A block in the color of the texts, as wide as said or as the row lets it.
private func bar(_ width: CGFloat, _ height: CGFloat) -> some View {
  Rectangle().fill(Color(uiColor: .label)).frame(maxWidth: width).frame(height: height)
}

private let names = ["Alpha", "Beta", "Gamma"]

private func section(_ variant: String, _ slots: [String: [Any]]) -> Facts { inner("list-section", variant: variant, slots) }

private func given(_ part: Part, _ variant: String) -> Facts {
  var slots: [String: [Any]] = ["content": part.rows.map { inner("list-row", ["content": [$0]]) }]
  if let title = part.title { slots["title"] = [title] }
  if let footer = part.footer { slots["footer"] = [footer] }
  return section(variant, slots)
}

private func list(_ variant: String, _ example: String, _ content: [Facts], _ make: @escaping () -> some View) -> Spec {
  Spec(kind: "list", variant: variant, example: example, source: "SwiftUI.List(content:)", slots: ["content": content],
       numbers: ["sections": 1], make: { HostedList(styled(make(), variant), shows: content) })
}

private func cases(_ variant: String) -> [Spec] {
  let row = { (content: Any, numbers: Facts) in inner("list-row", ["content": [content]]).merging(["numbers": numbers]) { $1 } }
  return [
    list(variant, "swiftui", mixed.map { given($0, variant) }) { List { Sections(parts: mixed) } },
    list(variant, "swiftui-rows", [section(variant, ["content": [row(box(40, 60), [:]), row(box(256, 10), [:]), row("Link", ["chevron": 1])]])]) {
      NavigationStack {
        List { bar(40, 60); bar(256, 10); NavigationLink("Link") { EmptyView() } }.toolbar(.hidden)
      }
    },
    list(variant, "swiftui-chosen", [section(variant, ["content": names.map { inner("list-row", state: $0 == "Beta" ? ["selected"] : [], ["content": [$0]]) }])]) {
      List(selection: .constant("Beta" as String?)) { ForEach(names, id: \.self) { Text($0) } }
    },
  ]
}

/// Rows with a badge at their end: its text alone, or white on red when it is `increased`.
private let badged: [Spec] = {
  let row = { (title: String, badge: String, numbers: Facts) in inner("list-row", ["content": [title], "badge": [badge]]).merging(["numbers": numbers]) { $1 } }
  let rows = [row("Alpha", "5", [:]), row("Beta", "12", ["prominentBadge": 1]), row("Gamma", "New", ["prominentBadge": 1]), row("Delta", "New", [:]), row("Link", "7", ["chevron": 1])]
  return [
    list("inset-grouped", "badges", [section("inset-grouped", ["content": rows])]) {
      NavigationStack {
        List {
          Text("Alpha").badge(5)
          Text("Beta").badge(12).badgeProminence(.increased)
          Text("Gamma").badge("New").badgeProminence(.increased)
          Text("Delta").badge("New").badgeProminence(.decreased)
          NavigationLink("Link") { EmptyView() }.badge(7)
        }.toolbar(.hidden)
      }
    }
  ]
}()

/// A form of controls that fill their row, with the well of a color among them or without.
private func fieldForm(colored: Bool) -> some View {
  NavigationStack {
    List {
      Button("Go") {}
      Slider(value: .constant(1), in: 0...2)
      ProgressView(value: 0.5)
      if colored { ColorPicker("Color", selection: .constant(Color(red: 1, green: 0, blue: 0))) }
      Label { Text("Star") } icon: { Image(uiImage: blockImage(20, 20)) }
      Label { Text("Wide") } icon: { Image(uiImage: blockImage(32, 12)) }
      Button("Drop", role: .destructive) {}
    }.toolbar(.hidden)
  }
}

/// A row that shows what is chosen on the page it opens, one with a value alone, and rows with a control at their end.
private let formed: [Spec] = {
  let row = { (kind: String, slots: [String: [Any]], facts: Facts) in inner("list-row", ["content": [inner(kind, slots).merging(facts) { $1 }]]) }
  let choice = inner("list-row", ["title": ["Size"], "value": ["One"]]).merging(["numbers": ["chevron": 1]]) { $1 }
  let rows = [
    choice, row("labeled-value", ["label": ["Kind"], "content": ["Two"]], [:]), row("switch", ["label": ["Hot"]], ["state": ["checked"]]),
    row("drop-down-list", ["label": ["Cup"], "text": ["One"]], [:]), row("stepper", ["label": ["Count"]], ["numbers": ["value": 1, "minimum": 0, "maximum": 9]]),
    row("text-field", ["placeholder": ["Name"]], ["variant": "borderless"]),
  ]
  let labelled = { (text: String, width: CGFloat, height: CGFloat) in
    inner("list-row", ["content": [inner("icon-label", ["label": [text], "icon": [box(width, height)]])]]).merging(["numbers": ["labelled": 1]]) { $1 }
  }
  let color = row("color-button", ["label": ["Color"]], ["given": ["accentColor": "#ff0000"]])
  let fields = [
    row("button", ["label": ["Go"]], ["variant": "borderless"]), row("slider", [:], ["numbers": ["value": 1, "minimum": 0, "maximum": 2]]),
    row("progress-bar", [:], ["numbers": ["value": 0.5]]),
  ]
  let ends = [
    labelled("Star", 20, 20), labelled("Wide", 32, 12), row("button", ["label": ["Drop"]], ["variant": "borderless", "numbers": ["destructive": 1]]),
  ]
  return [
    list("inset-grouped", "form", [section("inset-grouped", ["content": rows])]) {
      NavigationStack {
        List {
          Picker("Size", selection: .constant(1)) { Text("One").tag(1) }.pickerStyle(.navigationLink)
          LabeledContent("Kind", value: "Two")
          Toggle("Hot", isOn: .constant(true))
          Picker("Cup", selection: .constant(1)) { Text("One").tag(1) }
          Stepper("Count", value: .constant(1), in: 0...9)
          TextField("Name", text: .constant(""))
        }.toolbar(.hidden)
      }
    },
    // An iPhone gives a well of color another shape than Mac Catalyst does, so its row has a case of its own.
    list("inset-grouped", "form-fields", [section("inset-grouped", ["content": fields + [color] + ends])]) { fieldForm(colored: true) },
    list("inset-grouped", "form-fields-plain", [section("inset-grouped", ["content": fields + ends])]) { fieldForm(colored: false) },
  ]
}()

/// Labels whose picture takes the color that the application says for the row.
private let tinted: [Spec] = {
  let icon = blockImage(20, 20).withRenderingMode(.alwaysTemplate)
  let label = { (text: String) in Label { Text(text) } icon: { Image(uiImage: icon) } }
  let red = Color(red: 1, green: 0, blue: 0)
  let row = { (text: String, numbers: Facts) in
    inner("list-row", ["content": [inner("icon-label", ["label": [text], "icon": [box(20, 20)]])]]).merging(["numbers": numbers.merging(["labelled": 1]) { $1 }]) { $1 }
  }
  return [
    list("inset-grouped", "tinted", [section("inset-grouped", ["content": [row("Alpha", [:]), row("Beta", ["monochrome": 1])]])]) {
      NavigationStack {
        List {
          label("Alpha")
          label("Beta").listItemTint(.monochrome)
        }.toolbar(.hidden)
      }
    },
    list("inset-grouped", "tinted-colors", [section("inset-grouped", ["content": [row("Alpha", [:]), row("Beta", [:])]])]) {
      NavigationStack {
        List {
          label("Alpha").listItemTint(.fixed(red))
          label("Beta").listItemTint(.preferred(red))
        }.toolbar(.hidden)
      }
    },
  ]
}()

/// A title of a section that is said to stand out.
private func prominent(_ variant: String) -> Spec {
  let rows = [inner("list-row", ["content": ["Alpha"]]), inner("list-row", ["content": ["Beta"]])]
  return list(variant, "prominent", [section(variant, ["title": ["Head"], "content": rows]).merging(["numbers": ["prominent": 1]]) { $1 }]) {
    List { Section("Head") { Text("Alpha"); Text("Beta") }.headerProminence(.increased) }
  }
}

let listSectionSpecs: [Spec] = ["inset-grouped", "grouped", "plain", "inset"].flatMap { cases($0) + [prominent($0)] } + badged + formed + tinted

/// The titles, the footers, the lines and the grounds of a list of SwiftUI.
func listSectionProbes(_ list: HostedList) -> [String: Probe] {
  let places = list.places
  let (rows, headers, footers) = (places["rows"] ?? [], places["headers"] ?? [], places["footers"] ?? [])
  guard let first = rows.first, let last = rows.last else { return [:] }
  var probes: [String: Probe] = [
    "ground": .color(CGPoint(x: 1, y: headers.first?.minY ?? max(1, first.minY - 3))), "row": .color(CGPoint(x: 200, y: first.minY + 8)),
    "top": .extent(CGPoint(x: 200, y: first.minY + 0.25)), "corner": .extent(CGPoint(x: 200, y: first.minY + 7.75)),
    "line": .extent(CGPoint(x: 200, y: first.maxY - 0.75)), "bottom": .extent(CGPoint(x: 200, y: last.maxY - 0.75)),
  ]
  if let one = headers.first { probes["header"] = .mark(one.insetBy(dx: 12, dy: 2), background: CGPoint(x: one.midX, y: one.midY)) }
  if let one = footers.first { probes["footer"] = .text(one.insetBy(dx: 12, dy: 1), "Foot") }
  probes.merge(list.words.probes(places)) { $1 }
  if rows.count == 5 {
    for (row, name) in zip(rows, ["badge.0", "badge.1", "badge.2", "badge.3", "badge.4"]) { probes[name] = .fill(CGRect(x: 200, y: row.minY + 4, width: row.maxX - 201, height: row.height - 8), background: CGPoint(x: 200, y: row.midY)) }
    for (at, text) in [(0, "5"), (3, "New")] { probes["words.badge.\(at)"] = .text(CGRect(x: 200, y: rows[at].minY + 4, width: rows[at].maxX - 201, height: rows[at].height - 8), text) }
  }
  if headers.isEmpty { probes["content"] = .extent(CGPoint(x: 200, y: rows[1].midY)) }
  if rows.count > 1 { probes["chosen"] = .extent(CGPoint(x: 200, y: rows[1].minY + 8)) }
  return probes
}
