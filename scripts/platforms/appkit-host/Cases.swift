// The standard AppKit controls the host draws.
import AppKit

func button(_ title: String, _ style: NSButton.BezelStyle) -> NSButton {
  let button = NSButton(title: title, target: nil, action: nil)
  button.bezelStyle = style
  return button
}

/// A disabled slider's knob lands at the start of the track in the offscreen picture, while
/// `knobRect` and the gap AppKit leaves in the track sit at the value.
let knob = "The knob of a disabled slider is drawn at the start of the track offscreen"

/// A scroller outside a scroll view draws nothing offscreen; AppKit shows it while content
/// scrolls.
let scrolling = "A scroller outside a scrolling scroll view draws nothing offscreen"

let pressable = [[], ["disabled"], ["pressed"]]
let checkable = [[], ["checked"], ["disabled"], ["checked", "disabled"], ["pressed"]]

/// The fixed date every date picker shows, 2 January 2026 09:41 UTC.
let fixedDate = Date(timeIntervalSince1970: 1_767_346_860)

func datePicker(_ style: NSDatePicker.Style) -> NSDatePicker {
  let picker = NSDatePicker()
  picker.datePickerStyle = style
  picker.locale = Locale(identifier: "en_US_POSIX")
  picker.timeZone = TimeZone(identifier: "UTC")
  picker.calendar = Calendar(identifier: .gregorian)
  picker.dateValue = fixedDate
  picker.datePickerElements = [.yearMonthDay]
  return picker
}

let buttonSpecs: [Spec] = [
  Spec(kind: "button", variant: nil, source: "NSButton(title:target:action:)", sizes: allSizes,
       states: pressable, make: { button("Button", .push) }),
  Spec(kind: "button", variant: "default", source: "NSButton.keyEquivalent \"\\r\"",
       sizes: allSizes, states: pressable,
       make: { let b = button("Button", .push); b.keyEquivalent = "\r"; return b }),
  Spec(kind: "button", variant: "flexible-push", source: "NSButton.BezelStyle.flexiblePush",
       sizes: allSizes, states: pressable, make: { button("Button", .flexiblePush) }),
  Spec(kind: "button", variant: "toolbar", source: "NSButton.BezelStyle.toolbar",
       sizes: allSizes, states: pressable, make: { button("Button", .toolbar) }),
  Spec(kind: "button", variant: "accessory-bar", source: "NSButton.BezelStyle.accessoryBar",
       sizes: allSizes, states: pressable, make: { button("Button", .accessoryBar) }),
  Spec(kind: "button", variant: "accessory-bar-action",
       source: "NSButton.BezelStyle.accessoryBarAction", sizes: allSizes, states: pressable,
       make: { button("Button", .accessoryBarAction) }),
  Spec(kind: "button", variant: "badge", source: "NSButton.BezelStyle.badge", sizes: allSizes,
       states: pressable, make: { button("Button", .badge) }),
  Spec(kind: "button", variant: "small-square", source: "NSButton.BezelStyle.smallSquare",
       sizes: allSizes, states: pressable, make: { button("Button", .smallSquare) }),
  Spec(kind: "button", variant: "glass", source: "NSButton.BezelStyle.glass", sizes: allSizes,
       states: pressable, limits: ["*": "Core Animation draws it, and the offscreen capture draws only what draw(_:) draws"], make: { button("Button", .glass) }),
  Spec(kind: "button", variant: "circular", source: "NSButton.BezelStyle.circular",
       sizes: allSizes, states: pressable, make: { button("", .circular) }),
  Spec(kind: "button", variant: "help", source: "NSButton.BezelStyle.helpButton",
       sizes: allSizes, states: pressable, make: { button("", .helpButton) }),
  Spec(kind: "button", variant: "push-disclosure", source: "NSButton.BezelStyle.pushDisclosure",
       sizes: allSizes, states: [[], ["expanded"], ["disabled"]],
       make: { let b = button("", .pushDisclosure); b.setButtonType(.onOff); return b }),
  Spec(kind: "button", variant: "borderless", source: "NSButton.isBordered false",
       sizes: allSizes, states: pressable,
       make: { let b = button("Button", .push); b.isBordered = false; return b }),
  Spec(kind: "toggle-button", variant: nil, source: "NSButton.ButtonType.pushOnPushOff",
       sizes: allSizes, states: [[], ["checked"], ["disabled"], ["checked", "disabled"]],
       make: { let b = button("Button", .push); b.setButtonType(.pushOnPushOff); return b }),
  Spec(kind: "expander", variant: nil, source: "NSButton.BezelStyle.disclosure",
       sizes: allSizes, states: [[], ["expanded"], ["disabled"]],
       make: { let b = button("", .disclosure); b.setButtonType(.onOff); return b }),
]

