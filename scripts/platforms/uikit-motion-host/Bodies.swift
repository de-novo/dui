// Items that UIKit's physics move. A case of fixtures/native-motion/uikit-bodies.json names the
// items and the behaviors with the arguments of UIKit; the host builds them, lets the animator
// run and says after every frame where each item is.
import UIKit

final class Body: NSObject, UIDynamicItem {
  var center: CGPoint
  var bounds: CGRect
  var transform = CGAffineTransform.identity
  let collisionBoundsType: UIDynamicItemCollisionBoundsType
  let collisionBoundingPath: UIBezierPath
  init(_ given: Facts) throws {
    center = point(given["center"])!
    let size = given["size"] as! Facts
    bounds = CGRect(x: 0, y: 0, width: size["width"] as! Double, height: size["height"] as! Double)
    let path = given["path"] as? [Facts]
    collisionBoundsType = given["shape"] as? String == "ellipse" ? .ellipse : path == nil ? .rectangle : .path
    collisionBoundingPath = UIBezierPath(cgPath: try outline(path ?? []))
  }
}

func placeOf(_ item: UIDynamicItem) -> [Double] {
  [item.center.x, item.center.y, atan2(item.transform.b, item.transform.a) * 180 / .pi].map { rounded($0) }
}

/// The items of a case. One with `members` holds the items at those places together.
func dynamicItems(_ given: [Facts]) throws -> [UIDynamicItem] {
  try given.reduce(into: []) { made, one in
    guard let members = one["members"] as? [Int] else { return made.append(try Body(one)) }
    made.append(UIDynamicItemGroup(items: members.map { made[$0] }))
  }
}

func vector(_ value: Any?) -> CGVector? { point(value).map { CGVector(dx: $0.x, dy: $0.y) } }

/// Sets the properties of a behavior that hold a number or a switch by their names.
func give(_ arguments: Facts, _ names: [String], to behavior: UIDynamicBehavior) {
  for name in names { if let value = arguments[name] { behavior.setValue(value, forKey: name) } }
}

func item(_ given: Facts, _ items: [UIDynamicItem]) -> UIDynamicItemBehavior {
  let behavior = UIDynamicItemBehavior(items: items)
  give(given, ["elasticity", "friction", "density", "resistance", "angularResistance", "charge", "allowsRotation"], to: behavior)
  if let anchored = given["isAnchored"] as? Bool { behavior.isAnchored = anchored }
  for body in items {
    if let speed = point(given["linearVelocity"]) { behavior.addLinearVelocity(speed, for: body) }
    if let speed = given["angularVelocity"] as? Double { behavior.addAngularVelocity(speed, for: body) }
  }
  return behavior
}

func push(_ given: Facts, _ items: [UIDynamicItem]) -> UIPushBehavior {
  let mode: UIPushBehavior.Mode = given["mode"] as? String == "instantaneous" ? .instantaneous : .continuous
  let behavior = UIPushBehavior(items: items, mode: mode)
  if let way = vector(given["pushDirection"]) { behavior.pushDirection = way }
  if let angle = given["angle"] as? Double { behavior.setAngle(angle, magnitude: given["magnitude"] as! Double) }
  if let away = given["targetOffsetFromCenter"] as? [String: Double] {
    let offset = UIOffset(horizontal: away["horizontal"] ?? 0, vertical: away["vertical"] ?? 0)
    items.forEach { behavior.setTargetOffsetFromCenter(offset, for: $0) }
  }
  return behavior
}

func gravity(_ given: Facts, _ items: [UIDynamicItem]) -> UIGravityBehavior {
  let behavior = UIGravityBehavior(items: items)
  if let way = vector(given["gravityDirection"]) { behavior.gravityDirection = way }
  if let angle = given["angle"] as? Double { behavior.setAngle(angle, magnitude: given["magnitude"] as! Double) }
  return behavior
}

func attachment(_ given: Facts, _ items: [UIDynamicItem], _ all: [UIDynamicItem]) -> UIAttachmentBehavior {
  let away = (given["offsetFromCenter"] as? [String: Double]).map { UIOffset(horizontal: $0["horizontal"] ?? 0, vertical: $0["vertical"] ?? 0) } ?? .zero
  let behavior: UIAttachmentBehavior
  if let anchor = point(given["attachedToAnchor"]) {
    behavior = UIAttachmentBehavior(item: items[0], offsetFromCenter: away, attachedToAnchor: anchor)
  } else {
    behavior = UIAttachmentBehavior(item: items[0], offsetFromCenter: away, attachedTo: all[given["attachedTo"] as! Int], offsetFromCenter: .zero)
  }
  give(given, ["length", "damping", "frequency"], to: behavior)
  return behavior
}

func collision(_ given: Facts, _ items: [UIDynamicItem]) -> UICollisionBehavior {
  let behavior = UICollisionBehavior(items: items)
  behavior.translatesReferenceBoundsIntoBoundary = given["translatesReferenceBoundsIntoBoundary"] as? Bool ?? false
  for (index, line) in (given["boundaries"] as? [Facts] ?? []).enumerated() {
    behavior.addBoundary(withIdentifier: "\(index)" as NSString, from: point(line["from"])!, to: point(line["to"])!)
  }
  return behavior
}

