// Sets the inputs of UIKit views.
import UIKit

private func on<View: UIView>(_ type: View.Type, _ set: @escaping (View, Given) throws -> Void) -> Setter {
  { object, value in
    guard let view = object as? View else { throw HostError("\(object) is no \(type)") }
    try set(view, Given(value))
  }
}

/// The corners of a view as the calls that make them: one radius for every corner.
private func corners(_ given: Given) throws -> UICornerConfiguration {
  let radius = try given.part("args.radius.value")
  let call = try radius.part("api").text()
  switch call {
  case "UIKit.UICornerRadius.fixed(_:)":
    return .corners(radius: .fixed(Double(try radius.part("args.radius").number())))
  case "UIKit.UICornerRadius.containerConcentric(minimum:)":
    return .corners(radius: .containerConcentric(minimum: try radius.part("args.minimum").number()))
  default: throw HostError("no corner radius \(call)")
  }
}

private func axis(_ given: Given) throws -> NSLayoutConstraint.Axis { try given.part("axis").text() == "vertical" ? .vertical : .horizontal }

private func maskPart(_ name: Any) throws -> UIView.AutoresizingMask {
  let parts: [String: UIView.AutoresizingMask] = [
    "flexibleWidth": .flexibleWidth, "flexibleHeight": .flexibleHeight, "flexibleLeftMargin": .flexibleLeftMargin,
    "flexibleRightMargin": .flexibleRightMargin, "flexibleTopMargin": .flexibleTopMargin, "flexibleBottomMargin": .flexibleBottomMargin,
  ]
  guard let part = parts[try Given(name).text()] else { throw HostError("no part \(name) of a mask") }
  return part
}

let viewSetters: [String: Setter] = [
  "UIKit.UIView.frame": on(UIView.self) { $0.frame = try $1.rect() },
  "UIKit.UIView.autoresizingMask": on(UIView.self) { $0.autoresizingMask = UIView.AutoresizingMask(try $1.list().map(maskPart)) },
  "UIKit.UIView.backgroundColor": on(UIView.self) { $0.backgroundColor = try $1.color() },
  "UIKit.UIView.cornerConfiguration": on(UIView.self) { $0.cornerConfiguration = try corners(try $1.part("configuration.value")) },
  "UIKit.UIView.setContentHuggingPriority(_:for:)": on(UIView.self) { $0.setContentHuggingPriority(try priorityOf(try $1.part("priority")), for: try axis($1)) },
  "UIKit.UIView.setContentCompressionResistancePriority(_:for:)": on(UIView.self) {
    $0.setContentCompressionResistancePriority(try priorityOf(try $1.part("priority")), for: try axis($1))
  },
  "UIKit.UISlider.maximumTrackTintColor": on(UISlider.self) { $0.maximumTrackTintColor = try $1.color() },
  "UIKit.UISlider.thumbTintColor": on(UISlider.self) { $0.thumbTintColor = try $1.color() },
  "UIKit.UISlider.TrackConfiguration.ticks": on(UISlider.self) {
    $0.trackConfiguration = .init(allowsTickValuesOnly: false, neutralValue: 0, ticks: try $1.list().map { .init(position: Float(try Given($0).number())) })
  },
  "UIKit.UISlider.TrackConfiguration.init(allowsTickValuesOnly:neutralValue:enabledRange:numberOfTicks:)": on(UISlider.self) {
    $0.trackConfiguration = .init(allowsTickValuesOnly: false, neutralValue: 0, numberOfTicks: Int(try $1.part("numberOfTicks").number()))
  },
  "UIKit.UISwitch.thumbTintColor": on(UISwitch.self) { $0.thumbTintColor = try $1.color() },
  "UIKit.UIProgressView.trackTintColor": on(UIProgressView.self) { $0.trackTintColor = try $1.color() },
  "UIKit.UILabel.numberOfLines": on(UILabel.self) { $0.numberOfLines = Int(try $1.number()) },
  "UIKit.UILabel.lineBreakMode": on(UILabel.self) { $0.lineBreakMode = try named(lineBreaks, $1) },
  "UIKit.UILabel.textAlignment": on(UILabel.self) { $0.textAlignment = try named(alignments, $1) },
  "UIKit.UILabel.adjustsFontSizeToFitWidth": on(UILabel.self) { $0.adjustsFontSizeToFitWidth = try $1.number() != 0 },
  "UIKit.UILabel.minimumScaleFactor": on(UILabel.self) { $0.minimumScaleFactor = try $1.number() },
  "UIKit.UILabel.allowsDefaultTighteningForTruncation": on(UILabel.self) { $0.allowsDefaultTighteningForTruncation = try $1.number() != 0 },
]
