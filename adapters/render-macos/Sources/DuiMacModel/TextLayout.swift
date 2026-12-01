import AppKit
import CoreText
import Foundation

public struct PositionedTextLine {
    public var text: String
    public var frame: CGRect
    public var wordSpacing: Double
}

public struct TextLayoutResult {
    public var lines: [PositionedTextLine]
    public var intrinsicWidth: Double
    public var height: Double
}

public enum TextEngine {
    private static let opticalSizeAxis: UInt32 = 0x6f70737a

    public static func makeCTFont(_ spec: FontSpec) -> CTFont {
        var base: CTFont?
        for rawFamily in spec.families {
            let family = rawFamily.trimmingCharacters(in: .whitespacesAndNewlines).trimmingCharacters(in: CharacterSet(charactersIn: "\"'"))
            if family.isEmpty { continue }
            let lowered = family.lowercased()
            if ["system", "system-ui", "sans-serif", "ui-sans-serif"].contains(lowered) {
                base = NSFont.systemFont(ofSize: spec.size, weight: nsWeight(spec.weight)) as CTFont
                break
            }
            if ["monospace", "ui-monospace", "monospaced"].contains(lowered) {
                base = NSFont.monospacedSystemFont(ofSize: spec.size, weight: nsWeight(spec.weight)) as CTFont
                break
            }
            if lowered == "serif" {
                if let font = NSFont(name: "Times New Roman", size: spec.size) {
                    base = font as CTFont
                } else {
                    base = NSFont.systemFont(ofSize: spec.size, weight: nsWeight(spec.weight)) as CTFont
                }
                break
            }
            if let font = NSFont(name: family, size: spec.size) {
                base = font as CTFont
                break
            }
            if let matched = NSFontManager.shared.availableFontFamilies.first(where: { $0.caseInsensitiveCompare(family) == .orderedSame }),
               let font = NSFont(name: matched, size: spec.size) {
                base = font as CTFont
                break
            }
        }
        if base == nil {
            base = NSFont.systemFont(ofSize: spec.size, weight: nsWeight(spec.weight)) as CTFont
        }
        var font = base!
        if spec.italic {
            let descriptor = CTFontCopyFontDescriptor(font)
            var traits = (CTFontDescriptorCopyAttribute(descriptor, kCTFontTraitsAttribute) as? [String: Any]) ?? [:]
            var symbolic = (traits[kCTFontSymbolicTrait as String] as? UInt32) ?? 0
            symbolic |= UInt32(CTFontSymbolicTraits.italicTrait.rawValue)
            traits[kCTFontSymbolicTrait as String] = symbolic
            let italicDescriptor = CTFontDescriptorCreateCopyWithAttributes(descriptor, [kCTFontTraitsAttribute: traits] as CFDictionary)
            let italic = CTFontCreateWithFontDescriptor(italicDescriptor, spec.size, nil)
            if CTFontCopyPostScriptName(italic) as String != CTFontCopyPostScriptName(font) as String {
                font = italic
            }
        }
        if let opticalSize = spec.opticalSize {
            let baseDescriptor = CTFontCopyFontDescriptor(font)
            let variation = [NSNumber(value: opticalSizeAxis): NSNumber(value: opticalSize)]
            let attributes = [kCTFontVariationAttribute: variation] as CFDictionary
            let descriptor = CTFontDescriptorCreateCopyWithAttributes(baseDescriptor, attributes)
            font = CTFontCreateWithFontDescriptor(descriptor, spec.size, nil)
        }
        return font
    }

    public static func nsWeight(_ value: Double) -> NSFont.Weight {
        let choices: [(Double, NSFont.Weight)] = [
            (100, .ultraLight), (200, .thin), (300, .light), (400, .regular),
            (500, .medium), (600, .semibold), (700, .bold), (800, .heavy), (900, .black),
        ]
        return choices.min(by: { abs($0.0 - value) < abs($1.0 - value) })?.1 ?? .regular
    }

    public static func measure(_ text: String, font: FontSpec, letterSpacing: Double = 0, wordSpacing: Double = 0) -> CGSize {
        guard !text.isEmpty else { return CGSize(width: 0, height: font.size) }
        let ctFont = makeCTFont(font)
        let attributes: [NSAttributedString.Key: Any] = [
            .font: ctFont,
            .kern: letterSpacing,
        ]
        let size = NSAttributedString(string: text, attributes: attributes).size()
        let spaces = text.filter { $0 == " " }.count
        return CGSize(width: size.width + wordSpacing * Double(spaces), height: size.height)
    }

