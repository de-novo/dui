// The buttons that have no configuration: `UIButton(type:)`, whose title, pictures, shadow and
// insets the application sets one by one.
import UIKit

/// What the application puts behind a button whose title is white.
private let (behind, behindColor) = ("#336699", UIColor(red: 0.2, green: 0.4, blue: 0.6, alpha: 1))

/// A picture in a color of its own, and the same block as an entry of a slot. A side that UIKit
/// stretches has no length there.
private func orange(_ width: CGFloat, _ height: CGFloat) -> UIImage { plate(1, 0.6, 0, CGSize(width: width, height: height)) }
private func orangeBox(width: Double? = nil, height: Double? = nil) -> Facts {
  var box: Facts = ["color": "#ff9900"]
  if let width { box["width"] = width }
  if let height { box["height"] = height }
  return ["box": box]
}

private func plainButton(_ type: UIButton.ButtonType, icon: Bool = false, _ change: (UIButton) -> Void = { _ in }) -> UIButton {
  let button = UIButton(type: type)
  button.setTitle("Button", for: .normal)
  if type == .custom { button.backgroundColor = behindColor }
  if icon { button.setImage(type == .custom ? orange(16, 16) : blockImage(16, 16), for: .normal) }
  change(button)
  return button
}

private func plainSpec(
  _ type: UIButton.ButtonType, _ example: String? = nil, source: String, icon: Bool = false, states: [[String]] = [[]],
  numbers: Facts = [:], slots: [String: [Any]] = [:], title: Bool = true, frame: CGSize? = nil, _ change: @escaping (UIButton) -> Void = { _ in }
) -> Spec {
  var shown = slots
  if title { shown["label"] = ["Button"] }
  if icon { shown["icon"] = [type == .custom ? orangeBox(width: 16, height: 16) : box(16, 16)] }
  return Spec(kind: "plain-button", variant: type == .custom ? "custom" : "system", example: example, source: source, states: states, frame: frame, ownProbes: plainButtonProbes,
              slots: shown, numbers: numbers, background: type == .custom ? behind : nil, make: { plainButton(type, icon: icon, change) })
}

/// The colors of the picture at both of its ends and of what lies behind the button, and the title.
private func plainButtonProbes(_ view: UIView) -> [String: Probe] {
  guard let button = view as? UIButton else { return [:] }
  var probes: [String: Probe] = ["fill": .color(CGPoint(x: 0.5, y: 0.5)), "end": .color(CGPoint(x: view.bounds.maxX - 0.5, y: view.bounds.maxY - 0.5))]
  if let title = button.titleLabel, title.frame.width > 0 { probes["title"] = .markOnFill(title.frame.insetBy(dx: -2, dy: -2), least: 6) }
  if let picture = button.imageView, picture.frame.width > 0 {
    probes["icon"] = .color(CGPoint(x: picture.frame.minX + 3, y: picture.frame.midY))
    probes["iconEnd"] = .color(CGPoint(x: picture.frame.maxX - 3, y: picture.frame.midY))
  }
  return probes
}

/// What UIKit answers for a button without a configuration: where its parts stand, and the shadow
/// of its title.
func plainButtonFacts(_ button: UIButton) -> Facts {
  guard let title = button.titleLabel else { return [:] }
  let content = button.contentRect(forBounds: button.bounds)
  var facts: Facts = [
    "titleFrame": rect(title.frame), "font": describe(title.font), "titleColor": schemes(button.currentTitleColor),
    "contentRect": rect(content), "backgroundRect": rect(button.backgroundRect(forBounds: button.bounds)),
    "shadowOffset": size(title.shadowOffset),
  ]
  if let color = title.shadowColor { facts["shadowColor"] = schemes(color) }
  if button.currentImage != nil { facts["imageRect"] = rect(button.imageRect(forContentRect: content)) }
  return facts
}

private let insets = UIEdgeInsets(top: 6, left: 12, bottom: 2, right: 4)
/// The insets as numbers of the control, for its title or its picture.
private func given(_ part: String, _ insets: UIEdgeInsets) -> Facts {
  ["\(part)-top": Double(insets.top), "\(part)-left": Double(insets.left), "\(part)-bottom": Double(insets.bottom), "\(part)-right": Double(insets.right)]
}
private let room = CGSize(width: 160, height: 60)
private let allSides = UIEdgeInsets(top: 14, left: 14, bottom: 14, right: 14)

