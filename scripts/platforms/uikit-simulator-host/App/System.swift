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

/// What a view of the application is given that moves beside a transition of the system.
@MainActor func alongside(_ root: UIViewController) async {
  var found: [Facts] = []
  let beside = { (name: String, from: UIViewController, start: () -> Void) in
    let box = UIView(frame: CGRect(x: 20, y: 300, width: 20, height: 20))
    from.view.window!.addSubview(box)
    start()
    let coordinator = from.transitionCoordinator
    coordinator?.animate(alongsideTransition: { _ in box.center.x += 100 }) { _ in box.removeFromSuperview() }
    await pause(0.05)
    found.append(["name": name, "duration": coordinator?.transitionDuration ?? -1, "curve": coordinator?.completionCurve.rawValue ?? -1, "animations": animations(of: box.layer)])
    await pause(1.2)
  }
  let styles: [(String, UIModalTransitionStyle, UIModalPresentationStyle)] = [("cover", .coverVertical, .fullScreen), ("dissolve", .crossDissolve, .fullScreen), ("flip", .flipHorizontal, .fullScreen), ("page sheet", .coverVertical, .pageSheet), ("form sheet", .coverVertical, .formSheet)]
  for (name, style, presentation) in styles {
    let shown = UIViewController()
    shown.view.backgroundColor = .yellow
    (shown.modalTransitionStyle, shown.modalPresentationStyle) = (style, presentation)
    await beside(name + " comes", root) { root.present(shown, animated: true) }
    await beside(name + " goes", root) { root.dismiss(animated: true) }
  }
  let navigation = UINavigationController(rootViewController: UIViewController())
  navigation.modalPresentationStyle = .fullScreen
  root.present(navigation, animated: false)
  await pause(0.5)
  await beside("push", navigation) { navigation.pushViewController(UIViewController(), animated: true) }
  await beside("pop", navigation) { navigation.popViewController(animated: true) }
  root.dismiss(animated: false)
  await pause(0.5)
  Record.shared.write("alongside", found)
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
