// Sets the effect of a UIVisualEffectView: a blurred material, glass, or the vibrancy of what
// is inside a material.
import UIKit

private let materials: [String: UIBlurEffect.Style] = [
  "systemUltraThinMaterial": .systemUltraThinMaterial, "systemThinMaterial": .systemThinMaterial, "systemMaterial": .systemMaterial,
  "systemThickMaterial": .systemThickMaterial, "systemChromeMaterial": .systemChromeMaterial,
  "systemMaterialDark": .systemMaterialDark, "systemMaterialLight": .systemMaterialLight,
]
private let vibrancies: [String: UIVibrancyEffectStyle] = [
  "label": .label, "secondaryLabel": .secondaryLabel, "tertiaryLabel": .tertiaryLabel, "quaternaryLabel": .quaternaryLabel,
  "fill": .fill, "secondaryFill": .secondaryFill, "tertiaryFill": .tertiaryFill, "separator": .separator,
]

private func named<Value>(_ given: Given, _ values: [String: Value]) throws -> Value {
  guard let value = values[try given.text()] else { throw HostError("no effect \(given.value)") }
  return value
}

private func effect(_ given: Given) throws -> UIVisualEffect {
  if let vibrancy = given.maybe("vibrancyEffect.style") {
    let around = UIBlurEffect(style: try named(try given.part("vibrancyEffect.effect.style"), materials))
    return UIVibrancyEffect(blurEffect: around, style: try named(vibrancy, vibrancies))
  }
  if let blur = given.maybe("blurEffect.style") { return UIBlurEffect(style: try named(blur, materials)) }
  let glass = UIGlassEffect(style: try given.part("glassEffect.style").text() == "clear" ? .clear : .regular)
  if let tint = given.maybe("glassEffect.tintColor") { glass.tintColor = try tint.color() }
  return glass
}

let materialSetters: [String: Setter] = [
  "UIKit.UIVisualEffectView.effect": { object, value in
    guard let view = object as? UIVisualEffectView else { throw HostError("\(object) is no effect view") }
    view.effect = try effect(Given(value))
  },
]
