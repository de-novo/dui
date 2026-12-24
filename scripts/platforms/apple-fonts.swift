// Prints which font UIKit makes of symbolic traits, of descriptor attributes and of a size that
// follows the text size setting, as JSON. `scripts/platforms/apple-fonts.mjs` runs it in the iOS
// simulator runtime without booting a device. It is opt-in: no check or default path runs it.
import CoreText
import UIKit

typealias Facts = [String: Any]
typealias Traits = UIFontDescriptor.SymbolicTraits
typealias Attribute = UIFontDescriptor.AttributeName
typealias Trait = UIFontDescriptor.TraitKey

let weights: [(String, UIFont.Weight)] = [
  ("ultraLight", .ultraLight), ("thin", .thin), ("light", .light), ("regular", .regular),
  ("medium", .medium), ("semibold", .semibold), ("bold", .bold), ("heavy", .heavy), ("black", .black),
]
let styles: [(String, UIFont.TextStyle)] = [
  ("extraLargeTitle", .extraLargeTitle), ("extraLargeTitle2", .extraLargeTitle2),
  ("largeTitle", .largeTitle), ("title1", .title1), ("title2", .title2), ("title3", .title3),
  ("headline", .headline), ("subheadline", .subheadline), ("body", .body), ("callout", .callout),
  ("footnote", .footnote), ("caption1", .caption1), ("caption2", .caption2),
]
let categories: [(String, UIContentSizeCategory)] = [
  ("extraSmall", .extraSmall), ("small", .small), ("medium", .medium), ("large", .large),
  ("extraLarge", .extraLarge), ("extraExtraLarge", .extraExtraLarge),
  ("extraExtraExtraLarge", .extraExtraExtraLarge), ("accessibilityMedium", .accessibilityMedium),
  ("accessibilityLarge", .accessibilityLarge), ("accessibilityExtraLarge", .accessibilityExtraLarge),
  ("accessibilityExtraExtraLarge", .accessibilityExtraExtraLarge),
  ("accessibilityExtraExtraExtraLarge", .accessibilityExtraExtraExtraLarge),
]

func trait(_ font: UIFont, _ key: CFString) -> Double {
  let traits = CTFontCopyTraits(font as CTFont) as? [String: Any]
  return (traits?[key as String] as? NSNumber)?.doubleValue ?? 0
}
/// The `wdth` axis of a system font; the width trait of a text style says nothing.
func width(_ font: UIFont) -> Double? {
  let axes = CTFontCopyVariation(font as CTFont) as? [NSNumber: NSNumber]
  return axes?[NSNumber(value: 0x7764_7468)]?.doubleValue
}

/// What tells two fonts apart, and how wide they set a text.
func facts(_ font: UIFont?) -> Any {
  guard let font else { return NSNull() }
  let weight = trait(font, kCTFontWeightTrait)
  let name = weights.first { abs(Double($0.1.rawValue) - weight) < 0.005 }?.0
  let text = "Hamburg 0123 fi 1/2" as NSString
  let advance = Double(text.size(withAttributes: [.font: font]).width)
  var out: Facts = [
    "family": font.familyName, "size": Double(font.pointSize), "weight": name ?? "none",
    "advance": (advance * 100).rounded() / 100,
  ]
  if trait(font, kCTFontSlantTrait) != 0 { out["italic"] = true }
  if let width = width(font) { out["wdth"] = width }
  return out
}

func made(_ descriptor: UIFontDescriptor?, _ size: CGFloat = 0) -> UIFont? {
  descriptor.map { UIFont(descriptor: $0, size: size) }
}

/// Every set of the traits that change a system font, on every weight and text style.
@MainActor func traits() -> Facts {
  let changing: [(String, Traits)] = [
    ("bold", .traitBold), ("condensed", .traitCondensed), ("italic", .traitItalic),
    ("mono", .traitMonoSpace),
  ]
  let bases =
    weights.map { ($0.0, UIFont.systemFont(ofSize: 20, weight: $0.1)) }
    + styles.map { ($0.0, UIFont.preferredFont(forTextStyle: $0.1)) }
  return Dictionary(
    uniqueKeysWithValues: bases.map { base, font in
      let sets = (0..<16).map { bits -> (String, Any) in
        let chosen = changing.enumerated().filter { bits >> $0.offset & 1 == 1 }.map(\.element)
        let set = chosen.reduce(into: Traits()) { $0.formUnion($1.1) }
        let name = chosen.isEmpty ? "none" : chosen.map(\.0).joined(separator: " ")
        return (name, facts(made(font.fontDescriptor.withSymbolicTraits(set))))
      }
      return (base, Dictionary(uniqueKeysWithValues: sets) as Any)
    })
}

