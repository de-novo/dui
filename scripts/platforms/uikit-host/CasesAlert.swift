// UIAlertController as an alert: its view alone, never presented. Mac Catalyst draws the panel
// a Mac window has; the text and the buttons are UIKit's own.
import UIKit

private var alerts: [UIAlertController] = []

private func alertView(_ message: String?, _ actions: [(String, UIAlertAction.Style)], preferred: Bool = false, enabled: Bool = true) -> UIView {
  let alert = UIAlertController(title: "Title", message: message, preferredStyle: .alert)
  for (title, style) in actions { alert.addAction(UIAlertAction(title: title, style: style)) }
  if preferred { alert.preferredAction = alert.actions.first }
  for action in alert.actions { action.isEnabled = enabled }
  alerts.append(alert)
  // The view moves to the corner of what holds it. The holder clips the shadow, which belongs
  // to the panel's window on a Mac.
  let holder = UIView()
  holder.clipsToBounds = true
  holder.addSubview(alert.view)
  return holder
}

/// The size is the one the view gives itself as soon as it is laid out in a window.
private func alertSpec(_ example: String?, height: CGFloat, _ slots: [String: [Any]], _ make: @escaping () -> UIView) -> Spec {
  Spec(kind: "alert-dialog", variant: nil, example: example, source: "UIAlertController(preferredStyle: .alert)",
       frame: CGSize(width: 320, height: height),
       slots: ["title": ["Title"]].merging(slots) { $1 }, make: make)
}

private func action(_ title: String, _ variant: String? = nil, _ state: [String] = []) -> Facts {
  inner("dialog-action", variant: variant, state: state, ["label": [title]])
}

let alertSpecs: [Spec] = [
  alertSpec(nil, height: 286, ["text": ["Message"], "actions": [action("Delete", "destructive"), action("Other"), action("Cancel", "default")]]) {
    alertView("Message", [("Delete", .destructive), ("Other", .default), ("Cancel", .cancel)])
  },
  alertSpec("preferred", height: 174, ["text": ["Message"], "actions": [action("OK", "preferred")]]) {
    alertView("Message", [("OK", .default)], preferred: true)
  },
  alertSpec("title", height: 163, ["actions": [action("OK")]]) { alertView(nil, [("OK", .default)]) },
  alertSpec("disabled", height: 230, ["text": ["Message"], "actions": [action("Delete", "destructive", ["disabled"]), action("Other", nil, ["disabled"])]]) {
    alertView("Message", [("Delete", .destructive), ("Other", .default)], enabled: false)
  },
  alertSpec("preferred-disabled", height: 174, ["text": ["Message"], "actions": [action("OK", "preferred", ["disabled"])]]) {
    alertView("Message", [("OK", .default)], preferred: true, enabled: false)
  },
]
