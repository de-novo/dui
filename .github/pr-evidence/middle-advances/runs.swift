import AppKit
import CoreText
import QuartzCore

let output = URL(fileURLWithPath: CommandLine.arguments[1])
let size: CGFloat = 30
let font = NSFont(name: "Courier", size: size)!
let space = CGColorSpace(name: CGColorSpace.sRGB)!
let attrs: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: NSColor.black]
let tokenKey = NSAttributedString.Key("probeMarker")
let marker = CTLineCreateWithAttributedString(NSAttributedString(
    string: "…", attributes: attrs.merging([tokenKey: true]) { _, value in value }))
let sample = "Archive-2026-12-26-incoming-documents-and-attachments-from-the-research-team.pdf"
let repeated = String(repeating: "ab-ab-", count: 20)
let fallback = "a中b" + sample + "文x"
let combining = String(repeating: "a\u{301}bc", count: 40)
typealias Record = [String: Any]

func runs(_ line: CTLine, _ source: NSString) -> [Record] {
    (CTLineGetGlyphRuns(line) as! [CTRun]).map { run in
        let range = CTRunGetStringRange(run)
        let n = CTRunGetGlyphCount(run)
        let style = CTRunGetAttributes(run) as NSDictionary
        let marker = style[tokenKey.rawValue] != nil
        let face = style[kCTFontAttributeName] as! CTFont
        var advances = [CGSize](repeating: .zero, count: n)
        var indices = [CFIndex](repeating: 0, count: n)
        var positions = [CGPoint](repeating: .zero, count: n)
        var glyphs = [CGGlyph](repeating: 0, count: n)
        let all = CFRange(location: 0, length: 0)
        CTRunGetAdvances(run, all, &advances)
        CTRunGetStringIndices(run, all, &indices)
        CTRunGetPositions(run, all, &positions)
        CTRunGetGlyphs(run, all, &glyphs)
        let text = marker ? "…" : source.substring(with: NSRange(location: range.location, length: range.length))
        return ["text": text, "marker": marker, "range": [range.location, range.length],
                "face": CTFontCopyPostScriptName(face) as String, "indices": indices, "glyphs": glyphs,
                "x": positions.map { $0.x }, "advances": advances.map { $0.width },
                "width": CTRunGetTypographicBounds(run, all, nil, nil, nil)]
    }
}

var facts = [Record]()
for (w, h) in [(390,844), (1440,920)] {
    let span = CGFloat(w - 64)
    for (name, text) in [("short","Hpmx I 28"), ("end",sample), ("middle",sample),
                         ("repeated",repeated), ("fallback",fallback), ("combining",combining),
                         ("short-repeat","abababab"), ("short-fallback","a中b文x"),
                         ("short-combining","a\u{301}bcde\u{301}"), ("literal","a…b")] {
        let full = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: attrs))
        let line = CTLineCreateTruncatedLine(full, Double(span), name == "end" ? .end : .middle, marker)!
        let original = runs(full, text as NSString)
        let visible = runs(line, text as NSString)
        let advance = CTLineGetTypographicBounds(line, nil, nil, nil)
        let id = "\(w)-\(name)"
        facts.append(["id": id, "width": w, "height": h, "text": text, "name": name,
                      "original": original, "visible": visible, "advance": advance])
        print(id, advance, visible.map { $0["text"] as! String }.joined())
        for s in [1,2] {
            let g = CGContext(data: nil, width: w*s, height: h*s, bitsPerComponent: 8, bytesPerRow: 0,
                              space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
            g.scaleBy(x: CGFloat(s), y: CGFloat(s))
            g.setFillColor(NSColor.white.cgColor)
            g.fill(CGRect(x: 0, y: 0, width: w, height: h))
            let layer = CATextLayer()
            layer.frame = CGRect(x: 32, y: 80, width: span, height: 52)
            layer.contentsScale = CGFloat(s)
            layer.font = font
            layer.fontSize = size
            layer.string = text
            layer.foregroundColor = NSColor.black.cgColor
            layer.isWrapped = false
            layer.truncationMode = name == "short" ? .none : name == "end" ? .end : .middle
            g.translateBy(x: 32, y: CGFloat(h-80-52))
            layer.render(in: g)
            let png = NSBitmapImageRep(cgImage: g.makeImage()!).representation(using: .png, properties: [:])!
            try png.write(to: output.appendingPathComponent("\(id)-\(s).png"))
        }
    }
}
try JSONSerialization.data(withJSONObject: facts, options: [.sortedKeys])
    .write(to: output.appendingPathComponent("runs.json"))