let choiceSpecs: [Spec] = [
  Spec(kind: "checkbox", variant: nil, source: "NSButton(checkboxWithTitle:target:action:)",
       sizes: allSizes, states: checkable + [["mixed"]],
       make: { NSButton(checkboxWithTitle: "Checkbox", target: nil, action: nil) }),
  Spec(kind: "radio-button", variant: nil, source: "NSButton(radioButtonWithTitle:target:action:)",
       sizes: allSizes, states: checkable,
       make: { NSButton(radioButtonWithTitle: "Radio", target: nil, action: nil) }),
  Spec(kind: "switch", variant: nil, source: "NSSwitch()", sizes: allSizes,
       states: [[], ["checked"], ["disabled"], ["checked", "disabled"]], make: { NSSwitch() }),
  Spec(kind: "segmented-control", variant: nil,
       source: "NSSegmentedControl(labels:trackingMode:target:action:)", sizes: allSizes,
       states: [[], ["disabled"]],
       make: {
         let control = NSSegmentedControl(
           labels: ["One", "Two", "Three"], trackingMode: .selectOne, target: nil, action: nil)
         control.selectedSegment = 0
         return control
       }),
]

let valueSpecs: [Spec] = [
  Spec(kind: "slider", variant: nil, source: "NSSlider(value:minValue:maxValue:target:action:)",
       sizes: allSizes, states: [[], ["disabled"]], width: 160, limits: ["disabled": knob],
       make: { NSSlider(value: 30, minValue: 0, maxValue: 100, target: nil, action: nil) }),
  Spec(kind: "slider", variant: "ticks", source: "NSSlider.numberOfTickMarks 5", sizes: allSizes,
       states: [[], ["disabled"]], width: 160, limits: ["disabled": knob],
       make: {
         let slider = NSSlider(value: 25, minValue: 0, maxValue: 100, target: nil, action: nil)
         slider.numberOfTickMarks = 5
         return slider
       }),
  Spec(kind: "stepper", variant: nil, source: "NSStepper()", sizes: allSizes,
       states: [[], ["disabled"]], make: { NSStepper() }),
  Spec(kind: "progress-bar", variant: nil, source: "NSProgressIndicator.Style.bar",
       sizes: allSizes, states: [[]], width: 160,
       make: {
         let bar = NSProgressIndicator()
         bar.style = .bar
         bar.isIndeterminate = false
         bar.doubleValue = 40
         return bar
       }),
  Spec(kind: "progress-ring", variant: nil, source: "NSProgressIndicator.Style.spinning",
       sizes: allSizes, states: [["indeterminate"]], limits: ["*": "Core Animation draws it, and the offscreen capture draws only what draw(_:) draws"],
       make: { let ring = NSProgressIndicator(); ring.style = .spinning; return ring }),
  Spec(kind: "progress-ring", variant: "determinate",
       source: "NSProgressIndicator.Style.spinning, isIndeterminate false", sizes: allSizes,
       states: [[]],
       make: {
         let ring = NSProgressIndicator()
         ring.style = .spinning
         ring.isIndeterminate = false
         ring.doubleValue = 40
         return ring
       }),
  Spec(kind: "gauge", variant: "continuous", source: "NSLevelIndicator.Style.continuousCapacity",
       states: [[]], width: 160,
       make: {
         let gauge = NSLevelIndicator()
         gauge.levelIndicatorStyle = .continuousCapacity
         gauge.maxValue = 10
         gauge.warningValue = 7
         gauge.criticalValue = 9
         gauge.doubleValue = 4
         return gauge
       }),
  Spec(kind: "gauge", variant: "discrete", source: "NSLevelIndicator.Style.discreteCapacity",
       states: [[]], width: 160,
       make: {
         let gauge = NSLevelIndicator()
         gauge.levelIndicatorStyle = .discreteCapacity
         gauge.maxValue = 10
         gauge.doubleValue = 4
         return gauge
       }),
  Spec(kind: "rating-bar", variant: nil, source: "NSLevelIndicator.Style.rating",
       states: [[]],
       make: {
         let gauge = NSLevelIndicator()
         gauge.levelIndicatorStyle = .rating
         gauge.maxValue = 5
         gauge.doubleValue = 3
         return gauge
       }),
]