private let shadowSlot: [String: [Any]] = ["shadow": [["text": "Button", "color": "#ff0000"]]]
private let shadowOffset: Facts = ["shadow-x": 2, "shadow-y": 3]
private func shadowed(_ button: UIButton) {
  button.setTitleShadowColor(.red, for: .normal)
}
private func shadowedAside(_ button: UIButton) {
  shadowed(button)
  button.titleLabel?.shadowOffset = CGSize(width: 2, height: 3)
}
private func steady(_ button: UIButton) {
  button.adjustsImageWhenHighlighted = false
  button.adjustsImageWhenDisabled = false
}
private let steadyNumbers: Facts = ["steady-pressed": 1, "steady-disabled": 1]

let plainButtonSpecs: [Spec] = [
  plainSpec(.system, source: "UIButton(type: .system)", states: pressable),
  plainSpec(.system, "icon", source: "UIButton(type: .system).setImage(_:for:)", icon: true, states: pressable),
  plainSpec(.system, "title-insets", source: "UIButton.titleEdgeInsets", icon: true, numbers: given("title", insets)) { $0.titleEdgeInsets = insets },
  plainSpec(.system, "title-insets-alone", source: "UIButton.titleEdgeInsets", numbers: given("title", insets)) { $0.titleEdgeInsets = insets },
  plainSpec(.system, "title-insets-room", source: "UIButton.titleEdgeInsets", icon: true, numbers: given("title", insets), frame: room) { $0.titleEdgeInsets = insets },
  plainSpec(.system, "icon-insets-room", source: "UIButton.imageEdgeInsets", icon: true, numbers: given("icon", insets), frame: room) { $0.imageEdgeInsets = insets },
  plainSpec(.system, "icon-insets-alone", source: "UIButton.imageEdgeInsets", numbers: given("icon", allSides), slots: ["icon": [box(24, 24)]], title: false, frame: CGSize(width: 44, height: 44)) {
    $0.setTitle(nil, for: .normal)
    $0.setImage(blockImage(24, 24), for: .normal)
    $0.imageEdgeInsets = allSides
  },
  plainSpec(.system, "background", source: "UIButton.setBackgroundImage(_:for:)", states: pressable, slots: ["background": [orangeBox(height: 60)]]) { $0.setBackgroundImage(orange(20, 60), for: .normal) },
  plainSpec(.custom, source: "UIButton(type: .custom)", states: pressable),
  plainSpec(.custom, "icon", source: "UIButton(type: .custom).setImage(_:for:)", icon: true, states: pressable),
  plainSpec(.custom, "icon-steady", source: "UIButton.adjustsImageWhenHighlighted, adjustsImageWhenDisabled", icon: true, states: pressable, numbers: steadyNumbers, steady),
  plainSpec(.custom, "background", source: "UIButton.setBackgroundImage(_:for:)", states: pressable, slots: ["background": [orangeBox(height: 60)]]) { $0.setBackgroundImage(orange(20, 60), for: .normal) },
  plainSpec(.custom, "background-steady", source: "UIButton.adjustsImageWhenHighlighted, adjustsImageWhenDisabled", states: pressable, numbers: steadyNumbers, slots: ["background": [orangeBox(width: 120)]]) {
    $0.setBackgroundImage(orange(120, 20), for: .normal)
    steady($0)
  },
  plainSpec(.custom, "shadow", source: "UIButton.setTitleShadowColor(_:for:)", states: pressable, slots: shadowSlot, shadowed),
  plainSpec(.custom, "shadow-aside", source: "UIButton.setTitleShadowColor(_:for:), UILabel.shadowOffset", states: pressable, numbers: shadowOffset, slots: shadowSlot, shadowedAside),
  plainSpec(.custom, "shadow-reversed", source: "UIButton.reversesTitleShadowWhenHighlighted", states: pressable, numbers: shadowOffset.merging(["shadow-reverses": 1]) { $1 }, slots: shadowSlot) {
    shadowedAside($0)
    $0.reversesTitleShadowWhenHighlighted = true
  },
  plainSpec(.system, "shadow", source: "UIButton.setTitleShadowColor(_:for:)", states: pressable, slots: shadowSlot, shadowed),
]
