// The machine, the settings that change how controls look, and the system colors and fonts.
import AppKit

func system(scales: [CGFloat]) -> Facts {
  let info = ProcessInfo.processInfo
  let defaults = UserDefaults.standard
  let settings: [String: Any?] = [
    "AppleAccentColor": defaults.object(forKey: "AppleAccentColor"),
    "AppleHighlightColor": defaults.object(forKey: "AppleHighlightColor"),
    "AppleShowScrollBars": defaults.object(forKey: "AppleShowScrollBars"),
  ]
  let workspace = NSWorkspace.shared
  return [
    "os": info.operatingSystemVersionString,
    "scales": scales.map { Double($0) },
    "settings": settings.mapValues { $0.map { "\($0)" } ?? "unset" },
    "increaseContrast": workspace.accessibilityDisplayShouldIncreaseContrast,
    "reduceTransparency": workspace.accessibilityDisplayShouldReduceTransparency,
    "preferredScrollerStyle": NSScroller.preferredScrollerStyle == .overlay ? "overlay" : "legacy",
  ]
}

/// System font sizes by control size, and the system font's metrics.
func fonts() -> Facts {
  var sizes: Facts = [:]
  for size in allSizes {
    sizes[controlSizeName(size)] = number(NSFont.systemFontSize(for: size))
  }
  return [
    "systemFontSize": sizes,
    "labelFontSize": number(NSFont.labelFontSize),
    "system": describe(NSFont.systemFont(ofSize: NSFont.systemFontSize)),
    "systemBold": describe(NSFont.boldSystemFont(ofSize: NSFont.systemFontSize)),
  ]
}

/// Objective-C names of the system colors.
let colorNames = [
  "controlAccentColor", "controlColor", "controlBackgroundColor", "controlTextColor",
  "disabledControlTextColor", "selectedControlColor", "selectedControlTextColor",
  "alternateSelectedControlTextColor", "windowBackgroundColor", "windowFrameTextColor",
  "underPageBackgroundColor", "labelColor", "secondaryLabelColor", "tertiaryLabelColor",
  "quaternaryLabelColor", "quinaryLabelColor", "separatorColor", "gridColor", "headerTextColor",
  "textColor", "textBackgroundColor", "placeholderTextColor", "selectedTextColor",
  "selectedTextBackgroundColor", "unemphasizedSelectedTextColor",
  "unemphasizedSelectedTextBackgroundColor", "selectedContentBackgroundColor",
  "unemphasizedSelectedContentBackgroundColor", "keyboardFocusIndicatorColor", "linkColor",
  "findHighlightColor", "highlightColor", "shadowColor", "systemFillColor",
  "secondarySystemFillColor", "tertiarySystemFillColor", "quaternarySystemFillColor",
  "quinarySystemFillColor", "systemBlueColor", "systemGrayColor", "systemGreenColor",
  "systemRedColor", "systemOrangeColor", "systemYellowColor",
]

/// Each system color resolved in each scene, as sRGB bytes.
func colors() -> Facts {
  var output: Facts = [:]
  for name in colorNames {
    let selector = NSSelectorFromString(name)
    guard NSColor.responds(to: selector),
      let color = NSColor.perform(selector)?.takeUnretainedValue() as? NSColor
    else { continue }
    var values: Facts = [:]
    for dark in [false, true] {
      NSAppearance(named: dark ? .darkAqua : .aqua)!.performAsCurrentDrawingAppearance {
        let srgb = CGColorSpace(name: CGColorSpace.sRGB)!
        if let converted = color.cgColor.converted(
          to: srgb, intent: .relativeColorimetric, options: nil),
          let parts = converted.components, parts.count == 4
        {
          values[dark ? "dark" : "light"] = hex(parts.map { Int(($0 * 255).rounded()) })
        }
      }
    }
    output[name] = values
  }
  return output
}
