#if canImport(AppKit)
import AppKit
public typealias CoreTextFont = NSFont
public typealias CoreTextColor = NSColor
public typealias CoreTextFontWeight = NSFont.Weight
#elseif canImport(UIKit)
import UIKit
public typealias CoreTextFont = UIFont
public typealias CoreTextColor = UIColor
public typealias CoreTextFontWeight = UIFont.Weight
#endif
import CoreText
import Foundation

public struct CoreTextRunMeasure {
    public var width: Double
    public var ascent: Double
    public var descent: Double
    public var leading: Double
    public var fontAscent: Double
    public var fontDescent: Double
    public var fontLeading: Double
    public var normalLineHeight: Double
    public var fontName: String
    public var displayName: String
    public var missingGlyphs: Int
}

public struct CoreTextLayoutMeasure {
    public var width: Double
    public var height: Double
    public var ascent: Double
    public var missingGlyphs: Int
}

/// Shared Core Text font resolution, shaping and measurement used by the
/// production measurer, the verification helper, and text-fragment painting.
/// Keeping these operations in one implementation is what makes layout
/// measurement and painted glyph geometry comparable.
public enum CoreTextMeasure {
    public static func fontWeight(_ value: Double) -> CoreTextFontWeight {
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

    public static func familyNames(_ stack: String) -> [String] {
        stack.split(separator: ",").map { part in
            part.trimmingCharacters(in: .whitespacesAndNewlines)
                .trimmingCharacters(in: CharacterSet(charactersIn: "\"'"))
        }.filter { !$0.isEmpty }
    }

    public static func applyWeightAndStyle(_ input: CoreTextFont, _ weightValue: Double, _ italic: Bool) -> CoreTextFont {
        let weightName = input.fontName.lowercased()
        let alreadyHeavy = weightName.contains("bold") || weightName.contains("semibold")
            || weightName.contains("heavy") || weightName.contains("black")
        #if canImport(AppKit)
        var font = input
        if weightValue >= 600 && !alreadyHeavy {
            font = NSFontManager.shared.convert(font, toHaveTrait: .boldFontMask)
        }
        if italic {
            font = NSFontManager.shared.convert(font, toHaveTrait: .italicFontMask)
        }
        return font
        #else
        var traits = input.fontDescriptor.symbolicTraits
        if weightValue >= 600 && !alreadyHeavy { traits.insert(.traitBold) }
        if italic { traits.insert(.traitItalic) }
        guard traits != input.fontDescriptor.symbolicTraits,
              let descriptor = input.fontDescriptor.withSymbolicTraits(traits) else { return input }
        return UIFont(descriptor: descriptor, size: input.pointSize)
        #endif
    }

    public static func chromeMonospaceFont(size: Double, weight: Double, italic: Bool) -> CoreTextFont {
        // The headless-Chrome oracle's monospace advances match Menlo. Core Text's
        // ui-monospace face is about 2.66% wider on the measured runs.
        let base = CoreTextFont(name: "Menlo", size: size)
            ?? CoreTextFont.monospacedSystemFont(ofSize: size, weight: fontWeight(weight))
        return applyWeightAndStyle(base, weight, italic)
    }

    public static func systemFallbackFont(size: Double, weight: Double, italic: Bool) -> CoreTextFont {
        applyWeightAndStyle(CoreTextFont.systemFont(ofSize: size, weight: fontWeight(weight)), weight, italic)
    }

    public static func makeFont(_ stack: String, _ size: Double, _ weight: Double, _ italic: Bool) -> CoreTextFont {
        for name in familyNames(stack) {
            let key = name.lowercased()
            switch key {
            case "system-ui", "blinkmacsystemfont", "-apple-system":
                return systemFallbackFont(size: size, weight: weight, italic: italic)
            case "ui-monospace", "sf mono", ".sf ns mono", ".applesystemuifontmonospaced", "monospace":
                return chromeMonospaceFont(size: size, weight: weight, italic: italic)
            case "sans-serif":
                if Locale.preferredLanguages.first?.hasPrefix("ko") == true,
                   let korean = CoreTextFont(name: "Apple SD Gothic Neo", size: size) {
                    return applyWeightAndStyle(korean, weight, italic)
                }
                return systemFallbackFont(size: size, weight: weight, italic: italic)
            case "serif":
                if let serif = CoreTextFont(name: "Times New Roman", size: size) {
                    return applyWeightAndStyle(serif, weight, italic)
                }
            default:
                if let named = CoreTextFont(name: name, size: size) {
                    return applyWeightAndStyle(named, weight, italic)
                }
            }
        }
        return systemFallbackFont(size: size, weight: weight, italic: italic)
    }

    public static func isHangul(_ scalar: UInt32) -> Bool {
        (0xAC00...0xD7AF).contains(scalar) || (0x1100...0x11FF).contains(scalar)
            || (0x3130...0x318F).contains(scalar)
    }

    public static func isHan(_ scalar: UInt32) -> Bool {
        (0x3400...0x4DBF).contains(scalar) || (0x4E00...0x9FFF).contains(scalar)
            || (0x20000...0x2A6DF).contains(scalar)
    }

    public static func usesKoreanFallback(_ character: Character) -> Bool {
        let scalars = character.unicodeScalars.map(\.value)
        if scalars.contains(where: isHangul) { return true }
        return Locale.preferredLanguages.first?.hasPrefix("ko") == true
            && scalars.contains(where: isHan)
    }

    private struct ShapedRun {
        var width: Double = 0
        var ascent: Double = 0
        var descent: Double = 0
        var leading: Double = 0
        var missingGlyphs: Int = 0

        mutating func append(text: String, font: CoreTextFont) {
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
            missingGlyphs += CoreTextMeasure.missingGlyphCount(in: line)
        }
    }

    public static func missingGlyphCount(in line: CTLine) -> Int {
        guard let runs = CTLineGetGlyphRuns(line) as? [CTRun] else { return 0 }
        var missing = 0
        for run in runs {
            let count = CTRunGetGlyphCount(run)
            guard count > 0 else { continue }
            var glyphs = [CGGlyph](repeating: 0, count: count)
            CTRunGetGlyphs(run, CFRange(location: 0, length: count), &glyphs)
            missing += glyphs.reduce(0) { $0 + ($1 == 0 ? 1 : 0) }
        }
        return missing
    }

    public static func missingGlyphCount(text: String, family: String, size: Double, weight: Double, italic: Bool) -> Int {
        segmentedRuns(text: text, family: family, size: size, weight: weight, italic: italic).reduce(0) { total, run in
            let attributed = NSAttributedString(string: run.text, attributes: [.font: run.font])
            return total + missingGlyphCount(in: CTLineCreateWithAttributedString(attributed))
        }
    }

    public static func segmentedRuns(text: String, family: String, size: Double, weight: Double, italic: Bool) -> [(text: String, font: CoreTextFont)] {
        let font = makeFont(family, size, weight, italic)
        let koreanFont = CoreTextFont(name: "Apple SD Gothic Neo", size: size).map {
            applyWeightAndStyle($0, weight, italic)
        }
        var output: [(text: String, font: CoreTextFont)] = []
        var run = ""
        var runUsesKorean = false
        for character in text {
            let useKorean = usesKoreanFallback(character) && koreanFont != nil
            if !run.isEmpty && useKorean != runUsesKorean {
                output.append((run, runUsesKorean ? koreanFont! : font))
                run = ""
            }
            runUsesKorean = useKorean
            run.append(character)
        }
        if !run.isEmpty {
            output.append((run, runUsesKorean ? koreanFont! : font))
        }
        return output
    }

    public static func measureRun(
        text: String,
        family: String,
        size: Double,
        weight: Double,
        italic: Bool,
        letterSpacing: Double
    ) -> CoreTextRunMeasure {
        let font = makeFont(family, size, weight, italic)
        var shaped = ShapedRun()
        for run in segmentedRuns(text: text, family: family, size: size, weight: weight, italic: italic) {
            shaped.append(text: run.text, font: run.font)
        }
        // Blink applies letter-spacing after every typographic character, including the last one.
        shaped.width += letterSpacing * Double(text.count)
        let fontAscent = Double(CTFontGetAscent(font))
        let fontDescent = Double(CTFontGetDescent(font))
        let fontLeading = Double(CTFontGetLeading(font))
        #if canImport(AppKit)
        let displayName = font.displayName ?? ""
        #else
        let displayName = font.familyName
        #endif
        return CoreTextRunMeasure(
            width: shaped.width,
            ascent: shaped.ascent,
            descent: shaped.descent,
            leading: shaped.leading,
            fontAscent: fontAscent,
            fontDescent: fontDescent,
            fontLeading: fontLeading,
            // Blink rounds the shaped ascent and descent independently for line-height: normal.
            // Using the shaped run (rather than only the primary font) preserves CJK fallback metrics.
            normalLineHeight: shaped.ascent.rounded() + shaped.descent.rounded(),
            fontName: font.fontName,
            displayName: displayName,
            missingGlyphs: shaped.missingGlyphs
        )
    }

    public static func attributedString(
        text: String,
        family: String,
        size: Double,
        weight: Double,
        italic: Bool,
        letterSpacing: Double,
        color: CoreTextColor,
        decoration: String? = nil
    ) -> NSAttributedString {
        let output = NSMutableAttributedString()
        for run in segmentedRuns(text: text, family: family, size: size, weight: weight, italic: italic) {
            var attributes: [NSAttributedString.Key: Any] = [
                .font: run.font,
                .foregroundColor: color,
            ]
            if letterSpacing != 0 { attributes[.kern] = letterSpacing }
            if decoration == "underline" { attributes[.underlineStyle] = NSUnderlineStyle.single.rawValue }
            if decoration == "line-through" { attributes[.strikethroughStyle] = NSUnderlineStyle.single.rawValue }
            output.append(NSAttributedString(string: run.text, attributes: attributes))
        }
        return output
    }

    private static func normalizedText(_ text: String, whiteSpace: String) -> String {
        if whiteSpace.hasPrefix("pre") { return text }
        var output = ""
        var pendingSpace = false
        for character in text {
            if character.isWhitespace {
                pendingSpace = true
            } else {
                if pendingSpace && !output.isEmpty { output.append(" ") }
                pendingSpace = false
                output.append(character)
            }
        }
        if pendingSpace && !output.isEmpty { output.append(" ") }
        if text.first?.isWhitespace == true && !output.hasPrefix(" ") {
            output.insert(" ", at: output.startIndex)
        }
        return output
    }

    /// Measure the JSON-lines protocol contract used by `dui layout-boxes`.
    /// The wrapping and normal-line-height composition mirror the Rust harness
    /// composition while every font/shaping decision goes through `measureRun`.
    public static func measureLayoutText(
        text input: String,
        family: String,
        size: Double,
        weight: Double,
        italic: Bool,
        letterSpacing: Double,
        lineHeight explicitLineHeight: Double?,
        whiteSpace: String,
        availableWidth: Double?
    ) -> CoreTextLayoutMeasure {
        guard !input.isEmpty else { return CoreTextLayoutMeasure(width: 0, height: 0, ascent: 0, missingGlyphs: 0) }
        func shaped(_ text: String) -> CoreTextRunMeasure {
            measureRun(text: text, family: family, size: size, weight: weight, italic: italic, letterSpacing: letterSpacing)
        }
        func lineHeight(_ measure: CoreTextRunMeasure) -> Double {
            if explicitLineHeight == nil {
                return measure.normalLineHeight > 0 ? measure.normalLineHeight : max(size * 1.2, size)
            }
            return max(explicitLineHeight ?? size * 1.2, size)
        }

        let preserve = whiteSpace.hasPrefix("pre")
        let nowrap = whiteSpace == "nowrap" || whiteSpace == "pre"
        let normalized = normalizedText(input, whiteSpace: whiteSpace)
        var missingGlyphs = 0

        if nowrap || availableWidth == nil {
            if preserve && normalized.contains("\n") {
                var maxWidth = 0.0
                var ascent = 0.0
                var height = 0.0
                for line in normalized.split(separator: "\n", omittingEmptySubsequences: false).map(String.init) {
                    let measure = shaped(line)
                    maxWidth = max(maxWidth, measure.width)
                    ascent = max(ascent, measure.ascent)
                    height += lineHeight(measure)
                    missingGlyphs += measure.missingGlyphs
                }
                return CoreTextLayoutMeasure(width: maxWidth, height: height, ascent: ascent, missingGlyphs: missingGlyphs)
            }
            let measure = shaped(normalized)
            return CoreTextLayoutMeasure(width: measure.width, height: lineHeight(measure), ascent: measure.ascent, missingGlyphs: measure.missingGlyphs)
        }

        let limit = availableWidth ?? .infinity
        var lines: [String] = []
        for hardLine in normalized.split(separator: "\n", omittingEmptySubsequences: false).map(String.init) {
            var current = ""
            for word in hardLine.split(separator: " ", omittingEmptySubsequences: false).map(String.init) {
                let candidate = current.isEmpty ? word : current + " " + word
                let width = shaped(candidate).width
                if !current.isEmpty && width > limit {
                    lines.append(current)
                    missingGlyphs += 0
                    current = word
                } else {
                    current = candidate
                }
            }
            lines.append(current)
        }
        var maxWidth = 0.0
        var ascent = size * 0.8
        var height = 0.0
        for line in lines {
            let measure = shaped(line)
            maxWidth = max(maxWidth, measure.width)
            ascent = measure.ascent
            height += lineHeight(measure)
            missingGlyphs += measure.missingGlyphs
        }
        return CoreTextLayoutMeasure(width: maxWidth, height: height, ascent: ascent, missingGlyphs: missingGlyphs)
    }
}
