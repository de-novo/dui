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

let viewSetters: [String: Setter] = [
  "UIKit.UIView.frame": on(UIView.self) { $0.frame = try $1.rect() },
  "UIKit.UIView.backgroundColor": on(UIView.self) { $0.backgroundColor = try $1.color() },
  "UIKit.UIView.cornerConfiguration": on(UIView.self) { $0.cornerConfiguration = try corners(try $1.part("configuration.value")) },
  "UIKit.UILabel.numberOfLines": on(UILabel.self) { $0.numberOfLines = Int(try $1.number()) },
  "UIKit.UILabel.lineBreakMode": on(UILabel.self) {
    $0.lineBreakMode = try $1.text() == "byTruncatingMiddle" ? .byTruncatingMiddle : .byTruncatingTail
  },
  "UIKit.UILabel.allowsDefaultTighteningForTruncation": on(UILabel.self) { $0.allowsDefaultTighteningForTruncation = try $1.number() != 0 },
]
