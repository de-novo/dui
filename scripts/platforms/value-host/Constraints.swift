// Places the views of a case with Auto Layout, from the arguments of the calls that make its
// constraints. An item is `self`, `superview` or `#id` of a view beside it.
import UIKit

private let relations: [String: NSLayoutConstraint.Relation] = [
  "equalToConstant": .equal, "equalTo": .equal, "lessThanOrEqualTo": .lessThanOrEqual, "greaterThanOrEqualTo": .greaterThanOrEqual,
  "equal": .equal, "lessThanOrEqual": .lessThanOrEqual, "greaterThanOrEqual": .greaterThanOrEqual,
]

private let attributes: [String: NSLayoutConstraint.Attribute] = [
  "left": .left, "right": .right, "top": .top, "bottom": .bottom, "leading": .leading, "trailing": .trailing,
  "centerX": .centerX, "centerY": .centerY, "width": .width, "height": .height,
  "firstBaseline": .firstBaseline, "lastBaseline": .lastBaseline, "notAnAttribute": .notAnAttribute,
]

private let priorities: [String: UILayoutPriority] = ["required": .required, "defaultHigh": .defaultHigh, "defaultLow": .defaultLow]

/// A priority by its number or its name.
func priorityOf(_ given: Given) throws -> UILayoutPriority {
  guard let name = try? given.text() else { return UILayoutPriority(Float(try given.number())) }
  guard let priority = priorities[name] else { throw HostError("no priority \(name)") }
  return priority
}

/// A visual format stands on the view around the views that it names.
private func isFormat(_ fact: Fact) -> Bool { fact.input.hasPrefix("UIKit.NSLayoutConstraint.constraints(withVisualFormat:") }

private func isConstraint(_ fact: Fact) -> Bool {
  isFormat(fact) || fact.of != nil || fact.input == "UIKit.UIView.addConstraints(_:)" || fact.input.hasPrefix("UIKit.NSLayout") && (fact.input.contains(".constraint(") || fact.input.contains("Constraint.init("))
}

extension Node {
  /// The same view without its constraints, which need the views beside it.
  var unconstrained: Node {
    Node(id: id, view: view, facts: facts.filter { !isConstraint($0) }, text: text, picture: picture, symbol: symbol, control: control, children: children, values: values, designed: designed)
  }
}

/// Adds the children, then their constraints: one can name a view that comes after it.
func addChildren(of node: Node, to view: UIView) throws {
  let children = node.children ?? []
  let views = try children.map(viewOf)
  // An effect view shows its effect on what its content view holds.
  let inside = (view as? UIVisualEffectView)?.contentView ?? view
  views.forEach(inside.addSubview)
  var named = [String: UIView]()
  for (child, own) in zip(children, views) { if let id = child.id { named["#\(id)"] = own } }
  for (child, own) in zip(children, views) {
    let given = child.facts.filter(isConstraint)
    if given.isEmpty { continue }
    own.translatesAutoresizingMaskIntoConstraints = false
    let items = named.merging(["self": own, "superview": inside]) { $1 }
    for fact in given { try constraint(fact, items).isActive = true }
  }
  if node.facts.contains(where: { isConstraint($0) && $0.names(named.keys) }) {
    views.forEach { $0.translatesAutoresizingMaskIntoConstraints = false }
    try constrain(node.facts, named.merging(["self": view]) { $1 })
  }
}

private extension Fact {
  func names(_ items: some Sequence<String>) -> Bool { items.contains { "\(value)".contains($0) } }
}

