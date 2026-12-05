import DuiMacModel
import CoreText
import Foundation

func number(_ value: Any?) -> Double? {
    (value as? NSNumber)?.doubleValue
}

func jsonMetric(_ value: Double?) -> Any {
    value ?? NSNull()
}

func write(_ object: [String: Any]) {
    guard let data = try? JSONSerialization.data(withJSONObject: object, options: [.sortedKeys]),
          let line = String(data: data, encoding: .utf8) else { return }
    print(line)
    fflush(stdout)
}

while let line = readLine(strippingNewline: true) {
    autoreleasepool {
        do {
            guard let data = line.data(using: .utf8),
                  let request = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
                write(["width": 0, "height": 0, "ascent": 0])
                return
            }
            let style = request["style"] as? [String: Any] ?? [:]
            let font = style["font"] as? [String: Any] ?? [:]
            if (request["fontMetrics"] as? NSNumber)?.boolValue == true {
                let family = font["family"] as? String ?? "sans-serif"
                let size = number(font["size"]) ?? 16
                let weight = number(font["weight"]) ?? 400
                let italic = (font["italic"] as? NSNumber)?.boolValue == true
                let primary = CoreTextMeasure.makeFont(family, size, weight, italic)
                let zero = CoreTextMeasure.measureRun(
                    text: "0", family: family, size: size, weight: weight, italic: italic, letterSpacing: 0
                )
                let water = CoreTextMeasure.measureRun(
                    text: "水", family: family, size: size, weight: weight, italic: italic, letterSpacing: 0
                )
                let xHeight = Double(CTFontGetXHeight(primary))
                let capHeight = Double(CTFontGetCapHeight(primary))
                write([
                    "zeroAdvance": jsonMetric(zero.missingGlyphs == 0 ? zero.width : nil),
                    "xHeight": jsonMetric(xHeight > 0 ? xHeight : nil),
                    "capHeight": jsonMetric(capHeight > 0 ? capHeight : nil),
                    "waterAdvance": jsonMetric(water.missingGlyphs == 0 ? water.width : nil),
                    "normalLineHeight": jsonMetric(zero.normalLineHeight > 0 ? zero.normalLineHeight : nil),
                ])
                return
            }
            let measured = CoreTextMeasure.measureLayoutText(
                text: request["text"] as? String ?? "",
                family: font["family"] as? String ?? "sans-serif",
                size: number(font["size"]) ?? 16,
                weight: number(font["weight"]) ?? 400,
                italic: (font["italic"] as? NSNumber)?.boolValue == true,
                letterSpacing: number(font["letterSpacing"]) ?? 0,
                lineHeight: number(style["lineHeight"]),
                whiteSpace: style["whiteSpace"] as? String ?? "normal",
                availableWidth: number(request["availableWidth"])
            )
            write([
                "width": measured.width,
                "height": measured.height,
                "ascent": measured.ascent,
                "missingGlyphs": measured.missingGlyphs,
            ])
        } catch {
            write(["width": 0, "height": 0, "ascent": 0])
        }
    }
}
