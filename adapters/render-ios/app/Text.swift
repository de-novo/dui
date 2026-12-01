import Foundation
import CoreGraphics
import UIKit

func letterSpacing(style: ComputedStyle, fontSize: Double) -> Double {
    // The caller supplies the environment-aware size through LayoutEngine for most cases. A
    // raw length in px covers fixture text; other units are resolved by measure callers.
    if case .length(let length)? = style.value("letterSpacing"), length.unit == "px" { return length.value }
    if case .number(let value)? = style.value("letterSpacing") { return value }
    return 0
}

func transformedText(_ text: String, style: ComputedStyle) -> String {
    switch style.keyword("textTransform", default: "none") {
    case "uppercase": return text.uppercased()
    case "lowercase": return text.lowercased()
    case "capitalize": return text.capitalized
    default: return text
    }
}

func resolvedLineHeight(style: ComputedStyle, fontSize: Double, parentFontSize: Double) -> Double {
    guard let value = style.value("lineHeight") else { return fontSize * 1.2 }
    switch value {
    case .number(let multiple): return fontSize * multiple
    case .length(let length):
        if length.unit == "px" { return length.value }
        if length.unit == "em" { return length.value * fontSize }
        if length.unit == "percent" { return length.value * fontSize / 100 }
        return length.value
    case .clamp:
        // LayoutEngine resolves clamps when it has the environment. In text-only helper use a
        // bounded numeric interpretation that keeps line layout deterministic.
        return fontSize * 1.2
    default: return fontSize * 1.2
    }
}

func fontFor(style: ComputedStyle, size: Double) -> UIFont {
    let weightValue = style.number("fontWeight", default: 400)
    let weight: UIFont.Weight
    switch weightValue {
    case ..<150: weight = .ultraLight
    case ..<250: weight = .thin
    case ..<350: weight = .light
    case ..<450: weight = .regular
    case ..<550: weight = .medium
    case ..<650: weight = .semibold
    case ..<750: weight = .bold
    case ..<850: weight = .heavy
    default: weight = .black
    }
    var font: UIFont?
    if case .keyword(let families)? = style.value("fontFamily") {
        for rawFamily in families.split(separator: ",") {
            let family = rawFamily.trimmingCharacters(in: .whitespacesAndNewlines).trimmingCharacters(in: CharacterSet(charactersIn: "\"'"))
            switch family.lowercased() {
            case "system", "system-ui", "sans-serif", "-apple-system":
                font = UIFont.systemFont(ofSize: size, weight: weight)
            case "serif":
                font = UIFont(name: "Times New Roman", size: size) ?? UIFont.systemFont(ofSize: size, weight: weight)
            case "monospace":
                font = UIFont(name: "Courier", size: size) ?? UIFont.monospacedSystemFont(ofSize: size, weight: weight)
            default:
                if let named = UIFont(name: family, size: size) { font = named }
            }
            if font != nil { break }
        }
    }
    if font == nil { font = UIFont.systemFont(ofSize: size, weight: weight) }
    if style.keyword("fontStyle", default: "normal") == "italic", let base = font {
        if let descriptor = base.fontDescriptor.withSymbolicTraits(base.fontDescriptor.symbolicTraits.union(.traitItalic)) {
            font = UIFont(descriptor: descriptor, size: size)
        }
    }
    return font ?? UIFont.systemFont(ofSize: size, weight: weight)
}

func measureText(_ text: String, font: UIFont, letterSpacing: Double) -> CGSize {
    let attributes: [NSAttributedString.Key: Any] = [.font: font, .kern: letterSpacing]
    let size = NSAttributedString(string: text, attributes: attributes).size()
    return CGSize(width: ceil(size.width * 1000) / 1000, height: ceil(size.height * 1000) / 1000)
}

