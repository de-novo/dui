// One standard control, how to make it, and which states it has.
import UIKit

struct Spec {
  /// The model's control kind, and the variant within it.
  let kind: String
  let variant: String?
  /// The public UIKit or SwiftUI call that makes it.
  let source: String
  /// Button sizes it is drawn in. Empty: the control has one size.
  var sizes: [UIButton.Configuration.Size] = []
  /// State combinations, by the model's state names.
  var states: [[String]] = [[]]
  /// The frame for views that take their size from the layout.
  var frame: CGSize? = nil
  var probes: (UIView) -> [String: Probe] = { _ in [:] }
  let make: () -> UIView

  var name: String { variant.map { "\(kind).\($0)" } ?? kind }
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
  case ("selected", let control as UIControl): control.isSelected = true
  default: return false
  }
  return true
}
