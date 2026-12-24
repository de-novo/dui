// What an application puts into a control, in the words of the model: a text, a plain block
// that stands for a picture, or another control. The comparison builds the same content.
import SwiftUI
import UIKit

/// A plain rectangle of this size, which takes the color a control gives its pictures.
func blockImage(_ width: CGFloat, _ height: CGFloat) -> UIImage {
  UIGraphicsImageRenderer(size: CGSize(width: width, height: height)).image { context in
    UIColor.black.setFill()
    context.fill(CGRect(x: 0, y: 0, width: width, height: height))
  }.withRenderingMode(.alwaysTemplate)
}

/// The same block as an entry of a slot.
func box(_ width: CGFloat, _ height: CGFloat) -> Facts { ["box": [Double(width), Double(height)]] }

/// A control inside another one, as an entry of a slot.
func inner(
  _ kind: String, variant: String? = nil, state: [String] = [], _ slots: [String: [Any]] = [:]
) -> Facts {
  var facts: Facts = ["kind": kind, "slots": slots]
  if let variant { facts["variant"] = variant }
  if !state.isEmpty { facts["state"] = state }
  return facts
}

/// The labels of a control as UIKit answers for them, from top to bottom: where each sits, its
/// text, its font, and its color in light and dark.
func textFacts(in view: UIView) -> [Facts] {
  labelViews(in: view)
    .filter { !$0.label.isHidden && $0.frame.width > 0 && isShown($0.label) }
    .sorted { ($0.frame.minY, $0.frame.minX) < ($1.frame.minY, $1.frame.minX) }
    .map { label, frame in
      ["frame": rect(frame), "text": label.text ?? "", "color": schemes(label.textColor),
       "font": ["pointSize": number(label.font.pointSize), "drawn": drawnWeight(of: label.font) ?? "unknown"]]
    }
}

/// Whether the views around a label that cut what they hold leave some of it.
private func isShown(_ label: UIView) -> Bool {
  sequence(first: label, next: \.superview).filter(\.clipsToBounds).allSatisfy { cutting in
    let left = label.convert(label.bounds, to: cutting).intersection(cutting.bounds)
    return cutting === label || (!left.isNull && left.width > 1 && left.height > 1)
  }
}

/// The view of a page, which knows how much of it the sidebar covers.
final class PageView: UIView {}

/// The texts and pictures of a control that holds the application's content, and the corners of
/// the material behind them.
func contentFacts(_ view: UIView) -> Facts {
  var facts: Facts = ["labels": textFacts(in: view), "pictures": pictureFrames(in: view).map(rect)]
  if let radius = labelViews(in: view).first.flatMap({ $0.label.superview?.layer.cornerRadius }), radius > 0 {
    facts["cornerRadius"] = number(radius)
  }
  if let material = firstView(UIVisualEffectView.self, in: view) { facts["cornerRadius"] = number(material.contentView.layer.cornerRadius) }
  if let page = firstView(PageView.self, in: view) { facts["covered"] = number(page.safeAreaInsets.left) }
  return facts
}

/// A color in light and in dark, in sRGB.
func schemes(_ color: UIColor) -> Facts {
  var values: Facts = [:]
  for (name, style) in [("light", UIUserInterfaceStyle.light), ("dark", .dark)] {
    let resolved = color.resolvedColor(with: UITraitCollection(userInterfaceStyle: style)).cgColor
    let space = CGColorSpace(name: CGColorSpace.sRGB)!
    guard let components = resolved.converted(to: space, intent: .relativeColorimetric, options: nil)?.components,
      components.count == 4
    else { continue }
    values[name] = hex(components.map { Int(($0 * 255).rounded()) })
  }
  return values
}

/// Where the pictures of a control sit in it, from top to bottom.
func pictureFrames(in view: UIView) -> [CGRect] {
  var found: [CGRect] = []
  func walk(_ one: UIView) {
    for child in one.subviews where !child.isHidden {
      if let picture = child as? UIImageView, picture.image != nil, picture.frame.width > 0 {
        found.append(picture.convert(picture.bounds, to: view))
      }
      walk(child)
    }
  }
  walk(view)
  return found.sorted { ($0.minY, $0.minX) < ($1.minY, $1.minX) }
}

/// The frame of the label that shows `text`.
func labelFrame(_ text: String, in view: UIView) -> CGRect? {
  labelViews(in: view).first { $0.label.text == text && !$0.label.isHidden }?.frame
}
