// Animations that Core Animation runs on a layer whose clock stands still: its own answer for any
// moment is exact, whatever the machine does. A case names the animations as motion facts, with
// the arguments of Core Animation, and the times to look at in milliseconds.
import QuartzCore

private let modes: [String: CAAnimationCalculationMode] = [
  "linear": .linear, "discrete": .discrete, "paced": .paced, "cubic": .cubic, "cubicPaced": .cubicPaced,
]
private let fills: [String: CAMediaTimingFillMode] = [
  "removed": .removed, "forwards": .forwards, "backwards": .backwards, "both": .both,
]
private let curves: [String: CAMediaTimingFunctionName] = [
  "linear": .linear, "easeIn": .easeIn, "easeOut": .easeOut, "easeInEaseOut": .easeInEaseOut, "default": .default,
]

private let functions: [String: CAValueFunctionName] = [
  "rotateX": .rotateX, "rotateY": .rotateY, "rotateZ": .rotateZ,
  "scale": .scale, "scaleX": .scaleX, "scaleY": .scaleY, "scaleZ": .scaleZ,
  "translate": .translate, "translateX": .translateX, "translateY": .translateY, "translateZ": .translateZ,
]

/// The last part of a name such as `CAMediaTimingFunctionName.easeIn`.
private func named<Value>(_ value: Any?, _ table: [String: Value]) throws -> Value? {
  guard let value = value as? String else { return nil }
  guard let found = table[String(value.split(separator: ".").last!)] else { throw HostError("no such name: \(value)") }
  return found
}

private func function(_ value: Any?) throws -> CAMediaTimingFunction? {
  try named(value, curves).map { CAMediaTimingFunction(name: $0) }
}

private func number(_ value: Any) -> Any { point(value).map(boxed) ?? value }

func outline(_ segments: [Facts]) throws -> CGPath {
  let path = CGMutablePath()
  for segment in segments {
    let at = { (x: String, y: String) in CGPoint(x: segment[x] as! Double, y: segment[y] as! Double) }
    switch segment["kind"] as! String {
    case "move": path.move(to: at("x", "y"))
    case "line": path.addLine(to: at("x", "y"))
    case "quad": path.addQuadCurve(to: at("x", "y"), control: at("x1", "y1"))
    case "cubic": path.addCurve(to: at("x", "y"), control1: at("x1", "y1"), control2: at("x2", "y2"))
    case "close": path.closeSubpath()
    default: throw HostError("no such segment: \(segment)")
    }
  }
  return path
}

private func keyframes(_ given: Facts, _ key: String?) throws -> CAKeyframeAnimation {
  let made = CAKeyframeAnimation(keyPath: key)
  made.values = (given["values"] as? [Any])?.map(number)
  made.path = try (given["path"] as? [Facts]).map(outline)
  made.keyTimes = given["keyTimes"] as? [NSNumber]
  made.tensionValues = given["tensionValues"] as? [NSNumber]
  made.continuityValues = given["continuityValues"] as? [NSNumber]
  made.biasValues = given["biasValues"] as? [NSNumber]
  made.timingFunctions = try (given["timingFunctions"] as? [Any])?.map { try function($0)! }
  if let mode = try named(given["calculationMode"], modes) { made.calculationMode = mode }
  if let way = given["rotationMode"] as? String { made.rotationMode = way.hasSuffix("rotateAutoReverse") ? .rotateAutoReverse : .rotateAuto }
  return made
}

private func animation(_ fact: Facts) throws -> CAAnimation {
  let spec = fact["spec"] as! Facts
  let given = spec["arguments"] as? Facts ?? [:]
  let key = fact["input"] as? String
  let made: CAAnimation
  switch spec["type"] as! String {
  case "CAAnimationGroup":
    let group = CAAnimationGroup()
    group.animations = try (fact["animations"] as! [Facts]).map(animation)
    made = group
  case "CAKeyframeAnimation": made = try keyframes(given, key)
  default:
    let basic = CABasicAnimation(keyPath: key)
    let values = fact["values"] as? Facts ?? [:]
    (basic.fromValue, basic.toValue, basic.byValue) = (values["from"].map(number), values["to"].map(number), values["by"].map(number))
    made = basic
  }
  for name in ["duration", "beginTime", "timeOffset", "repeatCount", "repeatDuration", "speed", "autoreverses"] {
    if let value = given[name] { made.setValue(value as? String == "infinite" ? Float.infinity : value, forKey: name) }
  }
  if let fill = try named(given["fillMode"], fills) { made.fillMode = fill }
  made.timingFunction = try function(given["timingFunction"])
  if let property = made as? CAPropertyAnimation {
    property.isAdditive = given["isAdditive"] as? Bool ?? false
    property.isCumulative = given["isCumulative"] as? Bool ?? false
    property.valueFunction = try named(given["valueFunction"], functions).flatMap { CAValueFunction(name: $0) }
  }
  made.isRemovedOnCompletion = false
  return made
}

/// The box around its middle, `a b c d e f`, and its opacity at each time.
func layers(_ given: Facts) throws -> Facts {
  let window = stage()
  let layer = CALayer()
  layer.bounds = CGRect(x: 0, y: 0, width: 100, height: 40)
  layer.opacity = Float(given["opacity"] as? Double ?? 1)
  let facts = given["facts"] as! [Facts]
  let place = facts.lazy.compactMap { point($0["place"]) }.first ?? .zero
  layer.position = place
  layer.speed = 0
  window.layer.addSublayer(layer)
  for (index, fact) in facts.enumerated() { layer.add(try animation(fact), forKey: "\(index)") }
  // They begin with the commit, while the clock still says 0.
  CATransaction.flush()
  let rows = (given["times"] as! [Double]).map { time -> [Any] in
    layer.timeOffset = time / 1000
    CATransaction.flush()
    let shown = layer.presentation()!
    let full = shown.transform
    let matrix = [full.m11, full.m12, full.m21, full.m22, full.m41 + shown.position.x - place.x, full.m42 + shown.position.y - place.y]
    return [time, ["matrix": matrix.map { rounded($0, 1e5) }, "opacity": rounded(Double(shown.opacity), 1e5)] as Facts]
  }
  return ["name": given["name"]!, "at": rows]
}
