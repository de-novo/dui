import AppKit
import CoreText
import Foundation

// Verification-only text measurement helper for layout_spike. It is intentionally
// outside the pure dui-layout library and is never used on dui's default path.
// Font resolution, fallback, shaping, kerning and glyph metrics are compiled from
// adapters/render-macos/Sources/DuiMacModel/CoreTextMeasure.swift so verification
// and the production macOS measurer cannot drift apart.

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
  let measured = CoreTextMeasure.measureRun(
    text: text,
    family: family,
    size: size,
    weight: weight,
    italic: italic,
    letterSpacing: spacing
  )
  return [
    "width": measured.width,
    "ascent": measured.ascent,
    "descent": measured.descent,
    "leading": measured.leading,
    "fontAscent": measured.fontAscent,
    "fontDescent": measured.fontDescent,
    "fontLeading": measured.fontLeading,
    "normalLineHeight": measured.normalLineHeight,
    "fontName": measured.fontName,
    "displayName": measured.displayName,
    "missingGlyphs": measured.missingGlyphs,
  ]
}

func writeJsonLine(_ object: [String: Any]) throws {
  let data = try JSONSerialization.data(withJSONObject: object, options: [.sortedKeys])
  guard let line = String(data: data, encoding: .utf8) else { return }
  print(line)
  fflush(stdout)
}

@main
struct TextMeasureMain {
  static func main() {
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
  }
}
