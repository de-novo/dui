import AppKit
import CoreText
import Foundation

// Verification-only text measurement helper for layout_spike. It is intentionally
// outside the pure dui-layout library and is never used on dui's default path.

func fontWeight(_ value: Double) -> NSFont.Weight {
  switch value {
  case ..<150: return .ultraLight
  case ..<250: return .thin
  case ..<350: return .light
  case ..<450: return .regular
  case ..<550: return .medium
  case ..<650: return .semibold
  case ..<750: return .bold
  case ..<850: return .heavy
  default: return .black
  }
}

func familyNames(_ stack: String) -> [String] {
  stack.split(separator: ",").map { part in
    part.trimmingCharacters(in: .whitespacesAndNewlines)
      .trimmingCharacters(in: CharacterSet(charactersIn: "\"'"))
  }.filter { !$0.isEmpty }
}

func applyWeightAndStyle(_ input: NSFont, _ weightValue: Double, _ italic: Bool) -> NSFont {
  var font = input
  let weightName = font.fontName.lowercased()
  let alreadyHeavy = weightName.contains("bold") || weightName.contains("semibold")
    || weightName.contains("heavy") || weightName.contains("black")
  if weightValue >= 600 && !alreadyHeavy {
    font = NSFontManager.shared.convert(font, toHaveTrait: .boldFontMask)
  }
  if italic {
    font = NSFontManager.shared.convert(font, toHaveTrait: .italicFontMask)
  }
  return font
}

func chromeMonospaceFont(size: Double, weight: Double, italic: Bool) -> NSFont {
  // The headless-Chrome oracle's monospace advances match Menlo. Core Text's
  // ui-monospace face is about 2.66% wider on the measured runs.
  let base = NSFont(name: "Menlo", size: size)
    ?? NSFont.monospacedSystemFont(ofSize: size, weight: fontWeight(weight))
  return applyWeightAndStyle(base, weight, italic)
}

func systemFallbackFont(size: Double, weight: Double, italic: Bool) -> NSFont {
  applyWeightAndStyle(NSFont.systemFont(ofSize: size, weight: fontWeight(weight)), weight, italic)
}

func makeFont(_ stack: String, _ size: Double, _ weight: Double, _ italic: Bool) -> NSFont {
  for name in familyNames(stack) {
    let key = name.lowercased()
    switch key {
    case "system-ui", "blinkmacsystemfont", "-apple-system":
      return systemFallbackFont(size: size, weight: weight, italic: italic)
    case "ui-monospace", "sf mono", ".sf ns mono", ".applesystemuifontmonospaced", "monospace":
      return chromeMonospaceFont(size: size, weight: weight, italic: italic)
    case "sans-serif":
      if Locale.preferredLanguages.first?.hasPrefix("ko") == true,
        let korean = NSFont(name: "Apple SD Gothic Neo", size: size)
      {
        return applyWeightAndStyle(korean, weight, italic)
      }
      return systemFallbackFont(size: size, weight: weight, italic: italic)
    case "serif":
      if let serif = NSFont(name: "Times New Roman", size: size) {
        return applyWeightAndStyle(serif, weight, italic)
      }
    default:
      if let named = NSFont(name: name, size: size) {
        return applyWeightAndStyle(named, weight, italic)
      }
    }
  }
  return systemFallbackFont(size: size, weight: weight, italic: italic)
}

func isHangul(_ scalar: UInt32) -> Bool {
  (0xAC00...0xD7AF).contains(scalar) || (0x1100...0x11FF).contains(scalar)
    || (0x3130...0x318F).contains(scalar)
}

func isHan(_ scalar: UInt32) -> Bool {
  (0x3400...0x4DBF).contains(scalar) || (0x4E00...0x9FFF).contains(scalar)
    || (0x20000...0x2A6DF).contains(scalar)
}

func usesKoreanFallback(_ character: Character) -> Bool {
  let scalars = character.unicodeScalars.map(\.value)
  if scalars.contains(where: isHangul) { return true }
  return Locale.preferredLanguages.first?.hasPrefix("ko") == true
    && scalars.contains(where: isHan)
}

struct ShapedRun {
  var width: Double = 0
  var ascent: Double = 0
  var descent: Double = 0
  var leading: Double = 0

