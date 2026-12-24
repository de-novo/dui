// Sets the inputs of an image view: how large a pixel of its picture is, and which color a
// picture takes that is drawn as a template.
import UIKit

/// The values of one picture, which a `UIImage` takes when it is made.
final class ImageValues: NSObject {
  var scale: CGFloat = 1
  var mode = UIImage.RenderingMode.automatic
  var tint: UIColor?
  var insets = UIEdgeInsets.zero

  func image(_ name: String) throws -> UIImage {
    guard let data = try pictureNamed(name).pngData(), let image = UIImage(data: data, scale: scale) else { throw HostError("no picture \(name)") }
    let drawn = image.withRenderingMode(mode).withAlignmentRectInsets(insets)
    return tint.map { drawn.withTintColor($0) } ?? drawn
  }
}

private func on(_ set: @escaping (ImageValues, Given) throws -> Void) -> (ImageValues, Any) throws -> Void {
  { try set($0, Given($1)) }
}

private let pictureSetters: [String: (ImageValues, Any) throws -> Void] = [
  "UIKit.UIImage.scale": on { $0.scale = try $1.number() },
  "UIKit.UIImage.renderingMode": on { $0.mode = try $1.text() == "alwaysTemplate" ? .alwaysTemplate : .alwaysOriginal },
  "UIKit.UIImage.withAlignmentRectInsets(_:)": on { $0.insets = try $1.insets() },
  "UIKit.UIImage.withTintColor(_:)": on { $0.tint = try $1.color() },
]

func imageView(_ node: Node, _ picture: String) throws -> UIView {
  let values = ImageValues()
  for fact in node.facts { try pictureSetters[fact.input]?(values, fact.value) }
  let view = UIImageView(image: try values.image(picture))
  for fact in node.facts where pictureSetters[fact.input] == nil {
    if fact.input == "UIKit.UIImageView.tintColor" { view.tintColor = try Given(fact.value).color() } else { try set([fact], on: view) }
  }
  return view
}