let fieldSpecs: [Spec] = [
  Spec(kind: "text-field", variant: nil, source: "NSTextField(string:)", sizes: allSizes,
       states: [[], ["disabled"]], width: 160, make: { NSTextField(string: "Text") }),
  Spec(kind: "text-field", variant: "rounded", source: "NSTextField.BezelStyle.roundedBezel",
       sizes: allSizes, states: [[], ["disabled"]], width: 160,
       make: {
         let field = NSTextField(string: "Text")
         field.bezelStyle = .roundedBezel
         return field
       }),
  Spec(kind: "text-field", variant: "placeholder", source: "NSTextField.placeholderString",
       sizes: allSizes, states: [[]], width: 160,
       make: {
         let field = NSTextField(string: "")
         field.placeholderString = "Placeholder"
         return field
       }),
  Spec(kind: "text-label", variant: nil, source: "NSTextField(labelWithString:)",
       sizes: allSizes, states: [[], ["disabled"]],
       make: { NSTextField(labelWithString: "Label") }),
  Spec(kind: "password-field", variant: nil, source: "NSSecureTextField(string:)",
       sizes: allSizes, states: [[]], width: 160, make: { NSSecureTextField(string: "secret") }),
  Spec(kind: "search-field", variant: nil, source: "NSSearchField()", sizes: allSizes,
       states: [[], ["disabled"]], width: 160,
       make: { let field = NSSearchField(); field.placeholderString = "Search"; return field }),
  Spec(kind: "autocomplete-field", variant: nil, source: "NSComboBox()", sizes: allSizes,
       states: [[], ["disabled"]], width: 160,
       make: { let box = NSComboBox(); box.stringValue = "Option"; return box }),
  Spec(kind: "text-field", variant: "tokens", source: "NSTokenField()", sizes: allSizes,
       states: [[]], width: 160,
       make: { let field = NSTokenField(); field.objectValue = ["One", "Two"]; return field }),
  Spec(kind: "drop-down-list", variant: nil, source: "NSPopUpButton(frame:pullsDown: false)",
       sizes: allSizes, states: pressable,
       make: {
         let popup = NSPopUpButton(frame: .zero, pullsDown: false)
         popup.addItems(withTitles: ["Option", "Other"])
         return popup
       }),
  Spec(kind: "menu-button", variant: nil, source: "NSPopUpButton(frame:pullsDown: true)",
       sizes: allSizes, states: pressable,
       make: {
         let popup = NSPopUpButton(frame: .zero, pullsDown: true)
         popup.addItems(withTitles: ["Menu", "Other"])
         return popup
       }),
  Spec(kind: "split-button", variant: nil, source: "NSComboButton(title:menu:target:action:)",
       sizes: allSizes, states: [[], ["disabled"]],
       make: { NSComboButton(title: "Button", menu: NSMenu(), target: nil, action: nil) }),
  Spec(kind: "date-picker", variant: nil, source: "NSDatePicker.Style.textFieldAndStepper",
       sizes: allSizes, states: [[], ["disabled"]],
       make: { datePicker(.textFieldAndStepper) }),
  Spec(kind: "calendar", variant: nil, source: "NSDatePicker.Style.clockAndCalendar",
       states: [[]], make: { datePicker(.clockAndCalendar) }),
  Spec(kind: "color-button", variant: nil, source: "NSColorWell.Style.default",
       sizes: allSizes, states: [[], ["disabled"]],
       make: { let well = NSColorWell(style: .default); well.color = .systemRed; return well }),
  Spec(kind: "color-button", variant: "minimal", source: "NSColorWell.Style.minimal",
       sizes: allSizes, states: [[]],
       make: { let well = NSColorWell(style: .minimal); well.color = .systemRed; return well }),
  Spec(kind: "color-button", variant: "expanded", source: "NSColorWell.Style.expanded",
       sizes: allSizes, states: [[]],
       make: { let well = NSColorWell(style: .expanded); well.color = .systemRed; return well }),
]

