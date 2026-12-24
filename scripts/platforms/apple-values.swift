// Prints the values Apple's SDK gives its named colors, fonts, text styles and layout
// constants, as JSON. `scripts/platforms/apple-values.mjs` runs it on the Mac and, without
// booting a device, in the iOS simulator runtime, and records the result in
// `rules/input/native-values/apple.v1.json`. It is opt-in: no check or default path runs it.
import CoreText
import SwiftUI

#if canImport(UIKit)
  import UIKit
  typealias PlatformFont = UIFont
#else
  import AppKit
  typealias PlatformFont = NSFont
#endif

let sRGB = CGColorSpace(name: CGColorSpace.extendedSRGB)!
/// Four sRGB bytes, or nil when the color lies outside sRGB.
func bytes(_ color: CGColor) -> [Int]? {
  guard let converted = color.converted(to: sRGB, intent: .relativeColorimetric, options: nil),
    let parts = converted.components, parts.count == 4,
    parts.allSatisfy({ $0 > -0.002 && $0 < 1.002 })
  else { return nil }
  return parts.map { Int(($0 * 255).rounded()) }
}

/// Every appearance, most general first. A key names what differs from the light one.
var appearances: [(String, () -> Void)] = []
func variants(_ read: (String) -> [Int]?) -> [String: [Int]] {
  var output: [String: [Int]] = [:]
  #if canImport(UIKit)
    let keys = [
      "light", "dark", "light/high", "dark/high", "light/elevated", "dark/elevated",
      "light/high/elevated", "dark/high/elevated",
    ]
  #else
    let keys = ["light", "dark", "light/high", "dark/high"]
  #endif
  for key in keys { if let value = read(key) { output[key] = value } }
  return output
}

var colors: [String: [String: [Int]]] = [:]
#if canImport(UIKit)
  func traits(_ key: String) -> UITraitCollection {
    UITraitCollection { traits in
      traits.userInterfaceStyle = key.hasPrefix("dark") ? .dark : .light
      traits.accessibilityContrast = key.contains("high") ? .high : .normal
      traits.userInterfaceLevel = key.contains("elevated") ? .elevated : .base
      traits.userInterfaceIdiom = .phone
    }
  }
  let uiColors = CommandLine.arguments[1].split(separator: ",").map(String.init)
  for name in uiColors {
    let selector = NSSelectorFromString(name.hasSuffix("Color") ? name : name + "Color")
    guard UIColor.responds(to: selector),
      let color = UIColor.perform(selector)?.takeUnretainedValue() as? UIColor
    else { continue }
    colors["UIKit.UIColor." + name] = variants { bytes(color.resolvedColor(with: traits($0)).cgColor) }
  }
#else
  func appearance(_ key: String) -> NSAppearance {
    let names: [String: NSAppearance.Name] = [
      "light": .aqua, "dark": .darkAqua, "light/high": .accessibilityHighContrastAqua,
      "dark/high": .accessibilityHighContrastDarkAqua,
    ]
    return NSAppearance(named: names[key]!)!
  }
  let nsColors = CommandLine.arguments[1].split(separator: ",").map(String.init)
  for name in nsColors {
    let selector = NSSelectorFromString(name)
    guard NSColor.responds(to: selector),
      let color = NSColor.perform(selector)?.takeUnretainedValue()
    else { continue }
    let list = (color as? [NSColor]) ?? [color as! NSColor]
    for (index, item) in list.enumerated() {
      let key = "AppKit.NSColor." + name + (list.count > 1 ? "[\(index)]" : "")
      colors[key] = variants { variant in
        var value: [Int]?
        appearance(variant).performAsCurrentDrawingAppearance { value = bytes(item.cgColor) }
        return value
      }
    }
  }
#endif

func environment(_ key: String) -> EnvironmentValues {
  #if canImport(UIKit)
    // The trait bridge also carries contrast and level, which have no public setter.
    var values = EnvironmentValues()
    values.colorScheme = key.hasPrefix("dark") ? .dark : .light
    return values
  #else
    var values = EnvironmentValues()
    values.colorScheme = key.hasPrefix("dark") ? .dark : .light
    return values
  #endif
}
let swiftColors: [(String, any ShapeStyle)] = [
  ("black", Color.black), ("blue", Color.blue), ("brown", Color.brown), ("clear", Color.clear),
  ("cyan", Color.cyan), ("gray", Color.gray), ("green", Color.green), ("indigo", Color.indigo),
  ("mint", Color.mint), ("orange", Color.orange), ("pink", Color.pink), ("primary", Color.primary),
  ("purple", Color.purple), ("red", Color.red), ("secondary", Color.secondary),
  ("teal", Color.teal), ("white", Color.white), ("yellow", Color.yellow),
  ("accentColor", Color.accentColor),
]
for (name, style) in swiftColors {
  colors["SwiftUICore.Color." + name] = variants { key in
    if key.contains("/") { return nil }
    return bytes((style as! Color).resolve(in: environment(key)).cgColor)
  }
}