  mutating func append(text: String, font: NSFont) {
    guard !text.isEmpty else { return }
    let attributed = NSAttributedString(string: text, attributes: [.font: font])
    let line = CTLineCreateWithAttributedString(attributed)
    var ascent: CGFloat = 0
    var descent: CGFloat = 0
    var leading: CGFloat = 0
    width += CTLineGetTypographicBounds(line, &ascent, &descent, &leading)
    self.ascent = max(self.ascent, Double(ascent))
    self.descent = max(self.descent, Double(descent))
    self.leading = max(self.leading, Double(leading))
  }
}

func measure(_ object: [String: Any]) -> [String: Any] {
  let text = object["text"] as? String ?? ""
  let family = object["fontFamily"] as? String ?? object["family"] as? String ?? "sans-serif"
  let size = (object["fontSize"] as? NSNumber)?.doubleValue
    ?? (object["size"] as? NSNumber)?.doubleValue ?? 16
  let weight = (object["fontWeight"] as? NSNumber)?.doubleValue
    ?? (object["weight"] as? NSNumber)?.doubleValue ?? 400
  let italic = (object["fontStyle"] as? String) == "italic"
    || (object["italic"] as? NSNumber)?.boolValue == true
  let spacing = (object["letterSpacing"] as? NSNumber)?.doubleValue ?? 0
  let font = makeFont(family, size, weight, italic)
  var shaped = ShapedRun()
  var run = ""
  var runUsesKorean = false
  let koreanFont = NSFont(name: "Apple SD Gothic Neo", size: size).map {
    applyWeightAndStyle($0, weight, italic)
  }
  for character in text {
    let useKorean = usesKoreanFallback(character) && koreanFont != nil
    if !run.isEmpty && useKorean != runUsesKorean {
      shaped.append(text: run, font: runUsesKorean ? koreanFont! : font)
      run = ""
    }
    runUsesKorean = useKorean
    run.append(character)
  }
  if !run.isEmpty {
    shaped.append(text: run, font: runUsesKorean ? koreanFont! : font)
  }
  // Blink applies letter-spacing after every typographic character, including the last one.
  shaped.width += spacing * Double(text.count)
  let fontAscent = Double(CTFontGetAscent(font))
  let fontDescent = Double(CTFontGetDescent(font))
  let fontLeading = Double(CTFontGetLeading(font))
  return [
    "width": shaped.width,
    "ascent": shaped.ascent,
    "descent": shaped.descent,
    "leading": shaped.leading,
    "fontAscent": fontAscent,
    "fontDescent": fontDescent,
    "fontLeading": fontLeading,
    // Blink rounds the shaped ascent and descent independently for line-height: normal.
    // Using the shaped run (rather than only the primary font) preserves CJK fallback metrics.
    "normalLineHeight": shaped.ascent.rounded() + shaped.descent.rounded(),
    "fontName": font.fontName,
    "displayName": font.displayName ?? "",
  ]
}

func writeJsonLine(_ object: [String: Any]) throws {
  let data = try JSONSerialization.data(withJSONObject: object, options: [.sortedKeys])
  guard let line = String(data: data, encoding: .utf8) else { return }
  print(line)
  fflush(stdout)
}

if CommandLine.arguments.count >= 3 {
  do {
    let input = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1]))
    let cases = try JSONSerialization.jsonObject(with: input) as? [[String: Any]] ?? []
    let output = cases.map(measure)
    let data = try JSONSerialization.data(withJSONObject: output, options: [.prettyPrinted, .sortedKeys])
    try data.write(to: URL(fileURLWithPath: CommandLine.arguments[2]))
  } catch {
    FileHandle.standardError.write(String(describing: error).data(using: .utf8)!)
    exit(1)
  }
} else {
  while let line = readLine(strippingNewline: true) {
    autoreleasepool {
      do {
        guard let data = line.data(using: .utf8),
          let object = try JSONSerialization.jsonObject(with: data) as? [String: Any]
        else {
          try writeJsonLine(["error": "invalid JSON request"])
          return
        }
        try writeJsonLine(measure(object))
      } catch {
        FileHandle.standardError.write((String(describing: error) + "\n").data(using: .utf8)!)
      }
    }
  }
}
