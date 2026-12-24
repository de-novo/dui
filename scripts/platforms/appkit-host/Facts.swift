// What AppKit answers about one control through public API, in points.
import AppKit

typealias Facts = [String: Any]

/// A number with at most four decimals, so the file stays stable across runs.
func number(_ value: CGFloat) -> Double { (Double(value) * 10_000).rounded() / 10_000 }

func hex(_ bytes: [Int]) -> String {
  let text = bytes.prefix(bytes[3] == 255 ? 3 : 4).map { String(format: "%02x", $0) }.joined()
  return "#" + text
}

func size(_ size: NSSize) -> Facts { ["width": number(size.width), "height": number(size.height)] }

func rect(_ rect: NSRect) -> Facts {
  ["x": number(rect.minX), "y": number(rect.minY), "width": number(rect.width),
   "height": number(rect.height)]
}

func insets(_ insets: NSEdgeInsets) -> Facts {
  ["top": number(insets.top), "left": number(insets.left), "bottom": number(insets.bottom),
   "right": number(insets.right)]
}

/// The view's size and the places AppKit lines it up by. Rects are in the view's own
/// coordinates with y down when the view is flipped, as `isFlipped` says.
func geometry(_ view: NSView) -> Facts {
  var facts: Facts = [
    "frame": size(view.frame.size),
    "fittingSize": size(view.fittingSize),
    "alignmentRectInsets": insets(view.alignmentRectInsets),
    "firstBaselineOffsetFromTop": number(view.firstBaselineOffsetFromTop),
    "lastBaselineOffsetFromBottom": number(view.lastBaselineOffsetFromBottom),
    "baselineOffsetFromBottom": number(view.baselineOffsetFromBottom),
    "isFlipped": view.isFlipped,
  ]
  let intrinsic = view.intrinsicContentSize
  facts["intrinsicContentSize"] = [
    "width": intrinsic.width == NSView.noIntrinsicMetric ? nil : number(intrinsic.width),
    "height": intrinsic.height == NSView.noIntrinsicMetric ? nil : number(intrinsic.height),
  ].compactMapValues { $0 }
  return facts
}

/// The rects the cell draws into, and its font.
func cell(_ control: NSControl) -> Facts {
  guard let cell = control.cell else { return [:] }
  let bounds = control.bounds
  var facts: Facts = [
    "cellSize": size(cell.cellSize),
    "drawingRect": rect(cell.drawingRect(forBounds: bounds)),
    "titleRect": rect(cell.titleRect(forBounds: bounds)),
    "imageRect": rect(cell.imageRect(forBounds: bounds)),
    "controlSize": controlSizeName(control.controlSize),
  ]
  if let font = control.font { facts["font"] = describe(font) }
  return facts
}

func controlSizeName(_ size: NSControl.ControlSize) -> String {
  switch size {
  case .mini: "mini"
  case .small: "small"
  case .regular: "regular"
  case .large: "large"
  case .extraLarge: "extraLarge"
  @unknown default: "unknown"
  }
}

/// The font as the model names it: family, size and weight on the CSS scale.
func describe(_ font: NSFont) -> Facts {
  let traits = font.fontDescriptor.object(forKey: .traits) as? [NSFontDescriptor.TraitKey: Any]
  let weight = (traits?[.weight] as? CGFloat) ?? 0
  return [
    "family": font.familyName ?? font.fontName,
    "pointSize": number(font.pointSize),
    "weight": cssWeight(weight),
    "ascender": number(font.ascender),
    "descender": number(font.descender),
    "capHeight": number(font.capHeight),
    "xHeight": number(font.xHeight),
    "leading": number(font.leading),
  ]
}

/// AppKit's weight trait (-1…1) to the CSS weight it is published as.
func cssWeight(_ trait: CGFloat) -> Int {
  let scale: [(CGFloat, Int)] = [
    (NSFont.Weight.ultraLight.rawValue, 100), (NSFont.Weight.thin.rawValue, 200),
    (NSFont.Weight.light.rawValue, 300), (NSFont.Weight.regular.rawValue, 400),
    (NSFont.Weight.medium.rawValue, 500), (NSFont.Weight.semibold.rawValue, 600),
    (NSFont.Weight.bold.rawValue, 700), (NSFont.Weight.heavy.rawValue, 800),
    (NSFont.Weight.black.rawValue, 900),
  ]
  return scale.min { abs($0.0 - trait) < abs($1.0 - trait) }!.1
}

/// The texts the control shows, as its public properties hold them, so that a drawing of the
/// same control can show the same words.
func texts(_ view: NSView) -> Facts {
  var texts: Facts = [:]
  if let popUp = view as? NSPopUpButton {
    // A pull-down button shows its first item as its title.
    let title = popUp.pullsDown ? popUp.itemTitle(at: 0) : popUp.titleOfSelectedItem
    if let title, !title.isEmpty { texts["title"] = title }
  } else if let button = view as? NSButton, !button.title.isEmpty {
    texts["title"] = button.title
  }
  if let field = view as? NSTextField {
    // The words of a token field are its tokens.
    if !field.stringValue.isEmpty, !(field is NSTokenField) { texts["string"] = field.stringValue }
    if let placeholder = field.placeholderString, !placeholder.isEmpty {
      texts["placeholder"] = placeholder
    }
  }
  if let box = view as? NSBox, box.boxType != .separator, box.titlePosition != .noTitle,
    !box.title.isEmpty
  {
    texts["title"] = box.title
  }
  // A view that is no control, such as a table row, shows the labels inside it; the title of
  // a box is its own.
  if !(view is NSControl), !(view is NSBox) {
    let labels = view.subviews.compactMap { ($0 as? NSTextField)?.stringValue }
    if !labels.isEmpty { texts["content"] = labels }
  }
  return texts
}

/// The value and range of a control that shows a number.
func numbers(_ view: NSView) -> Facts {
  if let slider = view as? NSSlider {
    var facts: Facts = ["value": slider.doubleValue, "minimum": slider.minValue, "maximum": slider.maxValue]
    if slider.numberOfTickMarks > 0 { facts["tickMarks"] = slider.numberOfTickMarks }
    return facts
  }
  if let progress = view as? NSProgressIndicator {
    return ["value": progress.doubleValue, "minimum": progress.minValue, "maximum": progress.maxValue]
  }
  if let level = view as? NSLevelIndicator {
    var facts: Facts = ["value": level.doubleValue, "minimum": level.minValue, "maximum": level.maxValue]
    if level.warningValue != 0 { facts["warning"] = level.warningValue }
    if level.criticalValue != 0 { facts["critical"] = level.criticalValue }
    return facts
  }
  if let stepper = view as? NSStepper {
    var facts: Facts = ["value": stepper.doubleValue, "minimum": stepper.minValue, "maximum": stepper.maxValue]
    if !stepper.valueWraps { facts["bounded"] = 1 }
    return facts
  }
  return [:]
}
