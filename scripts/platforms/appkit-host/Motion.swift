// Controls that move by themselves. AppKit gives the motion of an indeterminate bar to Core
// Animation, whose public classes answer the timing and the values, and which draws any moment of
// it exactly, whatever the machine does.
import AppKit

func bar(at value: Double) -> NSProgressIndicator {
  let bar = NSProgressIndicator()
  bar.style = .bar
  bar.isIndeterminate = false
  bar.doubleValue = value
  return bar
}

/// A bar of an unknown progress at one moment.
func movingBar(at moment: Double, sizes: [NSControl.ControlSize] = [.regular], width: CGFloat = 160) -> Spec {
  Spec(kind: "progress-bar", variant: nil, source: "NSProgressIndicator.isIndeterminate", sizes: sizes, states: [["indeterminate"]],
       part: "at-\(Int(moment))", width: width, moment: moment,
       make: { let bar = NSProgressIndicator(); bar.style = .bar; return bar })
}

/// A spinner at one moment.
func spinner(at moment: Double, sizes: [NSControl.ControlSize] = [.regular]) -> Spec {
  Spec(kind: "progress-ring", variant: nil, source: "NSProgressIndicator.Style.spinning", sizes: sizes, states: [["indeterminate"]],
       part: "at-\(Int(moment))", moment: moment,
       make: { let ring = NSProgressIndicator(); ring.style = .spinning; return ring })
}

private func animations(_ layer: CALayer) -> [CAAnimation] {
  (layer.animationKeys() ?? []).compactMap { layer.animation(forKey: $0) } + (layer.sublayers ?? []).flatMap(animations)
}

/// The motion of a layer tree that never ends.
private func endless(_ view: NSView) -> CAAnimation? {
  view.layer.flatMap { animations($0).first { $0.repeatCount > 1_000_000 && $0.beginTime > 0 } }
}

/// Starts the motion of a progress indicator and answers the time that is `moment` milliseconds
/// after its begin. AppKit moves it only in a window on the screen, so the window is ordered in,
/// transparent.
func moving(_ view: NSView, in window: NSWindow, at moment: Double) -> CFTimeInterval {
  window.alphaValue = 0
  window.ignoresMouseEvents = true
  window.orderBack(nil)
  (view as? NSProgressIndicator)?.startAnimation(nil)
  let limit = Date(timeIntervalSinceNow: 5)
  while endless(view) == nil && limit > Date() { RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.02)) }
  guard let motion = endless(view) else {
    FileHandle.standardError.write("\(type(of: view)) does not move\n".data(using: .utf8)!)
    exit(1)
  }
  return motion.beginTime + moment / 1000
}

/// What Core Animation answers about the motion of the view, and the layers it moves.
func motionFacts(_ view: NSView) -> Facts {
  var found: Facts = [:]
  func visit(_ layer: CALayer) {
    if let motion = animations(layer).first(where: { $0.repeatCount > 1_000_000 }), layer.animationKeys()?.isEmpty == false {
      if let frames = spokes(layer, motion) { found = frames; return }
      found = ["animation": facts(motion), "layers": (layer.sublayers ?? []).filter { !$0.isHidden }.map(moved)]
    }
    layer.sublayers?.forEach(visit)
  }
  view.layer.map(visit)
  return found
}

private let spokeCount = 8

