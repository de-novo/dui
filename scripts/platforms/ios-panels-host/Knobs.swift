// The controls with parts of glass, which only a started device draws: each at a place of its own on
// a plain page, so that the picture of the screen can be read there.
import UIKit

@MainActor private func made<T: UIView>(_ view: T, _ change: (T) -> Void) -> T {
  change(view)
  return view
}
@MainActor private func segments(_ change: (UISegmentedControl) -> Void = { _ in }) -> UIView {
  made(UISegmentedControl(items: ["One", "Two", "Three"])) {
    $0.selectedSegmentIndex = 0
    change($0)
  }
}
@MainActor private func slider(_ value: Float, _ change: (UISlider) -> Void = { _ in }) -> UIView {
  made(UISlider(frame: CGRect(x: 0, y: 0, width: 160, height: 34))) {
    $0.value = value
    change($0)
  }
}
@MainActor private func toggle(_ isOn: Bool, isEnabled: Bool = true) -> UIView {
  made(UISwitch()) {
    $0.isOn = isOn
    $0.isEnabled = isEnabled
  }
}
@MainActor private func button(_ configuration: UIButton.Configuration) -> UIView {
  var configuration = configuration
  configuration.title = "Button"
  return UIButton(configuration: configuration)
}

/// Two columns of controls from the place under the status bar, one row for each 60 points.
@MainActor private func columns(_ rows: [[UIView]]) -> UIViewController {
  let page = UIViewController()
  page.view.backgroundColor = .systemBackground
  for (row, views) in rows.enumerated() {
    for (column, view) in views.enumerated() {
      view.sizeToFit()
      view.frame.origin = CGPoint(x: 20 + 190 * CGFloat(column), y: 100 + 60 * CGFloat(row))
      if view is UISlider { view.frame.size = CGSize(width: 160, height: 34) }
      page.view.addSubview(view)
    }
  }
  return page
}

@MainActor let knobCases: [PanelCase] = [
  PanelCase(id: "knobs", source: "UISlider, UISwitch, UISegmentedControl", isFull: true) {
    columns([
      [slider(0.3), slider(0.3) { $0.isEnabled = false }], [toggle(true), toggle(false)], [toggle(true, isEnabled: false), toggle(false, isEnabled: false)],
      [segments(), segments { $0.isEnabled = false }], [segments { $0.setEnabled(false, forSegmentAt: 0) }, segments { $0.setEnabled(false, forSegmentAt: 1) }],
      [made(UISearchTextField(frame: CGRect(x: 0, y: 0, width: 160, height: 36))) { $0.placeholder = "Search" }, made(UIDatePicker()) {
        $0.preferredDatePickerStyle = .compact
        $0.date = Date(timeIntervalSince1970: 1_767_225_600)
      }],
      [button(.glass()), button(.prominentGlass())], [button(.clearGlass()), button(.prominentClearGlass())],
    ])
  }
]
