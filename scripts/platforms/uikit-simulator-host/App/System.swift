// What the running system tells: the keyboard's movement, the focus and the tilt of the device.
import UIKit

@MainActor func keyboard(_ root: UIViewController) async {
  var told: [Facts] = []
  let names: [(String, Notification.Name)] = [
    ("willShow", UIResponder.keyboardWillShowNotification), ("didShow", UIResponder.keyboardDidShowNotification),
    ("willHide", UIResponder.keyboardWillHideNotification), ("didHide", UIResponder.keyboardDidHideNotification),
    ("willChangeFrame", UIResponder.keyboardWillChangeFrameNotification), ("didChangeFrame", UIResponder.keyboardDidChangeFrameNotification),
  ]
  let box = UIView(frame: CGRect(x: 20, y: 300, width: 20, height: 20))
  root.view.addSubview(box)
  let tokens = names.map { name, notification in
    NotificationCenter.default.addObserver(forName: notification, object: nil, queue: nil) { note in
      MainActor.assumeIsolated {
        let duration = note.userInfo?[UIResponder.keyboardAnimationDurationUserInfoKey] as? Double ?? -1
        let curve = note.userInfo?[UIResponder.keyboardAnimationCurveUserInfoKey] as? UInt ?? 0
        box.layer.removeAllAnimations()
        UIView.animate(withDuration: duration, delay: 0, options: UIView.AnimationOptions(rawValue: curve << 16)) { box.center.x += 100 }
        told.append(["name": name, "duration": duration, "curve": curve, "animations": animations(of: box.layer)])
      }
    }
  }
  let field = UITextField(frame: CGRect(x: 20, y: 100, width: 200, height: 40))
  root.view.addSubview(field)
  field.becomeFirstResponder()
  await pause(2.5)
  field.resignFirstResponder()
  await pause(1.5)
  tokens.forEach(NotificationCenter.default.removeObserver)
  Record.shared.write("keyboard", told)
  [box, field].forEach { $0.removeFromSuperview() }
}

/// A transition of the application's own: the screen fades in evenly.
private final class Fade: NSObject, UIViewControllerAnimatedTransitioning, UIViewControllerTransitioningDelegate {
  func transitionDuration(using context: UIViewControllerContextTransitioning?) -> TimeInterval { 0.8 }
  func animateTransition(using context: UIViewControllerContextTransitioning) {
    let shown = context.view(forKey: .to)!
    context.containerView.addSubview(shown)
    shown.alpha = 0
    UIView.animate(withDuration: 0.8, delay: 0, options: .curveLinear) { shown.alpha = 1 } completion: { context.completeTransition($0) }
  }
  func animationController(forPresented _: UIViewController, presenting _: UIViewController, source _: UIViewController) -> UIViewControllerAnimatedTransitioning? { self }
}

/// Views of the application that move beside a transition of the system: `around` is in the window,
/// and `inside` where the transition draws the two screens.
@MainActor private func beside(_ from: UIViewController, _ window: UIWindow, _ start: () -> Void) async -> Facts {
  let boxes = [UIView(frame: CGRect(x: 20, y: 300, width: 20, height: 20)), UIView(frame: CGRect(x: 20, y: 340, width: 20, height: 20))]
  window.addSubview(boxes[0])
  start()
  let coordinator = from.transitionCoordinator ?? from.presentedViewController?.transitionCoordinator
  coordinator?.containerView.addSubview(boxes[1])
  coordinator?.animateAlongsideTransition(in: window, animation: { _ in boxes[0].center.x += 100 })
  coordinator?.animate(alongsideTransition: { _ in boxes[1].center.x += 100 }) { _ in boxes.forEach { $0.removeFromSuperview() } }
  // The coordinator is gone when the transition is over.
  let told: Facts = ["duration": coordinator?.transitionDuration ?? -1, "curve": coordinator?.completionCurve.rawValue ?? -1]
  var steps: [[[Double]]] = [[], []]
  var given: [[Facts]] = []
  await Frames.during(1.2) { time in
    if given.isEmpty { given = boxes.map { animations(of: $0.layer) } }
    for (index, box) in boxes.enumerated() {
      guard let x = box.layer.presentation()?.position.x, steps[index].last?[1] != rounded(x) else { continue }
      steps[index].append([rounded(time), rounded(x)])
    }
  }
  return told.merging([
    "around": ["animations": given.first ?? [], "steps": steps[0]], "inside": ["animations": given.last ?? [], "steps": steps[1]],
  ]) { $1 }
}

