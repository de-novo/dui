// Compare actual AppKit drawings on a white bitmap, with no application window.
func attributes(_ effect: String, _ variant: String) throws {
    let text = "海　辺　灯　台"
    var attrs: [NSAttributedString.Key: Any] = [.font: local, .foregroundColor: NSColor.black]
    if effect == "press" && variant != "omitted" {
        attrs[.textEffect] = NSAttributedString.TextEffectStyle.letterpressStyle
    }
    if effect == "baseline" && variant != "omitted" {
        attrs[.baselineOffset] = variant == "up" ? 8 : -8
    }
    if effect == "line" || effect == "strike" {
        let key: NSAttributedString.Key = effect == "line" ? .underlineStyle : .strikethroughStyle
        if variant != "omitted" {
            let style: NSUnderlineStyle = variant == "words" ? [.single, .byWord] : .single
            attrs[key] = style.rawValue
        }
    }
    let storage = NSTextStorage(string: text, attributes: attrs)
    let manager = NSLayoutManager()
    let container = NSTextContainer(size: CGSize(width: 300,height: 120))
    container.lineFragmentPadding = 0
    manager.addTextContainer(container)
    storage.addLayoutManager(manager)
    let glyphs = manager.glyphRange(for: container)
    try render(effect + "-" + variant, ["text":text,"font":local.fontName,"pointSize":23]) { ctx in
        ctx.translateBy(x: 0, y: size.height)
        ctx.scaleBy(x: 1, y: -1)
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: true)
        manager.drawGlyphs(forGlyphRange: glyphs, at: CGPoint(x: 32, y: 40))
        NSGraphicsContext.restoreGraphicsState()
    }
}
for effect in ["line","strike","press","baseline"] {
    for variant in effect == "press" ? ["pressed","omitted"] :
        (effect == "baseline" ? ["up","down","omitted"] : ["plain","words","omitted"]) {
        try attributes(effect, variant)
    }
}
for (name, choice) in [("mini", NSControl.ControlSize.mini),("small", .small),("regular", .regular),
                       ("large", .large),("extraLarge", .extraLarge),("omitted", nil)] {
    let button = NSButton(checkboxWithTitle: "", target: nil, action: nil)
    if let choice { button.controlSize = choice }
    button.state = .on
    button.sizeToFit()
    let r = button.bounds
    // Isolate AppKit's rasterization from the size of the destination page.
    let span = Int(64 * scale)
    let tile = CGContext(data: nil, width: span, height: span, bitsPerComponent: 8,
        bytesPerRow: span * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    tile.scaleBy(x: scale, y: scale)
    tile.setFillColor(CGColor(gray: 1, alpha: 1))
    tile.fill(CGRect(x: 0, y: 0, width: 64, height: 64))
    tile.translateBy(x: 16, y: 48)
    tile.scaleBy(x: 1, y: -1)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(cgContext: tile, flipped: true)
    button.cell!.draw(withFrame: r, in: button)
    NSGraphicsContext.restoreGraphicsState()
    try render("check-" + name, ["size":name,"width":r.width,"height":r.height]) { ctx in
        ctx.interpolationQuality = .none
        ctx.draw(tile.makeImage()!, in: CGRect(x: 16, y: size.height - 88, width: 64, height: 64))
    }
}