/// A spinner shows the frames of one picture in turn: `spokeCount` spokes that stay where they are,
/// each with an opacity of its own in every frame. The box of the first spoke, which points up,
/// is in shares of a frame.
private func spokes(_ layer: CALayer, _ motion: CAAnimation) -> Facts? {
  guard let frames = motion as? CAKeyframeAnimation, frames.keyPath == "contentsRect", let count = frames.values?.count,
    let contents = layer.contents, CFGetTypeID(contents as CFTypeRef) == CGImage.typeID else { return nil }
  let picture = contents as! CGImage
  let side = picture.height
  var alphas = [UInt8](repeating: 0, count: picture.width * side)
  let drawn = alphas.withUnsafeMutableBytes { bytes in
    CGContext(data: bytes.baseAddress, width: picture.width, height: side, bitsPerComponent: 8, bytesPerRow: picture.width, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.alphaOnly.rawValue)
      .map { $0.draw(picture, in: CGRect(x: 0, y: 0, width: picture.width, height: side)) } != nil
  }
  guard drawn, picture.width == side * count else { return nil }
  let alpha = { (frame: Int, x: Int, y: Int) in CGFloat(alphas[y * picture.width + frame * side + x]) / 255 }
  let half = CGFloat(side) / 2
  let peak = alpha(0, side / 2, side / 8)
  // The next spokes begin an eighth of the frame away from the middle.
  let across = (side * 3 / 8..<side * 5 / 8).filter { alpha(0, $0, side / 8) > peak / 2 }
  let down = (0..<side / 2).filter { alpha(0, side / 2, $0) > peak / 2 }
  let middle = half - CGFloat(down.count) / 2
  let opacities = (0..<spokeCount).map { spoke -> [Double] in
    let angle = 2 * CGFloat.pi * CGFloat(spoke) / CGFloat(spokeCount)
    return (0..<count).map { number(alpha($0, Int(half + middle * sin(angle)), Int(half - middle * cos(angle)))) }
  }
  let share = { (value: Int) in number(CGFloat(value) / CGFloat(side)) }
  return ["duration": number(motion.duration), "mode": frames.calculationMode.rawValue, "opacities": opacities,
          "spoke": ["x": share(across[0]), "y": share(down[0]), "width": share(across.count), "height": share(down.count)]]
}

private func moved(_ layer: CALayer) -> Facts {
  var found: Facts = ["width": number(layer.bounds.width), "height": number(layer.bounds.height), "radius": number(layer.cornerRadius), "anchor": [number(layer.anchorPoint.x), number(layer.anchorPoint.y)]]
  if let gradient = layer as? CAGradientLayer {
    found["stops"] = (gradient.locations ?? []).map { number(CGFloat(truncating: $0)) }
    found["from"] = [number(gradient.startPoint.x), number(gradient.startPoint.y)]
    found["to"] = [number(gradient.endPoint.x), number(gradient.endPoint.y)]
  }
  if let inner = layer.sublayers, !inner.isEmpty { found["layers"] = inner.map(moved) }
  return found
}

private func facts(_ animation: CAAnimation) -> Facts {
  var found: Facts = ["duration": number(animation.duration)]
  if animation.beginTime > 0 && animation.beginTime < 1000 { found["begin"] = number(animation.beginTime) }
  if animation.repeatCount > 0 { found["repeats"] = animation.repeatCount > 1_000_000 ? "infinite" : number(CGFloat(animation.repeatCount)) }
  if let curve = animation.timingFunction { found["curve"] = [1, 2].flatMap { at in points(curve, at) } }
  if let property = animation as? CAPropertyAnimation { found["key"] = property.keyPath }
  if let basic = animation as? CABasicAnimation {
    found["values"] = [basic.fromValue, basic.toValue].compactMap { $0 }.map(value)
  }
  if let frames = animation as? CAKeyframeAnimation {
    found["values"] = (frames.values ?? []).map(value)
    found["times"] = (frames.keyTimes ?? []).map { number(CGFloat(truncating: $0)) }
    found["mode"] = frames.calculationMode.rawValue
  }
  if let group = animation as? CAAnimationGroup { found["animations"] = (group.animations ?? []).map(facts) }
  return found
}

private func points(_ curve: CAMediaTimingFunction, _ at: Int) -> [Double] {
  var point: [Float] = [0, 0]
  curve.getControlPoint(at: at, values: &point)
  return point.map { number(CGFloat($0)) }
}

/// A number, the scale and place of a transform, or the opacities of the stops of a gradient,
/// whose color the picture answers.
private func value(_ value: Any) -> Any {
  if let transform = value as? CATransform3D {
    return ["scaleX": number(transform.m11), "scaleY": number(transform.m22), "x": number(transform.m41), "y": number(transform.m42)]
  }
  if let colors = value as? [Any] { return colors.map { number(($0 as! CGColor).alpha) } }
  return (value as? NSNumber).map { number(CGFloat(truncating: $0)) } ?? "\(value)"
}
