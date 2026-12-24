// Animations of the application that start while another one moves the same property.
import UIKit

private let step = 0.4

/// A view that an even animation of one second takes to `from`, and `spec` from there to `to`
/// after 0.4 seconds.
func interrupted(_ given: Facts) throws -> Facts {
  let fact = (given["facts"] as! [Facts])[0]
  if let end = fact["removedAfter"] as? Double { return try removed(given, fact, after: end) }
  let values = fact["values"] as! [String: Double]
  let spec = fact["spec"] as! Facts
  let arguments = spec["arguments"] as! Facts
  let isPlace = fact["input"] as! String == "UIView.center.x"
  let window = stage()
  let view = UIView(frame: CGRect(x: 0, y: 0, width: 10, height: 10))
  let put = { (value: Double) in if isPlace { view.center.x = value } else { view.alpha = value } }
  put(given["before"] as! Double)
  window.addSubview(view)
  CATransaction.flush()
  let start = CACurrentMediaTime()
  try hold(start)
  UIView.animate(withDuration: 1, delay: 0, options: .curveLinear) { put(values["from"]!) }
  // The layer begins its animation with the frame.
  window.layer.speed = 0
  window.layer.timeOffset = start
  CATransaction.flush()
  try hold(start + step)
  window.layer.timeOffset = start + step
  CATransaction.flush()
  let isCurrent = (arguments["options"] as? [String])?.contains("beginFromCurrentState") ?? false
  switch spec["type"] as! String {
  case "UIView.animate":
    UIView.animate(withDuration: 1, delay: 0, options: isCurrent ? [.curveLinear, .beginFromCurrentState] : .curveLinear) { put(values["to"]!) }
  case "UIView.beginAnimations":
    UIView.beginAnimations(nil, context: nil)
    UIView.setAnimationDuration(1)
    UIView.setAnimationCurve(.linear)
    UIView.setAnimationBeginsFromCurrentState(arguments["setAnimationBeginsFromCurrentState"] as! Bool)
    put(values["to"]!)
    UIView.commitAnimations()
  default:
    UIView.animateKeyframes(withDuration: 1, delay: 0, options: isCurrent ? .beginFromCurrentState : []) {
      UIView.addKeyframe(withRelativeStartTime: 0, relativeDuration: 0.5) { put(values["to"]!) }
    }
  }
  CATransaction.flush()
  let found = (given["times"] as! [Double]).map { time -> [Double] in
    window.layer.timeOffset = start + step + time / 1000
    CATransaction.flush()
    let shown = view.layer.presentation()!
    return [time, rounded(isPlace ? Double(shown.position.x) : Double(shown.opacity))]
  }
  try hold(-1)
  return ["name": given["name"]!, "at": found]
}

/// A layer of the opacity `before` whose animation the application takes away.
private func removed(_ given: Facts, _ fact: Facts, after end: Double) throws -> Facts {
  let arguments = (fact["spec"] as! Facts)["arguments"] as! Facts
  let values = fact["values"] as! [String: Double]
  let window = stage()
  let layer = CALayer()
  layer.opacity = Float(given["before"] as! Double)
  window.layer.addSublayer(layer)
  let start = CACurrentMediaTime()
  window.layer.speed = 0
  window.layer.timeOffset = start
  CATransaction.flush()
  let animation = CABasicAnimation(keyPath: "opacity")
  animation.fromValue = values["from"]
  animation.toValue = values["to"]
  animation.beginTime = layer.convertTime(start, from: window.layer)
  for (name, value) in arguments { animation.setValue(value, forKey: name) }
  layer.add(animation, forKey: "shown")
  CATransaction.flush()
  let found = (given["times"] as! [Double]).map { time -> [Double] in
    window.layer.timeOffset = start + time / 1000
    if time / 1000 >= end { layer.removeAnimation(forKey: "shown") }
    CATransaction.flush()
    return [time, rounded(Double((layer.presentation() ?? layer).opacity))]
  }
  return ["name": given["name"]!, "at": found]
}