/// The color that a style draws, for a style that names no color of its own.
@MainActor func drawn(_ style: some ShapeStyle, _ key: String) -> [Int]? {
  let scheme: ColorScheme = key.hasPrefix("dark") ? .dark : .light
  let view = Color.clear.frame(width: 4, height: 4).background(style).environment(\.colorScheme, scheme)
  guard let picture = ImageRenderer(content: view).cgImage, let space = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
  var pixel = [UInt8](repeating: 0, count: 4)
  let info = CGImageAlphaInfo.premultipliedLast.rawValue
  let context = CGContext(data: &pixel, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4, space: space, bitmapInfo: info)
  context?.draw(picture, in: CGRect(x: 0, y: 0, width: 1, height: 1))
  return pixel.map(Int.init)
}
#if canImport(UIKit)
  colors["SwiftUICore.ShapeStyle.background"] = variants { key in
    key.contains("/") ? nil : MainActor.assumeIsolated { drawn(.background, key) }
  }
#else
  /// The color that a style draws in a hosting view. `ImageRenderer` draws the background styles
  /// of macOS lighter in the dark scheme than a view does.
  @MainActor func hosted(_ style: some ShapeStyle, _ key: String) -> [Int]? {
    let host = NSHostingView(rootView: Color.clear.background(style).environment(\.colorScheme, key.hasPrefix("dark") ? .dark : .light))
    host.appearance = appearance(key)
    host.frame = CGRect(x: 0, y: 0, width: 8, height: 8)
    host.layoutSubtreeIfNeeded()
    guard let bitmap = host.bitmapImageRepForCachingDisplay(in: host.bounds) else { return nil }
    host.cacheDisplay(in: host.bounds, to: bitmap)
    return bitmap.colorAt(x: 4, y: 4).flatMap { bytes($0.cgColor) }
  }
  let backgrounds: [(String, AnyShapeStyle)] = [
    ("", AnyShapeStyle(.background)), (".secondary", AnyShapeStyle(.background.secondary)),
    (".tertiary", AnyShapeStyle(.background.tertiary)), (".quaternary", AnyShapeStyle(.background.quaternary)),
  ]
  for (level, style) in backgrounds {
    colors["SwiftUICore.ShapeStyle.background" + level] = variants { key in
      key.contains("/") ? nil : MainActor.assumeIsolated { hosted(style, key) }
    }
  }
#endif

func axes(_ font: PlatformFont) -> [String: Double] {
  var output: [String: Double] = [:]
  let variation = CTFontCopyVariation(font as CTFont) as? [NSNumber: NSNumber] ?? [:]
  for (tag, value) in variation {
    let code = tag.uint32Value
    let bytes = [24, 16, 8, 0].map { UInt8((code >> $0) & 255) }
    output[String(decoding: bytes, as: UTF8.self)] = value.doubleValue
  }
  return output
}
let weights: [(String, PlatformFont.Weight)] = [
  ("ultraLight", .ultraLight), ("thin", .thin), ("light", .light), ("regular", .regular),
  ("medium", .medium), ("semibold", .semibold), ("bold", .bold), ("heavy", .heavy), ("black", .black),
]
var fontWeights: [String: [String: Double]] = [:]
for (name, weight) in weights {
  fontWeights[name] = ["value": Double(weight.rawValue)].merging(
    axes(PlatformFont.systemFont(ofSize: 17, weight: weight))
  ) { a, _ in a }
}
var fontWidths: [String: [String: Double]] = [:]
let widths: [(String, PlatformFont.Width)] = [
  ("compressed", .compressed), ("condensed", .condensed), ("standard", .standard), ("expanded", .expanded),
]
for (name, width) in widths {
  fontWidths[name] = ["value": Double(width.rawValue)].merging(
    axes(PlatformFont.systemFont(ofSize: 17, weight: .regular, width: width))
  ) { a, _ in a }
}