func field(_ name: String, _ given: Facts, _ items: [UIDynamicItem]) throws -> UIFieldBehavior {
  let way = vector(given["direction"]) ?? .zero
  let place = point(given["position"]) ?? .zero
  let made: UIFieldBehavior
  switch name {
  case "dragField": made = .dragField()
  case "vortexField": made = .vortexField()
  case "radialGravityField": made = .radialGravityField(position: place)
  case "linearGravityField": made = .linearGravityField(direction: way)
  case "velocityField": made = .velocityField(direction: way)
  case "springField": made = .springField()
  case "electricField": made = .electricField()
  case "magneticField": made = .magneticField()
  case "noiseField": made = .noiseField(smoothness: given["smoothness"] as? Double ?? 0, animationSpeed: given["animationSpeed"] as? Double ?? 0)
  case "turbulenceField": made = .turbulenceField(smoothness: given["smoothness"] as? Double ?? 0, animationSpeed: given["animationSpeed"] as? Double ?? 0)
  default: throw HostError("no such field: \(name)")
  }
  made.position = place
  give(given, ["strength", "falloff", "minimumRadius"], to: made)
  items.forEach(made.addItem)
  return made
}

func behavior(_ given: Facts, _ all: [UIDynamicItem]) throws -> UIDynamicBehavior {
  let arguments = given["arguments"] as? Facts ?? [:]
  let items = (given["items"] as? [Int] ?? Array(all.indices)).map { all[$0] }
  let name = given["type"] as! String
  switch name {
  case "UIGravityBehavior": return gravity(arguments, items)
  case "UIPushBehavior": return push(arguments, items)
  case "UIDynamicItemBehavior": return item(arguments, items)
  case "UIAttachmentBehavior": return attachment(arguments, items, all)
  case "UICollisionBehavior": return collision(arguments, items)
  case "UISnapBehavior": return UISnapBehavior(item: items[0], snapTo: point(arguments["snapTo"])!)
  default:
    guard name.hasPrefix("UIFieldBehavior.") else { throw HostError("no such behavior: \(name)") }
    return try field(String(name.dropFirst("UIFieldBehavior.".count)), arguments, items)
  }
}

/// The first animator of a process skips steps while UIKit loads what it needs.
private let warmed: Void = {
  let window = stage()
  let animator = UIDynamicAnimator(referenceView: window)
  let view = UIView(frame: CGRect(x: 0, y: 0, width: 10, height: 10))
  window.addSubview(view)
  animator.addBehavior(UIGravityBehavior(items: [view]))
  wait(0.5)
}()

/// What the application does while the animator runs.
private func apply(_ change: Facts, to animator: UIDynamicAnimator, _ items: [UIDynamicItem], _ behaviors: [UIDynamicBehavior], in parent: UIDynamicBehavior?) {
  if let removed = change["removes"] as? [Int] {
    return removed.map { behaviors[$0] }.forEach { if let parent { parent.removeChildBehavior($0) } else { animator.removeBehavior($0) } }
  }
  if change["removes"] != nil { return animator.removeAllBehaviors() }
  let item = items[change["item"] as! Int]
  if let center = point(change["center"]) { item.center = center }
  if let angle = change["angle"] as? Double { item.transform = CGAffineTransform(rotationAngle: angle * .pi / 180) }
  animator.updateItem(usingCurrentState: item)
}

/// The places of the items after each frame.
func bodies(_ given: Facts) throws -> Facts {
  _ = warmed
  let window = stage()
  let animator = UIDynamicAnimator(referenceView: window)
  let items = try dynamicItems(given["items"] as! [Facts])
  let behaviors = try (given["behaviors"] as! [Facts]).map { try behavior($0, items) }
  var times: [Double] = []
  var places: [[[Double]]] = items.map { _ in [] }
  var changes = given["changes"] as? [Facts] ?? []
  // One behavior can hold the others.
  let parent = given["isNested"] as? Bool == true ? UIDynamicBehavior() : nil
  let recorder = changes.isEmpty ? behaviors[0] : UIDynamicBehavior()
  recorder.action = {
    guard animator.elapsedTime != times.last else { return }
    times.append(animator.elapsedTime)
    for (index, body) in items.enumerated() { places[index].append(placeOf(body)) }
    while let next = changes.first, times.last! > (next["at"] as! Double) - 0.004 { apply(changes.removeFirst(), to: animator, items, behaviors, in: parent) }
  }
  behaviors.forEach { if let parent { parent.addChildBehavior($0) } else { animator.addBehavior($0) } }
  if let parent { animator.addBehavior(parent) }
  if recorder !== behaviors[0] { animator.addBehavior(recorder) }
  let end = Date(timeIntervalSinceNow: 5)
  while (times.last ?? 0) < given["seconds"] as! Double, Date() < end { wait(0.02) }
  return ["name": given["name"]!, "times": times.map { rounded($0) }, "places": places, "rests": !animator.isRunning]
}
