// The Swift host and the GPUI input share authored values only.
let cases = [
    ("plain", "海辺の灯台", local),
    ("column", "海\t辺の灯\t台", local),
    ("invisible", "海\u{200b}辺の灯", local),
    ("combining", "q\u{0301}xt", NSFont(name: "Helvetica", size: 23)!),
    ("rtl", "אבגד", NSFont(name: "ArialHebrew", size: 23)!),
    ("ligature", "fifififi", NSFont(name: "HoeflerText-Regular", size: 23)!)
]
func draw(_ key: String, _ advance: CGFloat?, _ clip: Bool) throws {
    var rows: [[String:Any]] = []
    var objects: [(NSTextStorage,NSLayoutManager,NSRange)] = []
    for (id, text, original) in cases {
        var face = original
        if let advance {
            let descriptor = original.fontDescriptor.addingAttributes([.fixedAdvance: advance])
            face = NSFont(descriptor: descriptor, size: 23)!
            precondition(face.fontDescriptor.object(forKey: .fixedAdvance) as? CGFloat == advance)
        }
        precondition(face.fontName == original.fontName && face.pointSize == 23)
        let paragraph = NSMutableParagraphStyle()
        paragraph.alignment = .left
        paragraph.tabStops = [NSTextTab(textAlignment: .left, location: 61),
                              NSTextTab(textAlignment: .right, location: 238)]
        let storage = NSTextStorage(string: text, attributes: [
            .font: face, .foregroundColor: NSColor.black, .paragraphStyle: paragraph, .ligature: 1
        ])
        let manager = NSLayoutManager()
        manager.usesFontLeading = false
        let box = NSTextContainer(size: CGSize(width: 300, height: 80))
        box.lineFragmentPadding = 0
        manager.addTextContainer(box)
        storage.addLayoutManager(manager)
        let glyphs = manager.glyphRange(for: box)
        let indices = 0..<glyphs.length
        rows.append(["id":id, "face":face.fontName, "family":face.familyName!, "text":text,
                     "width":manager.usedRect(for: box).width,
                     "baseline":manager.location(forGlyphAt: 0).y,
                     "glyphs":indices.map { Int(manager.glyph(at:$0)) },
                     "x":indices.map { manager.location(forGlyphAt:$0).x }])
        objects.append((storage,manager,glyphs))
    }
    try render(key, ["rows":rows]) { ctx in
        ctx.translateBy(x: 0, y: size.height)
        ctx.scaleBy(x: 1, y: -1)
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: true)
        if clip { ctx.clip(to: CGRect(x: 32, y: 40, width: 105, height: 480)) }
        for (i, (_,manager,glyphs)) in objects.enumerated() {
            manager.drawGlyphs(forGlyphRange:glyphs, at:CGPoint(x:32,y:40+i*80))
        }
        NSGraphicsContext.restoreGraphicsState()
    }
}
for (key, value) in [("given", CGFloat(32)), ("other", 40), ("omitted", nil)] {
    try draw(key, value, false)
    try draw(key+"-clip", value, true)
}
