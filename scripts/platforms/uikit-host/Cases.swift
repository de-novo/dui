// The standard UIKit controls, and SwiftUI views whose spacing Apple does not publish.
import SwiftUI
import UIKit

func button(_ configuration: UIButton.Configuration) -> UIButton {
  var configuration = configuration
  configuration.title = "Button"
  return UIButton(configuration: configuration)
}

let pressable = [[], ["disabled"], ["pressed"]]
let allSizes: [UIButton.Configuration.Size] = [.mini, .small, .medium, .large]
let fixedDate = Date(timeIntervalSince1970: 1_767_346_860)

let configurations: [(String, UIButton.Configuration)] = [
  ("filled", .filled()), ("tinted", .tinted()), ("gray", .gray()),
  ("plain", .plain()), ("bordered", .bordered()), ("bordered-prominent", .borderedProminent()),
  ("glass", .glass()), ("prominent-glass", .prominentGlass()),
]

let buttonSpecs: [Spec] = configurations.map { name, configuration in
  Spec(
    kind: "button", variant: name, source: "UIButton.Configuration.\(name)", sizes: allSizes,
    states: pressable, make: { button(configuration) })
}

private func ring(_ style: UIActivityIndicatorView.Style) -> UIView {
  let view = UIActivityIndicatorView(style: style)
  view.hidesWhenStopped = false
  return view
}

private func segment(_ title: String, _ state: [String] = [], _ numbers: Facts = [:]) -> Facts {
  inner("segment", state: state, ["label": [title]]).merging(["numbers": numbers]) { $1 }
}
/// A segment that alone cannot be chosen.
private let off: Facts = ["off": 1]

private func segments(disabled index: Int) -> UIView {
  let control = UISegmentedControl(items: ["One", "Two", "Three"])
  control.selectedSegmentIndex = 0
  control.setEnabled(false, forSegmentAt: index)
  return control
}

let controlSpecs: [Spec] = [
  Spec(kind: "switch", variant: nil, source: "UISwitch()",
       states: [[], ["checked"], ["disabled"], ["checked", "disabled"]], make: { UISwitch() }),
  Spec(kind: "slider", variant: nil, source: "UISlider()", states: [[], ["disabled"]],
       frame: CGSize(width: 160, height: 0),
       make: { let slider = UISlider(); slider.value = 0.3; return slider }),
  Spec(kind: "segmented-control", variant: nil, source: "UISegmentedControl(items:)",
       states: [[], ["disabled"]],
       make: {
         let control = UISegmentedControl(items: ["One", "Two", "Three"])
         control.selectedSegmentIndex = 0
         return control
       }),
  Spec(kind: "segmented-control", variant: nil, example: "part-disabled", source: "UISegmentedControl.setEnabled(_:forSegmentAt:)",
       slots: ["content": [segment("One", ["selected"]), segment("Two", [], off), segment("Three")]],
       make: { segments(disabled: 1) }),
  Spec(kind: "segmented-control", variant: nil, example: "selected-disabled", source: "UISegmentedControl.setEnabled(_:forSegmentAt:)",
       slots: ["content": [segment("One", ["selected"], off), segment("Two"), segment("Three")]],
       make: { segments(disabled: 0) }),
  Spec(kind: "stepper", variant: nil, source: "UIStepper()", states: [[], ["disabled"]],
       make: { UIStepper() }),
  Spec(kind: "progress-bar", variant: nil, source: "UIProgressView(progressViewStyle: .default)",
       frame: CGSize(width: 160, height: 0),
       make: { let bar = UIProgressView(progressViewStyle: .default); bar.progress = 0.4; return bar }),
  Spec(kind: "progress-ring", variant: nil, source: "UIActivityIndicatorView.Style.medium",
       make: { ring(.medium) }),
  Spec(kind: "progress-ring", variant: nil, example: "large",
       source: "UIActivityIndicatorView.Style.large", size: "large",
       make: { ring(.large) }),
  Spec(kind: "text-field", variant: nil, source: "UITextField.BorderStyle.roundedRect",
       states: [[], ["disabled"]], frame: CGSize(width: 160, height: 0),
       make: { let field = UITextField(); field.borderStyle = .roundedRect; field.text = "Text"; return field }),
  Spec(kind: "search-field", variant: nil, source: "UISearchTextField()",
       frame: CGSize(width: 160, height: 0),
       make: { let field = UISearchTextField(); field.placeholder = "Search"; return field }),
]