func weightOf(_ font: PlatformFont) -> Double {
  let traits = CTFontCopyTraits(font as CTFont) as? [String: Any] ?? [:]
  return (traits[kCTFontWeightTrait as String] as? NSNumber)?.doubleValue ?? 0
}
var textStyles: [String: [String: [String: Double]]] = [:]
#if canImport(UIKit)
  let styles: [(String, UIFont.TextStyle)] = [
    ("extraLargeTitle", .extraLargeTitle), ("extraLargeTitle2", .extraLargeTitle2),
    ("largeTitle", .largeTitle), ("title1", .title1), ("title2", .title2), ("title3", .title3),
    ("headline", .headline), ("subheadline", .subheadline), ("body", .body), ("callout", .callout),
    ("footnote", .footnote), ("caption1", .caption1), ("caption2", .caption2),
  ]
  let sizes: [(String, UIContentSizeCategory)] = [
    ("extraSmall", .extraSmall), ("small", .small), ("medium", .medium), ("large", .large),
    ("extraLarge", .extraLarge), ("extraExtraLarge", .extraExtraLarge),
    ("extraExtraExtraLarge", .extraExtraExtraLarge), ("accessibilityMedium", .accessibilityMedium),
    ("accessibilityLarge", .accessibilityLarge), ("accessibilityExtraLarge", .accessibilityExtraLarge),
    ("accessibilityExtraExtraLarge", .accessibilityExtraExtraLarge),
    ("accessibilityExtraExtraExtraLarge", .accessibilityExtraExtraExtraLarge),
  ]
  for (name, style) in styles {
    for (size, category) in sizes {
      let font = UIFont.preferredFont(
        forTextStyle: style, compatibleWith: UITraitCollection(preferredContentSizeCategory: category))
      textStyles[name, default: [:]][size] = [
        "size": Double(font.pointSize), "weight": weightOf(font), "lineHeight": Double(font.lineHeight),
        "leading": Double(font.leading),
      ]
    }
  }
#else
  let styles: [(String, NSFont.TextStyle)] = [
    ("largeTitle", .largeTitle), ("title1", .title1), ("title2", .title2), ("title3", .title3),
    ("headline", .headline), ("subheadline", .subheadline), ("body", .body), ("callout", .callout),
    ("footnote", .footnote), ("caption1", .caption1), ("caption2", .caption2),
  ]
  for (name, style) in styles {
    let font = NSFont.preferredFont(forTextStyle: style)
    textStyles[name] = [
      "large": ["size": Double(font.pointSize), "weight": weightOf(font), "leading": Double(font.leading)]
    ]
  }
#endif

// The CSS weight that the system's own HTML reader turns into each font weight.
var cssWeights: [String: Double] = [:]
if CommandLine.arguments.contains("--css-weights") {
  for weight in stride(from: 100, through: 900, by: 100) {
    let html = "<p style=\"font: \(weight) 17px -apple-system\">a</p>"
    let text = try? NSAttributedString(
      data: Data(html.utf8), options: [.documentType: NSAttributedString.DocumentType.html],
      documentAttributes: nil)
    if let font = text?.attribute(.font, at: 0, effectiveRange: nil) as? PlatformFont {
      cssWeights[String(weight)] = axes(font)["wght"] ?? weightOf(font)
    }
  }
}

var numbers: [String: Double] = [:]
#if canImport(UIKit)
  numbers = [
    "UIKit.UIFont.labelFontSize": UIFont.labelFontSize, "UIKit.UIFont.buttonFontSize": UIFont.buttonFontSize,
    "UIKit.UIFont.systemFontSize": UIFont.systemFontSize,
    "UIKit.UIFont.smallSystemFontSize": UIFont.smallSystemFontSize,
    "UIKit.UIStackView.spacingUseDefault": Double(UIStackView.spacingUseDefault),
    "UIKit.UIStackView.spacingUseSystem": Double(UIStackView.spacingUseSystem),
  ]
#else
  numbers = [
    "AppKit.NSFont.labelFontSize": NSFont.labelFontSize, "AppKit.NSFont.systemFontSize": NSFont.systemFontSize,
    "AppKit.NSFont.smallSystemFontSize": NSFont.smallSystemFontSize,
  ]
#endif

// The weight `bold()` gives each SwiftUI font: the emphasized weight of its text style.
let context = EnvironmentValues().fontResolutionContext
let swiftFonts: [(String, Font)] = [
  ("largeTitle", .largeTitle), ("title", .title), ("title2", .title2), ("title3", .title3),
  ("headline", .headline), ("subheadline", .subheadline), ("body", .body), ("callout", .callout),
  ("footnote", .footnote), ("caption", .caption), ("caption2", .caption2),
  ("system", .system(size: 17)), ("systemDesign", .system(size: 17, design: .serif)),
  ("custom", .custom("Helvetica Neue", size: 17)),
]
var swiftWeights: [String: [Double]] = [:]
for (name, font) in swiftFonts {
  swiftWeights[name] = [font, font.bold()].map { weightOf($0.resolve(in: context).ctFont as PlatformFont) }
}

let output: [String: Any] = [
  "system": ProcessInfo.processInfo.operatingSystemVersionString, "colors": colors,
  "fontWeights": fontWeights, "fontWidths": fontWidths, "textStyles": textStyles, "cssWeights": cssWeights,
  "numbers": numbers, "swiftWeights": swiftWeights,
]
let json = try! JSONSerialization.data(withJSONObject: output, options: [.sortedKeys])
print(String(decoding: json, as: UTF8.self))