func splitLines(_ text: String, style: ComputedStyle, font: UIFont, widthLimit: Double?, letterSpacing: Double) -> [String] {
    let mode = style.keyword("whiteSpace", default: "normal")
    let hardLines: [String]
    var preserveSpaces = false
    var wrap = true
    switch mode {
    case "pre":
        hardLines = text.components(separatedBy: "\n")
        preserveSpaces = true
        wrap = false
    case "pre-wrap", "break-spaces":
        hardLines = text.components(separatedBy: "\n")
        preserveSpaces = true
    case "pre-line":
        hardLines = text.components(separatedBy: "\n")
    case "nowrap":
        hardLines = [text.replacingOccurrences(of: "\n", with: " ")]
        wrap = false
    default:
        hardLines = [text.replacingOccurrences(of: "\n", with: " ")]
    }
    var result: [String] = []
    for hardLine in hardLines {
        let line = preserveSpaces ? hardLine : hardLine.replacingOccurrences(of: " +", with: " ", options: .regularExpression).trimmingCharacters(in: .whitespaces)
        if !wrap || widthLimit == nil || measureText(line, font: font, letterSpacing: letterSpacing).width <= (widthLimit ?? 0) {
            result.append(line)
            continue
        }
        var current = ""
        for word in line.split(separator: " ", omittingEmptySubsequences: false).map(String.init) {
            let candidate = current.isEmpty ? word : current + " " + word
            if !current.isEmpty && measureText(candidate, font: font, letterSpacing: letterSpacing).width > (widthLimit ?? 0) {
                result.append(current)
                current = word
            } else {
                current = candidate
            }
        }
        if !current.isEmpty { result.append(current) }
    }
    return result.isEmpty ? [""] : result
}

extension LayoutEngine {
    @discardableResult
    func layoutTextRuns(in box: RenderBox, text: String, width: Double, parentFontSize: Double) -> Double {
        let style = box.style
        let fontSize = self.fontSize(for: style, parentSize: parentFontSize)
        let font = fontFor(style: style, size: fontSize)
        let spacingValue = style.length("letterSpacing", percentBase: fontSize, environment: environment, fontSize: fontSize, emBase: fontSize) ?? letterSpacing(style: style, fontSize: fontSize)
        let transformed = transformedText(text, style: style)
        let lineHeightValue: Double
        if let value = style.value("lineHeight") {
            switch value {
            case .number(let multiple): lineHeightValue = fontSize * multiple
            default:
                lineHeightValue = resolveLengthValue(value, context: LengthContext(viewport: environment.size, fontScale: environment.resolvedFontScale, fontSize: fontSize, emBase: fontSize, percentBase: fontSize)) ?? fontSize * 1.2
            }
        } else { lineHeightValue = fontSize * 1.2 }
        let extraLineSpacing = style.length("lineSpacing", percentBase: lineHeightValue, environment: environment, fontSize: fontSize, emBase: fontSize) ?? 0
        let lines = splitLines(transformed, style: style, font: font, widthLimit: width, letterSpacing: spacingValue)
        let alignment = style.keyword("textAlign", default: style.writingDirection == "rtl" ? "end" : "start")
        var y = box.contentRect.minY
        if box.frame.height == 0 { y = box.frame.minY + box.border.top + box.padding.top }
        box.textRuns.removeAll()
        for (index, line) in lines.enumerated() {
            let measured = measureText(line, font: font, letterSpacing: spacingValue)
            var x = box.contentRect.minX
            if box.frame.height == 0 { x = box.frame.minX + box.border.left + paddingLeftForText(box) }
            let free = max(0, width - measured.width)
            switch alignment {
            case "center": x += free / 2
            case "end": x += style.writingDirection == "rtl" ? 0 : free
            case "right": x += free
            case "left": x += 0
            case "justify": x += 0
            default: x += style.writingDirection == "rtl" ? free : 0
            }
            let frame = CGRect(x: x, y: y, width: measured.width, height: lineHeightValue)
            box.textRuns.append(TextRun(text: line, frame: frame, lineIndex: index, baseline: y + font.ascender + (lineHeightValue - font.ascender + font.descender) / 2))
            y += lineHeightValue + (index == lines.count - 1 ? 0 : extraLineSpacing)
        }
        return y - (box.frame.minY + box.border.top + box.padding.top)
    }

    private func paddingLeftForText(_ box: RenderBox) -> Double { box.padding.left }
}
