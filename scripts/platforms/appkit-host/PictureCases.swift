// The push buttons the host draws with a picture, before the title or alone.
import AppKit

private struct PictureCase {
  var name: String
  var variant: String? = nil
  var title = "Button"
  /// The side of the picture.
  var side: CGFloat = 14
  var width: CGFloat? = nil
  var sizes: [NSControl.ControlSize] = [.regular]
  var states: [[String]] = [[]]
}

private func button(_ one: PictureCase) -> NSButton {
  let image = blockImage(one.side)
  let button =
    one.title.isEmpty
    ? NSButton(image: image, target: nil, action: nil) : NSButton(title: one.title, image: image, target: nil, action: nil)
  if one.title.isEmpty { button.title = "" }
  button.bezelStyle = .push
  if one.variant == "default" { button.keyEquivalent = "\r" }
  return button
}

private let pictureCases: [PictureCase] = [
  PictureCase(name: "picture", sizes: allSizes, states: [[], ["pressed"]]),
  PictureCase(name: "picture", variant: "default"),
  PictureCase(name: "picture-small", side: 8), PictureCase(name: "picture-wide", width: 160),
  PictureCase(name: "picture-alone", title: "", sizes: allSizes),
  PictureCase(name: "picture-alone-wide", title: "", width: 120),
]

let pictureSpecs: [Spec] = pictureCases.map { one in
  Spec(
    kind: "button", variant: one.variant, source: "NSButton(title:image:target:action:)", sizes: one.sizes,
    states: one.states, part: one.name, width: one.width, given: ["icon": [block(one.side, one.side)]], make: { button(one) })
}
