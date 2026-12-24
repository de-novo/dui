// What UIKit answers about one view through public API, in points.
import UIKit

func size(_ size: CGSize) -> Facts { ["width": number(size.width), "height": number(size.height)] }

func rect(_ rect: CGRect) -> Facts {
  ["x": number(rect.minX), "y": number(rect.minY), "width": number(rect.width),
   "height": number(rect.height)]
}

func geometry(_ view: UIView) -> Facts {
  let intrinsic = view.intrinsicContentSize
  let insets = view.alignmentRectInsets
  return [
    "frame": size(view.frame.size),
    "intrinsicContentSize": [
      "width": intrinsic.width == UIView.noIntrinsicMetric ? nil : number(intrinsic.width),
      "height": intrinsic.height == UIView.noIntrinsicMetric ? nil : number(intrinsic.height),
    ].compactMapValues { $0 },
    "alignmentRectInsets": ["top": number(insets.top), "left": number(insets.left),
                            "bottom": number(insets.bottom), "right": number(insets.right)],
  ]
}

func describe(_ font: UIFont) -> Facts {
  let traits = font.fontDescriptor.object(forKey: .traits) as? [UIFontDescriptor.TraitKey: Any]
  return ["family": font.familyName, "pointSize": number(font.pointSize),
          "weight": number((traits?[.weight] as? CGFloat) ?? 0),
          "ascender": number(font.ascender), "descender": number(font.descender),
          "capHeight": number(font.capHeight), "lineHeight": number(font.lineHeight)]
}

/// Parts UIKit publishes: a button's configuration, a slider's track and thumb.
func parts(_ view: UIView) -> Facts {
  switch view {
  case let button as UIButton:
    guard let configuration = button.configuration else { return plainButtonFacts(button) }
    let insets = configuration.contentInsets
    var facts: Facts = [
      "contentInsets": ["top": number(insets.top), "leading": number(insets.leading),
                        "bottom": number(insets.bottom), "trailing": number(insets.trailing)],
      "cornerRadius": number(configuration.background.cornerRadius),
      "cornerStyle": "\(configuration.cornerStyle)",
    ]
    if let label = button.titleLabel {
      facts["titleFrame"] = rect(label.frame)
      facts["font"] = describe(label.font)
    }
    return facts
  case let slider as UISlider:
    let track = slider.trackRect(forBounds: slider.bounds)
    return ["trackRect": rect(track),
            "thumbRect": rect(slider.thumbRect(forBounds: slider.bounds, trackRect: track, value: slider.value))]
  case let field as UITextField:
    let facts: Facts = ["textRect": rect(field.textRect(forBounds: field.bounds)), "font": field.font.map(describe) ?? [:]]
    guard field.isSecureTextEntry, let bullet = bulletGlyph() else { return facts }
    return facts.merging(["bullet": bullet]) { $1 }
  case let bar as UISearchBar:
    let field = bar.searchTextField
    var facts: Facts = ["fieldFrame": rect(field.convert(field.bounds, to: bar))]
    if let scopes = firstView(UISegmentedControl.self, in: bar), bar.showsScopeBar {
      facts["scopesFrame"] = rect(scopes.convert(scopes.bounds, to: bar))
    }
    return facts
  case let bar as UITabBar:
    return ["platter": platterFrame(bar).map(rect) ?? [:]]
  case is UINavigationBar, is UIToolbar:
    return ["glass": glassFrames(in: view).map(rect)]
  case is UIDatePicker, is UIPickerView:
    let wheels = wheelFacts(view)
    return wheels.isEmpty ? [:] : ["wheels": wheels]
  case let ring as UIActivityIndicatorView:
    return ["color": schemes(ring.color)]
  case let control as UISegmentedControl:
    return ["labels": labels(in: control)]
  case let area as UITextView:
    return textAreaFacts(area)
  case let cell as UICollectionViewListCell:
    return listCellFacts(cell)
  case let room as LoadingRoom:
    return ["ring": loadingFacts(room)]
  case let page as FlashingScrollView:
    return ["indicators": indicatorFacts(page)]
  case let list as HostedList:
    return ["places": list.places.mapValues { $0.map(rect) }]
  default:
    return firstView(UITextView.self, in: view).map(textAreaFacts) ?? [:]
  }
}