/// The traits that change no font, on fonts of every kind: what they make beside no traits.
@MainActor func silent() -> [String: Bool] {
  let names: [(String, Traits)] = [
    ("traitExpanded", .traitExpanded), ("traitUIOptimized", .traitUIOptimized),
    ("classClarendonSerifs", .classClarendonSerifs), ("classFreeformSerifs", .classFreeformSerifs),
    ("classModernSerifs", .classModernSerifs), ("classOldStyleSerifs", .classOldStyleSerifs),
    ("classOrnamentals", .classOrnamentals), ("classSansSerif", .classSansSerif),
    ("classScripts", .classScripts), ("classSlabSerifs", .classSlabSerifs),
    ("classSymbolic", .classSymbolic), ("classTransitionalSerifs", .classTransitionalSerifs),
  ]
  var fonts = weights.map { UIFont.systemFont(ofSize: 20, weight: $0.1) }
  fonts += styles.map { UIFont.preferredFont(forTextStyle: $0.1) }
  let named = ["HelveticaNeue", "Georgia", "Courier", "Didot", "Zapfino"].map { UIFont(name: $0, size: 20)! }
  func same(_ font: UIFont, _ traits: Traits) -> Bool {
    let (one, none) = (
      facts(made(font.fontDescriptor.withSymbolicTraits(traits))),
      facts(made(font.fontDescriptor.withSymbolicTraits([])))
    )
    return (one as? NSDictionary) == (none as? NSDictionary)
  }
  return Dictionary(
    uniqueKeysWithValues: names.map { name, traits in
      // A family without an expanded face gives no font at all.
      let tried = name == "traitExpanded" ? fonts : fonts + named
      return (name, tried.allSatisfy { same($0, traits) })
    })
}

@MainActor func metrics() -> Facts {
  var out: Facts = [:]
  for (style, name) in styles {
    let metrics = UIFontMetrics(forTextStyle: name)
    for (category, size) in categories {
      let screen = UITraitCollection(traitsFrom: [
        UITraitCollection(preferredContentSizeCategory: size), UITraitCollection(displayScale: 3),
      ])
      let values = [10, 17, 34.5].map { Double(metrics.scaledValue(for: $0, compatibleWith: screen)) }
      let fonts = [11, 15.5, 24].map { size -> Double in
        let font = UIFont(name: "Georgia", size: size)!
        return Double(metrics.scaledFont(for: font, compatibleWith: screen).pointSize)
      }
      let most = metrics.scaledFont(
        for: UIFont.systemFont(ofSize: 15), maximumPointSize: 20, compatibleWith: screen)
      out["\(style) \(category)"] = ["values": values, "fonts": fonts, "most": Double(most.pointSize)]
    }
  }
  return out
}

func feature(_ type: Int, _ selector: Int) -> [UIFontDescriptor.FeatureKey: Int] {
  [.type: type, .selector: selector]
}

@MainActor func cases() -> [String: UIFont?] {
  func attributed(_ attributes: [Attribute: Any], _ size: CGFloat = 20) -> UIFont? {
    made(UIFontDescriptor(fontAttributes: attributes), size)
  }
  func helvetica(_ more: [Attribute: Any]) -> UIFont? {
    attributed(more.merging([.family: "Helvetica Neue"]) { first, _ in first })
  }
  let system = UIFont.systemFont(ofSize: 20).fontDescriptor
  let bold = UIFont(name: "HelveticaNeue-Bold", size: 20)!.fontDescriptor
  let plain = UIFont(name: "HelveticaNeue", size: 20)!.fontDescriptor
  let features = [feature(kNumberSpacingType, kProportionalNumbersSelector)]
  return [
    "name": UIFont(name: "HelveticaNeue-Bold", size: 20),
    "descriptor by name": made(UIFontDescriptor(name: "HelveticaNeue-Bold", size: 24)),
    "descriptor by matrix": made(
      UIFontDescriptor(name: "HelveticaNeue", matrix: CGAffineTransform(scaleX: 1.5, y: 1.5)), 20),
    "with a matrix": made(system.withMatrix(CGAffineTransform(scaleX: 1.5, y: 1.5))),
    "family": helvetica([:]),
    "no attributes": attributed([:]),
    "name attribute": attributed([.name: "HelveticaNeue-Bold"]),
    "face": helvetica([.face: "Bold Italic"]),
    "size": attributed([.family: "Georgia", .size: 31], 0),
    "weight": helvetica([.traits: [Trait.weight: UIFont.Weight.bold]]),
    "slant": helvetica([.traits: [Trait.slant: 0.1]]),
    "symbolic": helvetica([.traits: [Trait.symbolic: Traits.traitBold.rawValue]]),
    "text style": attributed([.textStyle: UIFont.TextStyle.headline]),
    "features": helvetica([.featureSettings: features]),
    "fallbacks": helvetica([.cascadeList: [UIFontDescriptor(name: "Georgia", size: 20)]]),
    "matrix": helvetica([.matrix: CGAffineTransform(scaleX: 1.5, y: 1.5)]),
    "system weight": made(system.addingAttributes([.traits: [Trait.weight: UIFont.Weight.semibold]])),
    "system width": made(system.addingAttributes([.traits: [Trait.width: UIFont.Width.condensed]])),
    "system slant": made(system.addingAttributes([.traits: [Trait.slant: 0.1]])),
    "system features": made(
      system.addingAttributes([
        .featureSettings: [feature(kNumberSpacingType, kMonospacedNumbersSelector)]
      ])),
    "system family": made(system.withFamily("Georgia")),
    "other family": made(bold.withFamily("Georgia")),
    "system face": made(system.withFace("Bold")),
    "bold": made(plain.withSymbolicTraits(.traitBold)),
    "bold and italic": made(plain.withSymbolicTraits([.traitBold, .traitItalic])),
    "traits of a bold font": made(bold.withSymbolicTraits(.traitItalic)),
  ]
}

@main struct Main {
  @MainActor static func main() throws {
    let out: Facts = [
      "system": UIDevice.current.systemVersion, "traits": traits(), "silent": silent(),
      "metrics": metrics(), "cases": cases().mapValues(facts),
    ]
    FileHandle.standardOutput.write(
      try JSONSerialization.data(withJSONObject: out, options: .sortedKeys))
  }
}
