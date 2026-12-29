// Treat baseline distance as an observable, independent of the sampled pixels.
func lineTrial(_ key: String, _ gap: CGFloat?) throws {
    let paragraph = NSMutableParagraphStyle()
    if let gap { paragraph.lineSpacing = gap }
    let text = "港町\n街灯\n夜明け"
    let storage = NSTextStorage(string: text, attributes: [
        .font: local, .foregroundColor: NSColor.black, .paragraphStyle: paragraph
    ])
    let manager = NSLayoutManager()
    manager.usesFontLeading = false
    let box = NSTextContainer(size: CGSize(width: 300, height: 240))
    box.lineFragmentPadding = 0
    manager.addTextContainer(box)
    storage.addLayoutManager(manager)
    let glyphs = manager.glyphRange(for: box)
    var baselines: [CGFloat] = []
    manager.enumerateLineFragments(forGlyphRange: glyphs) { rect, _, _, range, _ in
        baselines.append(rect.minY + manager.location(forGlyphAt: range.location).y)
    }
    precondition(baselines.count == 3)
    try render("lines-" + key, ["baselines":baselines, "leading":local.leading,
                                "face":local.fontName, "size":local.pointSize]) { ctx in
        ctx.translateBy(x: 0, y: size.height)
        ctx.scaleBy(x: 1, y: -1)
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: true)
        manager.drawGlyphs(forGlyphRange: glyphs, at: CGPoint(x: 32, y: 40))
        NSGraphicsContext.restoreGraphicsState()
    }
}

final class Rows: NSObject, NSTableViewDataSource {
    func numberOfRows(in tableView: NSTableView) -> Int { 6 }
}

func rowTrial(_ key: String, _ color: NSColor?) throws {
    let table = NSTableView(frame: CGRect(x: 0, y: 0, width: 240, height: 192))
    table.style = .plain
    table.rowHeight = 32
    table.intercellSpacing = .zero
    table.headerView = nil
    table.backgroundColor = .white
    let source = Rows()
    defer { withExtendedLifetime(source) {} }
    let column = NSTableColumn(identifier: .init("content"))
    column.width = 240
    table.addTableColumn(column)
    table.dataSource = source
    table.reloadData()
    table.layoutSubtreeIfNeeded()
    let frames = (0..<table.numberOfRows).map { table.rect(ofRow: $0) }
    try render("rows-" + key, ["frames":frames.map { [$0.minX,$0.minY,$0.width,$0.height] }]) { ctx in
        NSGraphicsContext.saveGraphicsState()
        ctx.translateBy(x: 32, y: size.height - 40)
        ctx.scaleBy(x: 1, y: -1)
        NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: true)
        for i in 0..<6 {
            let row = NSTableRowView(frame: frames[i])
            table.addSubview(row)
            if !i.isMultiple(of: 2), let color { row.backgroundColor = color }
            else { row.backgroundColor = .white }
            row.drawBackground(in: row.bounds)
            ctx.translateBy(x: 0, y: table.rowHeight)
        }
        NSGraphicsContext.restoreGraphicsState()
    }
}
for (key, gap) in [("given", CGFloat(8)), ("other", 16), ("omitted", nil)] {
    try lineTrial(key,gap)
}
for (key,color) in [("given",blue), ("other", NSColor(srgbRed: 224.0/255, green: 0, blue: 96.0/255, alpha: 1)), ("omitted", nil)] {
    try rowTrial(key,color)
}