let containerSpecs: [Spec] = [
  Spec(kind: "group-box", variant: nil, source: "NSBox.BoxType.primary", states: [[]],
       make: {
         let box = NSBox(frame: NSRect(x: 0, y: 0, width: 160, height: 80))
         box.title = "Title"
         return box
       }),
  Spec(kind: "divider", variant: nil, source: "NSBox.BoxType.separator", states: [[]],
       make: {
         let box = NSBox(frame: NSRect(x: 0, y: 0, width: 160, height: 5))
         box.boxType = .separator
         return box
       }),
  Spec(kind: "tab-strip", variant: nil, source: "NSTabView()", states: [[]],
       make: {
         let tabs = NSTabView(frame: NSRect(x: 0, y: 0, width: 240, height: 100))
         for label in ["One", "Two"] {
           let item = NSTabViewItem(identifier: label)
           item.label = label
           tabs.addTabViewItem(item)
         }
         return tabs
       }),
  Spec(kind: "scrollbar", variant: "legacy", source: "NSScroller.Style.legacy", states: [[]],
       limits: ["*": scrolling], make: { scroller(.legacy) }),
  Spec(kind: "scrollbar", variant: "overlay", source: "NSScroller.Style.overlay", states: [[]],
       limits: ["*": scrolling], make: { scroller(.overlay) }),
  Spec(kind: "list-row", variant: nil, source: "NSTableRowView", states: [[], ["selected"]],
       make: { row(.regular) }),
]

func scroller(_ style: NSScroller.Style) -> NSScroller {
  let width = NSScroller.scrollerWidth(for: .regular, scrollerStyle: style)
  let scroller = NSScroller(frame: NSRect(x: 0, y: 0, width: width, height: 120))
  scroller.scrollerStyle = style
  scroller.knobProportion = 0.3
  scroller.doubleValue = 0.2
  scroller.isEnabled = true
  return scroller
}

func row(_ style: NSTableView.SelectionHighlightStyle) -> NSTableRowView {
  let row = NSTableRowView(frame: NSRect(x: 0, y: 0, width: 200, height: 24))
  row.selectionHighlightStyle = style
  let label = NSTextField(labelWithString: "Row")
  label.sizeToFit()
  label.setFrameOrigin(NSPoint(x: 8, y: (24 - label.frame.height) / 2))
  row.addSubview(label)
  return row
}

let specs = (buttonSpecs + choiceSpecs + valueSpecs + fieldSpecs + containerSpecs + alertSpecs + barSpecs).map { spec in
  var spec = spec
  if spec.stage == nil { spec.probes = probes(for: spec.kind) }
  return spec
}