/// Makes the constraints that stand on the view around the ones they move, and then sets what
/// the case changes on them.
private func constrain(_ facts: [Fact], _ items: [String: UIView]) throws {
  var made = [String: NSLayoutConstraint]()
  for fact in facts where fact.of == nil && isConstraint(fact) {
    if isFormat(fact) {
      NSLayoutConstraint.activate(try formatted(Given(fact.value), items))
    } else if fact.input.hasSuffix("addConstraints(_:)") {
      for one in try Given(fact.value).part("constraints").list() {
        guard let one = one as? [String: Any], let api = one["api"] as? String else { throw HostError("no constraint: \(fact.value)") }
        let own = try constraint(Fact(input: api, value: one["args"] ?? [:], id: nil, of: nil), items)
        if let id = one["id"] as? String { made[id] = own }
        own.isActive = true
      }
    } else {
      let own = try constraint(fact, items)
      if let id = fact.id { made[id] = own }
      own.isActive = true
    }
  }
  for fact in facts {
    guard let of = fact.of else { continue }
    guard let own = made[of] else { throw HostError("no constraint \(of)") }
    let value = Given(fact.value)
    switch fact.input.split(separator: ".").last {
    case "constant": own.constant = try value.number()
    case "priority": own.priority = try priorityOf(value)
    case "isActive": own.isActive = try value.number() != 0
    default: throw HostError("no member \(fact.input)")
    }
  }
}

private func attribute(_ given: Given) throws -> NSLayoutConstraint.Attribute {
  let name = try given.text()
  let short = name.hasSuffix("Anchor") ? String(name.dropLast("Anchor".count)) : name
  guard let attribute = attributes[short] else { throw HostError("no attribute \(name)") }
  return attribute
}

private let options: [String: NSLayoutConstraint.FormatOptions] = [
  "alignAllTop": .alignAllTop, "alignAllBottom": .alignAllBottom, "alignAllLeading": .alignAllLeading, "alignAllCenterY": .alignAllCenterY,
  "directionRightToLeft": .directionRightToLeft,
]

private func formatted(_ given: Given, _ named: [String: UIView]) throws -> [NSLayoutConstraint] {
  let chosen = try given.part("opts").list().map { name in
    guard let option = options[try Given(name).text()] else { throw HostError("no option \(name)") }
    return option
  }
  let names = given.maybe("views")?.members ?? [:]
  let views = try names.mapValues { item in
    guard let view = named[try Given(item).text()] else { throw HostError("no item \(item)") }
    return view
  }
  let metrics = try (given.maybe("metrics")?.members ?? [:]).mapValues { NSNumber(value: Double(try Given($0).number())) }
  return NSLayoutConstraint.constraints(withVisualFormat: try given.part("format").text(), options: .init(chosen), metrics: metrics, views: views)
}

private func constraint(_ fact: Fact, _ items: [String: UIView]) throws -> NSLayoutConstraint {
  let value = Given(fact.value)
  func item(_ given: Given) throws -> UIView {
    let name = try given.text()
    guard let view = items[name] else { throw HostError("no item \(name)") }
    return view
  }
  let made: NSLayoutConstraint
  if fact.input.contains("Constraint.init(") {
    guard let relation = relations[try value.part("relation").text()] else { throw HostError("no relation: \(fact.value)") }
    let second = value.maybe("view2").flatMap { try? item($0) }
    made = NSLayoutConstraint(
      item: try item(value.part("view1")), attribute: try attribute(value.part("attr1")), relatedBy: relation,
      toItem: second, attribute: second == nil ? .notAnAttribute : try attribute(value.part("attr2")),
      multiplier: try value.part("multiplier").number(), constant: try value.part("c").number())
  } else {
    let label = fact.input.split(separator: "(").last!.split(separator: ":").first!
    guard let relation = relations[String(label)] else { throw HostError("no relation: \(fact.input)") }
    let anchor = try? value.part("anchor.value")
    let first = try value.part("self")
    let owner = first.maybe("value.item")
    made = NSLayoutConstraint(
      item: try item(owner ?? Given("self")), attribute: try attribute(owner == nil ? first : first.part("value.attribute")), relatedBy: relation,
      toItem: try anchor.map { try item($0.part("item")) }, attribute: try anchor.map { try attribute($0.part("attribute")) } ?? .notAnAttribute,
      multiplier: try value.maybe("m")?.number() ?? 1, constant: try value.maybe("c")?.number() ?? 0)
  }
  if let priority = value.maybe("priority") { made.priority = try priorityOf(priority) }
  return made
}
