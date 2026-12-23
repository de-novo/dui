// Items that UIKit's physics move. A case of fixtures/native-motion/uikit-bodies.json names the
// items and the behaviors with the arguments of UIKit; the host builds them, lets the animator
// run and says after every frame where each item is.
import UIKit

final class Body: NSObject, UIDynamicItem {
  var center: CGPoint
  var bounds: CGRect
  var transform = CGAffineTransform.identity
  init(_ given: Facts) {
    center = point(given["center"])!
    let size = given["size"] as! Facts
    bounds = CGRect(x: 0, y: 0, width: size["width"] as! Double, height: size["height"] as! Double)
  }
  var place: [Double] {
    [center.x, center.y, atan2(transform.b, transform.a) * 180 / .pi].map { rounded($0) }
  }
}

func point(_ value: Any?) -> CGPoint? {
  (value as? [String: Double]).map { CGPoint(x: $0["x"] ?? $0["dx"] ?? 0, y: $0["y"] ?? $0["dy"] ?? 0) }
}
func vector(_ value: Any?) -> CGVector? { point(value).map { CGVector(dx: $0.x, dy: $0.y) } }

/// Sets the properties of a behavior that hold a number or a switch by their names.
func give(_ arguments: Facts, _ names: [String], to behavior: UIDynamicBehavior) {
  for name in names { if let value = arguments[name] { behavior.setValue(value, forKey: name) } }
}

func item(_ given: Facts, _ items: [Body]) -> UIDynamicItemBehavior {
  let behavior = UIDynamicItemBehavior(items: items)
  give(given, ["elasticity", "friction", "density", "resistance", "angularResistance", "charge", "allowsRotation"], to: behavior)
  if let anchored = given["isAnchored"] as? Bool { behavior.isAnchored = anchored }
  for body in items {
    if let speed = point(given["linearVelocity"]) { behavior.addLinearVelocity(speed, for: body) }
    if let speed = given["angularVelocity"] as? Double { behavior.addAngularVelocity(speed, for: body) }
  }
  return behavior
}

func push(_ given: Facts, _ items: [Body]) -> UIPushBehavior {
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

func gravity(_ given: Facts, _ items: [Body]) -> UIGravityBehavior {
  let behavior = UIGravityBehavior(items: items)
  if let way = vector(given["gravityDirection"]) { behavior.gravityDirection = way }
  if let angle = given["angle"] as? Double { behavior.setAngle(angle, magnitude: given["magnitude"] as! Double) }
  return behavior
}

func attachment(_ given: Facts, _ items: [Body], _ all: [Body]) -> UIAttachmentBehavior {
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

func collision(_ given: Facts, _ items: [Body]) -> UICollisionBehavior {
  let behavior = UICollisionBehavior(items: items)
  behavior.translatesReferenceBoundsIntoBoundary = given["translatesReferenceBoundsIntoBoundary"] as? Bool ?? false
  for (index, line) in (given["boundaries"] as? [Facts] ?? []).enumerated() {
    behavior.addBoundary(withIdentifier: "\(index)" as NSString, from: point(line["from"])!, to: point(line["to"])!)
  }
  return behavior
}

func field(_ name: String, _ given: Facts, _ items: [Body]) throws -> UIFieldBehavior {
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

func behavior(_ given: Facts, _ all: [Body]) throws -> UIDynamicBehavior {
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

/// The places of the items after each frame: two steps of 1/120 second.
func bodies(_ given: Facts) throws -> Facts {
  let window = stage()
  let animator = UIDynamicAnimator(referenceView: window)
  let items = (given["items"] as! [Facts]).map(Body.init)
  let behaviors = try (given["behaviors"] as! [Facts]).map { try behavior($0, items) }
  var times: [Double] = []
  var places: [[[Double]]] = items.map { _ in [] }
  behaviors[0].action = {
    guard animator.elapsedTime != times.last else { return }
    times.append(animator.elapsedTime)
    for (index, body) in items.enumerated() { places[index].append(body.place) }
  }
  behaviors.forEach(animator.addBehavior)
  let end = Date(timeIntervalSinceNow: 5)
  while (times.last ?? 0) < given["seconds"] as! Double, Date() < end { wait(0.02) }
  return ["name": given["name"]!, "times": times.map { rounded($0) }, "places": places, "rests": !animator.isRunning]
}