/// A SwiftUI view in a hosting controller's view, as large as it wants to be, or `size`.
func hosted<Content: View>(_ content: Content, size: CGSize? = nil) -> UIView {
  let controller = UIHostingController(rootView: content)
  controller.view.backgroundColor = .clear
  controller.view.frame.size = size ?? controller.sizeThatFits(in: CGSize(width: 1000, height: 1000))
  return controller.view
}

/// A plain rectangle stands in for content, so the gaps around it read exactly.
func block(_ width: CGFloat, _ height: CGFloat) -> some View {
  Rectangle().fill(Color.black).frame(width: width, height: height)
}

let spacingSpecs: [Spec] = [
  Spec(kind: "icon-label", variant: nil, source: "SwiftUI.Label(title:icon:)",
       make: { hosted(Label { block(40, 10) } icon: { block(20, 20) }.fixedSize()) }),
  Spec(kind: "icon-label", variant: "symbol", source: "SwiftUI.Label(_:systemImage:)",
       make: { hosted(Label("Title", systemImage: "square.fill").fixedSize()) }),
  Spec(kind: "labeled-value", variant: nil, source: "SwiftUI.LabeledContent(content:label:)",
       make: { hosted(LabeledContent { block(30, 10) } label: { block(40, 10) }.fixedSize()) }),
  Spec(kind: "button-group", variant: nil, source: "SwiftUI.ControlGroup(content:)",
       make: {
         hosted(ControlGroup { Button("One") {}; Button("Two") {} }.fixedSize())
       }),
  Spec(kind: "drop-down-list", variant: nil, source: "SwiftUI.Picker, PickerStyle.menu",
       make: {
         hosted(Picker("Option", selection: .constant(0)) { Text("Option").tag(0) }
           .pickerStyle(.menu).fixedSize())
       }),
  // The picker's title and arrows alone, for the side bearings inside their frames.
  Spec(kind: "drop-down-list", variant: "title", source: "SwiftUI.Text",
       make: { hosted(Text("Option").foregroundStyle(.tint).fixedSize()) }),
  Spec(kind: "drop-down-list", variant: "arrows", source: "SwiftUI.Image(systemName:)",
       make: {
         hosted(Image(systemName: "chevron.up.chevron.down").foregroundStyle(.tint).fixedSize())
       }),
  Spec(kind: "split-view", variant: "1024", source: "SwiftUI.NavigationSplitView",
       make: {
         hosted(NavigationSplitView { Color.red } detail: { Color.blue },
                size: CGSize(width: 1024, height: 300))
       }),
  Spec(kind: "split-view", variant: "1366", source: "SwiftUI.NavigationSplitView",
       make: {
         hosted(NavigationSplitView { Color.red } detail: { Color.blue },
                size: CGSize(width: 1366, height: 300))
       }),
]

let newSpecs = listSpecs + listTableSpecs + listSectionSpecs + calendarSpecs + calendarMarkSpecs + dateSpecs + labelledDateSpecs + emptySpecs + alertSpecs + searchSpecs + tabSpecs + tabScreenSpecs + tableSpecs
  + navigationSpecs + toolbarSpecs + valueSpecs + fieldSpecs + boxSpecs + buttonPartSpecs + partSpecs + styleSpecs

let specs = (buttonSpecs + controlSpecs + spacingSpecs + newSpecs).map { spec in
  var spec = spec
  spec.probes = spec.ownProbes ?? probes(spec)
  return spec
}
