// Animators that the application pauses, turns around or lets go on, and transitions that it drives
// itself.
import UIKit

private let curves: [String: UIView.AnimationCurve] = ["easeInOut": .easeInOut, "easeIn": .easeIn, "easeOut": .easeOut, "linear": .linear]
private func named(_ name: Any?) -> UIView.AnimationCurve { curves[(name as! String).components(separatedBy: ".").last!]! }
/// The way that everything goes here.
private let way = 100.0

/// Lets the application `change` how the view moves, and then says where the view is on its way at
/// each of the times after that. The host holds the time that UIKit counts from; the clock of the
/// window stands still only when the animations are there.
private func rows(_ view: UIView, _ given: Facts, after change: () -> Void) throws -> Facts {
  let start = CACurrentMediaTime()
  try hold(start)
  change()
  wait(0.03)
  let clock = view.window!.layer
  clock.speed = 0
  let found = (given["times"] as! [Double]).map { time -> [Double] in
    clock.timeOffset = start + time / 1000
    CATransaction.flush()
    return [time, rounded(Double(view.layer.presentation()!.position.x) / way)]
  }
  try hold(-1)
  return ["name": given["name"]!, "at": found]
}

private func box(in window: UIWindow) -> UIView {
  let view = UIView(frame: CGRect(x: -5, y: 0, width: 10, height: 10))
  window.addSubview(view)
  CATransaction.flush()
  return view
}

private func timing(_ given: Facts?) -> UITimingCurveProvider? {
  guard let given else { return nil }
  let values = given["arguments"] as! Facts
  if given["type"] as! String == "UICubicTimingParameters" { return UICubicTimingParameters(animationCurve: named(values["animationCurve"])) }
  return UISpringTimingParameters(mass: values["mass"] as! Double, stiffness: values["stiffness"] as! Double, damping: values["damping"] as! Double, initialVelocity: .zero)
}

/// A `UIViewPropertyAnimator` in the state that its arguments say.
private func animator(_ given: Facts) throws -> Facts {
  let values = ((given["facts"] as! [Facts])[0]["spec"] as! Facts)["arguments"] as! Facts
  let window = stage()
  let view = box(in: window)
  let animator = UIViewPropertyAnimator(duration: values["duration"] as! Double, curve: named(values["curve"])) { view.center.x = way }
  if let linearly = values["scrubsLinearly"] as? Bool { animator.scrubsLinearly = linearly }
  if let share = values["fractionComplete"] as? Double {
    animator.pauseAnimation()
    animator.fractionComplete = share
    if let reversed = values["isReversed"] as? Bool { animator.isReversed = reversed }
    wait(0.03)
  }
  let found = try rows(view, given) {
    if let delay = values["delay"] as? Double { return animator.startAnimation(afterDelay: delay) }
    if values["isRunning"] as? Bool == false { return }
    guard let factor = values["durationFactor"] as? Double else { return animator.startAnimation() }
    animator.continueAnimation(withTimingParameters: timing(values["withTimingParameters"] as? Facts), durationFactor: factor)
  }
  animator.stopAnimation(true)
  return found
}

private class Driven: NSObject, UIViewControllerTransitioningDelegate, UIViewControllerAnimatedTransitioning {
  let driver = UIPercentDrivenInteractiveTransition()
  let length: Double
  let curve: UIView.AnimationCurve
  var view: UIView?

  init(_ values: Facts) {
    let own = (values["animation"] as! Facts)["arguments"] as! Facts
    let option = (own["options"] as? [String])?[0].dropFirst("curve".count)
    length = (own["withDuration"] ?? own["duration"]) as! Double
    curve = named(option.map { $0.prefix(1).lowercased() + $0.dropFirst() } ?? own["curve"])
    super.init()
    driver.completionSpeed = values["completionSpeed"] as? Double ?? 1
    if let end = values["completionCurve"] { driver.completionCurve = named(end) }
    if let own = timing(values["timingCurve"] as? Facts) { driver.timingCurve = own }
  }

  func animationController(forPresented presented: UIViewController, presenting: UIViewController, source: UIViewController) -> UIViewControllerAnimatedTransitioning? { self }
  func interactionControllerForPresentation(using animator: UIViewControllerAnimatedTransitioning) -> UIViewControllerInteractiveTransitioning? { driver }
  func transitionDuration(using context: UIViewControllerContextTransitioning?) -> TimeInterval { length }

  /// Puts the view into the transition and returns how it moves.
  func place(_ context: UIViewControllerContextTransitioning) -> () -> Void {
    let view = context.view(forKey: .to)!
    view.frame = CGRect(x: -5, y: 0, width: 10, height: 10)
    context.containerView.addSubview(view)
    self.view = view
    return { view.center.x = way }
  }

  func animateTransition(using context: UIViewControllerContextTransitioning) {
    let options = UIView.AnimationOptions(rawValue: UInt(curve.rawValue) << 16)
    UIView.animate(withDuration: length, delay: 0, options: options, animations: place(context)) { _ in context.completeTransition(!context.transitionWasCancelled) }
  }
}

/// A transition whose animator UIKit gets, so that it can stop it.
private final class Interruptible: Driven {
  private var animator: UIViewPropertyAnimator?

  func interruptibleAnimator(using context: UIViewControllerContextTransitioning) -> UIViewImplicitlyAnimating {
    if let animator { return animator }
    let made = UIViewPropertyAnimator(duration: length, curve: curve, animations: place(context))
    made.addCompletion { _ in context.completeTransition(!context.transitionWasCancelled) }
    animator = made
    return made
  }

  override func animateTransition(using context: UIViewControllerContextTransitioning) { interruptibleAnimator(using: context).startAnimation() }
}

/// A transition that the finger drove to `percentComplete` and then let go.
private func driven(_ given: Facts) throws -> Facts {
  let values = ((given["facts"] as! [Facts])[0]["spec"] as! Facts)["arguments"] as! Facts
  let window = stage()
  let shown = UIViewController()
  let isAnimator = (values["animation"] as! Facts)["type"] as! String == "UIViewPropertyAnimator"
  let transition = isAnimator ? Interruptible(values) : Driven(values)
  (shown.modalPresentationStyle, shown.transitioningDelegate) = (.custom, transition)
  window.rootViewController!.present(shown, animated: true)
  for _ in 0..<100 where transition.view == nil { wait(0.02) }
  guard let view = transition.view else { throw HostError("the transition did not begin") }
  transition.driver.update(values["percentComplete"] as! Double)
  wait(0.05)
  return try rows(view, given) {
    guard let finishes = values["finishes"] as? Bool else { return }
    if finishes { transition.driver.finish() } else { transition.driver.cancel() }
  }
}

func running(_ given: Facts) throws -> Facts {
  let type = ((given["facts"] as! [Facts])[0]["spec"] as! Facts)["type"] as! String
  return try type.hasPrefix("UIViewPropertyAnimator") ? animator(given) : driven(given)
}