/// The first view of a type inside a view.
func firstView<T: UIView>(_ type: T.Type, in view: UIView) -> T? {
  for child in view.subviews {
    if let found = child as? T ?? firstView(type, in: child) { return found }
  }
  return nil
}

/// The labels with text inside a view, left to right, with their frames in the view.
func labelViews(in view: UIView) -> [(label: UILabel, frame: CGRect)] {
  var found: [UILabel] = []
  func walk(_ one: UIView) {
    for child in one.subviews {
      if let label = child as? UILabel, !(label.text ?? "").isEmpty { found.append(label) }
      walk(child)
    }
  }
  walk(view)
  return found
    .map { (label: $0, frame: $0.convert($0.bounds, to: view)) }
    .sorted { $0.frame.minX < $1.frame.minX }
}

/// The labels inside a view, left to right: where each sits in the view, its text and font.
func labels(in view: UIView) -> [Facts] {
  labelViews(in: view).map {
    ["frame": rect($0.frame), "text": $0.label.text ?? "", "font": describe($0.label.font)]
  }
}

let colorNames: [(String, UIColor)] = [
  ("systemBlue", .systemBlue), ("tintColor", .tintColor), ("label", .label),
  ("secondaryLabel", .secondaryLabel), ("tertiaryLabel", .tertiaryLabel),
  ("placeholderText", .placeholderText), ("separator", .separator),
  ("systemBackground", .systemBackground),
  ("secondarySystemBackground", .secondarySystemBackground), ("systemFill", .systemFill),
  ("secondarySystemFill", .secondarySystemFill), ("tertiarySystemFill", .tertiarySystemFill),
  ("quaternarySystemFill", .quaternarySystemFill), ("systemGray", .systemGray),
  ("systemRed", .systemRed), ("systemGreen", .systemGreen), ("systemGray2", .systemGray2),
  ("systemGray3", .systemGray3), ("systemGray4", .systemGray4), ("systemGray5", .systemGray5),
  ("systemGray6", .systemGray6), ("quaternaryLabel", .quaternaryLabel), ("opaqueSeparator", .opaqueSeparator),
  ("tertiarySystemBackground", .tertiarySystemBackground), ("systemGroupedBackground", .systemGroupedBackground),
  ("secondarySystemGroupedBackground", .secondarySystemGroupedBackground),
]

func colors() -> Facts {
  Dictionary(uniqueKeysWithValues: colorNames.map { ($0.0, schemes($0.1)) })
}

/// The texts the control shows, as its public properties hold them.
func texts(_ view: UIView) -> Facts {
  switch view {
  case let button as UIButton:
    return button.configuration?.title.map { ["title": $0] } ?? [:]
  case let field as UITextField:
    var texts: Facts = [:]
    if let text = field.text, !text.isEmpty { texts["string"] = text }
    if let placeholder = field.placeholder, !placeholder.isEmpty { texts["placeholder"] = placeholder }
    return texts
  case let bar as UISearchBar:
    return texts(bar.searchTextField)
  case let segments as UISegmentedControl:
    return ["segments": (0..<segments.numberOfSegments).map { segments.titleForSegment(at: $0) ?? "" }]
  default:
    return [:]
  }
}

/// The value and range of a control that shows a number.
func numbers(_ view: UIView) -> Facts {
  switch view {
  case let slider as UISlider:
    return ["value": Double(slider.value), "minimum": Double(slider.minimumValue),
            "maximum": Double(slider.maximumValue)]
  case let bar as UIProgressView:
    return ["value": Double(bar.progress), "minimum": 0, "maximum": 1]
  case let stepper as UIStepper:
    return ["value": stepper.value, "minimum": stepper.minimumValue, "maximum": stepper.maximumValue]
  case let control as UISegmentedControl:
    return ["index": Double(control.selectedSegmentIndex)]
  default:
    return [:]
  }
}