    public static func layout(
        text input: String,
        font: FontSpec,
        maxWidth: Double?,
        whiteSpace: String,
        lineHeight: Double,
        lineSpacing: Double,
        textAlign: String,
        letterSpacing: Double,
        textTransform: String,
        writingDirection: String
    ) -> TextLayoutResult {
        var text = input
        switch textTransform {
        case "uppercase": text = text.uppercased()
        case "lowercase": text = text.lowercased()
        case "capitalize": text = text.capitalized
        default: break
        }

        let preserveNewlines = ["pre", "pre-wrap", "pre-line", "break-spaces"].contains(whiteSpace)
        let preserveSpaces = ["pre", "pre-wrap", "break-spaces"].contains(whiteSpace)
        let wrapping = whiteSpace != "pre" && whiteSpace != "nowrap"
        var paragraphs = text.components(separatedBy: "\n")
        if !preserveNewlines {
            paragraphs = [text.replacingOccurrences(of: "\n", with: " ")]
        }
        if !preserveSpaces {
            paragraphs = paragraphs.map { paragraph in
                paragraph.replacingOccurrences(of: #"[ \t]+"#, with: " ", options: .regularExpression)
                    .trimmingCharacters(in: CharacterSet(charactersIn: " \t"))
            }
        }

        var logicalLines: [String] = []
        for paragraph in paragraphs {
            if wrapping, let maxWidth, maxWidth.isFinite, maxWidth > 0 {
                logicalLines.append(contentsOf: wrap(paragraph, font: font, maxWidth: maxWidth, letterSpacing: letterSpacing, preserveSpaces: preserveSpaces))
            } else {
                logicalLines.append(paragraph)
            }
        }
        if logicalLines.isEmpty { logicalLines = [""] }

        var y = 0.0
        var positioned: [PositionedTextLine] = []
        var widest = 0.0
        let containerWidth = maxWidth ?? .greatestFiniteMagnitude
        for (index, line) in logicalLines.enumerated() {
            let measured = measure(line, font: font, letterSpacing: letterSpacing)
            let width = measured.width
            widest = max(widest, width)
            var x = 0.0
            var extraWordSpacing = 0.0
            let slack = containerWidth.isFinite ? max(0, containerWidth - width) : 0
            switch textAlign {
            case "center": x = slack / 2
            case "right": x = slack
            case "end": x = writingDirection == "rtl" ? 0 : slack
            case "start": x = writingDirection == "rtl" ? slack : 0
            case "justify":
                let words = line.split(separator: " ", omittingEmptySubsequences: true)
                if words.count > 1 && slack > 0 {
                    extraWordSpacing = slack / Double(words.count - 1)
                }
            default: x = 0
            }
            positioned.append(PositionedTextLine(
                text: line,
                frame: CGRect(x: x, y: y, width: max(width, 0), height: lineHeight),
                wordSpacing: extraWordSpacing
            ))
            y += lineHeight
            if index < logicalLines.count - 1 {
                y += lineSpacing
            }
        }
        return TextLayoutResult(lines: positioned, intrinsicWidth: widest, height: max(y, lineHeight))
    }

    private static func wrap(_ paragraph: String, font: FontSpec, maxWidth: Double, letterSpacing: Double, preserveSpaces: Bool) -> [String] {
        if paragraph.isEmpty { return [""] }
        if measure(paragraph, font: font, letterSpacing: letterSpacing).width <= maxWidth {
            return [paragraph]
        }
        var lines: [String] = []
        var current = ""
        let units: [String]
        if preserveSpaces {
            units = paragraph.split(separator: " ", omittingEmptySubsequences: false).map(String.init)
        } else {
            units = paragraph.split(separator: " ", omittingEmptySubsequences: true).map(String.init)
        }
        for unit in units {
            let candidate: String
            if current.isEmpty {
                candidate = unit
            } else if preserveSpaces {
                candidate = current + " " + unit
            } else {
                candidate = current + " " + unit
            }
            if !current.isEmpty && measure(candidate, font: font, letterSpacing: letterSpacing).width > maxWidth {
                lines.append(current)
                current = unit
            } else {
                current = candidate
            }
        }
        if !current.isEmpty { lines.append(current) }
        if lines.isEmpty {
            // Long unbroken text: place it on one line. The paint clip decides whether it overflows.
            lines = [paragraph]
        }
        return lines
    }
}
