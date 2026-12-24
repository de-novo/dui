// The frames that an image view of AppKit draws around its picture.
import AppKit

private let frames: [(NSImageView.FrameStyle, String?)] = [(.none, nil), (.photo, "photo"), (.grayBezel, "gray-bezel"), (.groove, "groove"), (.button, "button")]
private let side: CGFloat = 40

private func framed(_ style: NSImageView.FrameStyle, _ image: CGFloat) -> NSView {
  let view = NSImageView(frame: NSRect(x: 0, y: 0, width: side, height: side))
  view.image = blockImage(image)
  view.imageFrameStyle = style
  return view
}

/// The frame from its edge inwards, in the middle of its sides and at a corner, and the picture.
private func probes(_ view: NSView) -> [String: Probe] {
  var probes: [String: Probe] = ["picture": .extent(side / 2, side / 2), "fill": .color(8, 8), "rim": .color(0.75, side / 2), "corner": .fill(NSRect(x: 0, y: 0, width: 8, height: 8), background: (-4, -4))]
  for at in 0..<6 {
    let place = CGFloat(at) + 0.25
    probes["top\(at)"] = .color(side / 2, place)
    probes["left\(at)"] = .color(place, side / 2)
    probes["bottom\(at)"] = .color(side / 2, side - place)
    probes["right\(at)"] = .color(side - place, side / 2)
  }
  return probes
}

let imageFrameSpecs: [Spec] = frames.flatMap { style, name in
  [16, 60].map { image in
    Spec(
      kind: "image-view", variant: name, source: "NSImageView.FrameStyle", states: [[], ["disabled"]], part: image > side ? "large" : nil, probes: probes,
      given: ["icon": [block(image, image)]], stage: { stagedLayers(framed(style, image), in: $0) }, make: { NSView() })
  }
}
