// One standard control, how to make it, and which states it has.
import UIKit

struct Spec {
  /// The model's control kind, and the variant within it.
  let kind: String
  let variant: String?
  /// Tells apart cases of one kind and variant that differ in their content.
  var example: String? = nil
  /// The public UIKit or SwiftUI call that makes it.
  let source: String
  /// The model's size of a control that UIKit makes in several sizes by its style.
  var size: String? = nil
  /// Button sizes it is drawn in. Empty: the control has one size.
  var sizes: [UIButton.Configuration.Size] = []
  /// State combinations, by the model's state names.
  var states: [[String]] = [[]]
  /// The frame for views that take their size from the layout.
  var frame: CGSize? = nil
  var probes: (UIView) -> [String: Probe] = { _ in [:] }
  /// Probes for this case alone, in place of those of its kind.
  var ownProbes: ((UIView) -> [String: Probe])? = nil
  /// What the application puts into the control, by the model's slot names (`Content.swift`).
  var slots: [String: [Any]] = [:]
  /// Numbers of the control that UIKit does not hold as such, such as the days of a month.
  var numbers: Facts = [:]
  /// The room the application leaves the control inside the frame: the space at both sides.
  var inset: CGFloat? = nil
  /// The color the application chose in the control, and the one it put behind it.
  var accent: String? = nil
  var background: String? = nil
  /// The size of the font the application chose in the control, and the line a text style has.
  var fontSize: Double? = nil
  var lineHeight: Double? = nil
  /// How long the control moves after it appears, in seconds. It is drawn at rest.
  var moves: TimeInterval = 0
  let make: () -> UIView

  var name: String { [kind, variant, example].compactMap { $0 }.joined(separator: ".") }
}

func sizeName(_ size: UIButton.Configuration.Size) -> String {
  switch size {
  case .mini: "mini"
  case .small: "small"
  case .medium: "medium"
  case .large: "large"
  @unknown default: "unknown"
  }
}

/// Sets a state the model names. Returns false when this view has no such state.
func apply(_ state: String, to view: UIView) -> Bool {
  switch (state, view) {
  case ("disabled", let control as UIControl): control.isEnabled = false
  case ("pressed", let control as UIControl): control.isHighlighted = true
  case ("checked", let toggle as UISwitch): toggle.isOn = true
  case ("pressed", let cell as UICollectionViewCell): cell.isHighlighted = true
  case ("selected", let cell as UICollectionViewCell): cell.isSelected = true
  case ("pressed", let table as OneRowTable): table.visibleCells.forEach { $0.setHighlighted(true, animated: false) }
  case ("selected", let table as OneRowTable): table.selectRow(at: IndexPath(row: 0, section: 0), animated: false, scrollPosition: .none)
  case ("focused", _) where !(view is UIControl), ("indeterminate", _ as LoadingRoom): return true
  // The application gives a view of SwiftUI these states before it is hosted.
  case ("disabled", _) where !(view is UIControl), ("checked", _) where !(view is UIControl), ("expanded", _) where !(view is UIControl): return true
  case ("selected", let control as UIControl): control.isSelected = true
  default: return false
  }
  return true
}