@MainActor func alongside(_ root: UIViewController) async {
  var found: [Facts] = []
  // A screen that covers another one takes its view out of the window.
  let window = root.view.window!
  let see = { (name: String, from: UIViewController, start: () -> Void) in
    found.append(await beside(from, window, start).merging(["name": name]) { $1 })
    Record.shared.write("alongside", found)
  }
  let styles: [(String, UIModalTransitionStyle, UIModalPresentationStyle)] = [("cover", .coverVertical, .fullScreen), ("dissolve", .crossDissolve, .fullScreen), ("flip", .flipHorizontal, .fullScreen), ("page sheet", .coverVertical, .pageSheet), ("form sheet", .coverVertical, .formSheet)]
  for (name, style, presentation) in styles {
    let shown = UIViewController()
    shown.view.backgroundColor = .yellow
    (shown.modalTransitionStyle, shown.modalPresentationStyle) = (style, presentation)
    await see(name + " comes", root) { root.present(shown, animated: true) }
    await see(name + " goes", root) { root.dismiss(animated: true) }
  }
  let (own, fade) = (UIViewController(), Fade())
  (own.modalPresentationStyle, own.transitioningDelegate) = (.fullScreen, fade)
  await see("own comes", root) { root.present(own, animated: true) }
  root.dismiss(animated: false)
  await pause(0.5)
  let navigation = UINavigationController(rootViewController: UIViewController())
  navigation.modalPresentationStyle = .fullScreen
  root.present(navigation, animated: false)
  await pause(0.5)
  await see("push", navigation) { navigation.pushViewController(UIViewController(), animated: true) }
  await see("pop", navigation) { navigation.popViewController(animated: true) }
  root.dismiss(animated: false)
  await pause(0.5)
}

@MainActor func tilts() {
  let effect = { (path: String, type: UIInterpolatingMotionEffect.EffectType, low: Any, high: Any) in
    let made = UIInterpolatingMotionEffect(keyPath: path, type: type)
    (made.minimumRelativeValue, made.maximumRelativeValue) = (low, high)
    return made
  }
  let across = effect("center.x", .tiltAlongHorizontalAxis, -10, 30)
  let down = effect("center.y", .tiltAlongVerticalAxis, 4, 8)
  let group = UIMotionEffectGroup()
  group.motionEffects = [across, down]
  let offsets = [(0, 0), (1, 0), (-1, 0.5), (0.3, -0.7)] as [(CGFloat, CGFloat)]
  Record.shared.write("tilts", offsets.map { horizontal, vertical -> Facts in
    let found = { (one: UIMotionEffect) in (one.keyPathsAndRelativeValues(forViewerOffset: UIOffset(horizontal: horizontal, vertical: vertical)) ?? [:]).mapValues { "\($0)" } }
    return ["horizontal": rounded(horizontal), "vertical": rounded(vertical), "across": found(across), "down": found(down), "group": found(group)]
  })
}

private final class Focusable: UIView {
  var seen: (String, [Facts]) -> Void = { _, _ in }
  override var canBecomeFocused: Bool { true }

  override func didUpdateFocus(in context: UIFocusUpdateContext, with coordinator: UIFocusAnimationCoordinator) {
    let name = context.nextFocusedView === self ? "gains" : "loses"
    var duration = -1.0
    let change = { (animation: UIFocusAnimationContext) in
      duration = animation.duration
      self.center.x += 100
    }
    coordinator.addCoordinatedAnimations({ self.alpha = 0.5 }, completion: nil)
    if name == "gains" { coordinator.addCoordinatedFocusingAnimations(change) } else { coordinator.addCoordinatedUnfocusingAnimations(change) }
    DispatchQueue.main.async { self.seen(name, animations(of: self.layer) + [["duration": duration, "key": "told"]]) }
  }
}

/// Touch.swift presses keys while the label "keys" is there, which moves the focus on an iPad.
@MainActor func focus(_ root: UIViewController) async {
  var found: [Facts] = []
  let keys = marked("keys", root.view)
  let views = [200, 260, 320].map { top in
    let view = Focusable(frame: CGRect(x: 20, y: top, width: 40, height: 40))
    view.backgroundColor = .blue
    view.seen = { found.append(["how": $0, "animations": $1]) }
    root.view.addSubview(view)
    return view
  }
  // There is a focus only after the first key.
  var system: UIFocusSystem?
  for turn in 0..<9 {
    system = UIFocusSystem.focusSystem(for: root.view.window!)
    system?.requestFocusUpdate(to: views[turn % 3])
    await pause(1)
  }
  Record.shared.write("focus", ["enabled": system != nil, "changes": found])
  (views + [keys]).forEach { $0.removeFromSuperview() }
}
