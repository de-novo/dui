// The standard AppKit controls the host draws.
import AppKit

func button(_ title: String, _ style: NSButton.BezelStyle) -> NSButton {
  let button = NSButton(title: title, target: nil, action: nil)
  button.bezelStyle = style
  return button
}

/// Offscreen nothing scrolls, so an overlay scroller shows its track alone.
let scrolling = "AppKit shows the knob of an overlay scroller only while its content scrolls"

/// A stepper from 0 to 5 that stops at its limits.
private func bounded(at value: Double) -> NSStepper {
  let stepper = NSStepper()
  stepper.maxValue = 5
  stepper.valueWraps = false
  stepper.doubleValue = value
  return stepper
}

let pressable = [[], ["disabled"], ["pressed"]]
let checkable = [[], ["checked"], ["disabled"], ["checked", "disabled"], ["pressed"]]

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
       states: pressable, make: { button("Button", .glass) }),
  Spec(kind: "button", variant: "glass", source: "NSButton.BezelStyle.glass", sizes: [.regular], part: "wide",
       width: 200, make: { button("Button", .glass) }),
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
]

/// A slider whose bar fills from a value of its own, not from the start.
private func neutralSlider(_ neutral: Double, value: Double, part: String, sizes: [NSControl.ControlSize] = [.regular], states: [[String]] = [[]]) -> Spec {
  Spec(kind: "slider", variant: nil, source: "NSSlider.neutralValue", sizes: sizes, states: states, part: part, width: 160, counts: ["neutral": neutral]) {
    let slider = NSSlider(value: value, minValue: 0, maxValue: 100, target: nil, action: nil)
    slider.neutralValue = neutral
    return slider
  }
}

let valueSpecs: [Spec] = [
  Spec(kind: "slider", variant: nil, source: "NSSlider(value:minValue:maxValue:target:action:)",
       sizes: allSizes, states: [[], ["disabled"]], width: 160,
       make: { NSSlider(value: 30, minValue: 0, maxValue: 100, target: nil, action: nil) }),
  Spec(kind: "slider", variant: "ticks", source: "NSSlider.numberOfTickMarks 5", sizes: allSizes,
       states: [[], ["disabled"]], width: 160,
       make: {
         let slider = NSSlider(value: 25, minValue: 0, maxValue: 100, target: nil, action: nil)
         slider.numberOfTickMarks = 5
         return slider
       }),
  neutralSlider(50, value: 80, part: "neutral", sizes: allSizes, states: [[], ["disabled"]]), neutralSlider(50, value: 20, part: "neutral-before", sizes: allSizes),
  neutralSlider(0, value: 60, part: "neutral-start"), neutralSlider(100, value: 40, part: "neutral-end"), neutralSlider(50, value: 50, part: "neutral-at"),
  Spec(kind: "stepper", variant: nil, source: "NSStepper()", sizes: allSizes,
       states: [[], ["disabled"]], make: { NSStepper() }),
  Spec(kind: "stepper", variant: nil, source: "NSStepper.maxValue", sizes: allSizes, states: [[]], part: "maximum",
       make: { bounded(at: 5) }),
  Spec(kind: "stepper", variant: nil, source: "NSStepper.minValue", sizes: allSizes, states: [[]], part: "minimum",
       make: { bounded(at: 0) }),
  Spec(kind: "stepper", variant: nil, source: "NSStepper.valueWraps", sizes: [.regular], states: [[], ["disabled"]],
       part: "between", make: { bounded(at: 3) }),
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
       sizes: allSizes, states: [["indeterminate"]], limits: ["*": "It turns, and a picture shows one moment"],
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
       make: { scroller(.legacy) }),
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

/// Controls with a mark at their end, wider than their content: the mark stays at the end.
private let wideSpecs = fieldSpecs.filter { $0.variant == nil && ["autocomplete-field", "drop-down-list", "menu-button"].contains($0.kind) }.map { spec in
  var wide = spec
  (wide.part, wide.width, wide.sizes, wide.states) = ("wide", 220, [.small, .regular], [[]])
  return wide
}

let specs = (buttonSpecs + pictureSpecs + choiceSpecs + segmentSpecs + comboSpecs + pathSpecs + valueSpecs + levelSpecs + fieldSpecs + containerSpecs + dateSpecs + tableSpecs + listSpecs + splitSpecs + tabSpecs + windowTabSpecs + tabSidebarSpecs + findSpecs + sheetSpecs + browserSpecs + ruleSpecs + scrubberSpecs + rulerSpecs + touchBarSpecs + statusSpecs + colorSpecs + colorPanelSpecs + fontPanelSpecs + drawerSpecs + formSpecs + wideSpecs + alertSpecs + barSpecs).map { spec in
  var spec = spec
  if spec.stage == nil { spec.probes = probes(for: spec.kind) }
  return spec
}
