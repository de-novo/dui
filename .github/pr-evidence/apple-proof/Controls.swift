// Compile with the same CARenderer scaffold as the alignment and priority trials.
final class Canvas: NSView {
    override var isFlipped: Bool { true }
}

func siblings(_ group: String, _ amount: CGFloat?, _ parent: Canvas) -> [(String, NSView)] {
    let anchor = NSView(frame: .zero)
    let item = Canvas(frame: CGRect(x: 0, y: 0, width: 80, height: 24))
    if group == "sizes" {
        item.frame.size.width = parent.bounds.width
        item.addSubview(NSView(frame: CGRect(x: 0, y: 0, width: 80, height: 24)))
    }
    parent.addSubview(anchor)
    parent.addSubview(item)
    anchor.translatesAutoresizingMaskIntoConstraints = false
    NSLayoutConstraint.activate([
        anchor.leftAnchor.constraint(equalTo: parent.leftAnchor, constant: 32),
        anchor.topAnchor.constraint(equalTo: parent.topAnchor, constant: 40),
        anchor.widthAnchor.constraint(equalToConstant: 64),
        anchor.heightAnchor.constraint(equalToConstant: 24)
    ])
    if let gap = amount {
        item.translatesAutoresizingMaskIntoConstraints = false
        let fixed = [item.widthAnchor.constraint(equalToConstant: 80),
                     item.heightAnchor.constraint(equalToConstant: 24)]
        switch group {
        case "edges":
            NSLayoutConstraint.activate(fixed + [
                item.leftAnchor.constraint(equalTo: anchor.rightAnchor, constant: gap),
                item.topAnchor.constraint(equalTo: anchor.topAnchor, constant: gap)])
        case "centers":
            NSLayoutConstraint.activate(fixed + [
                item.centerXAnchor.constraint(equalTo: anchor.centerXAnchor, constant: gap),
                item.centerYAnchor.constraint(equalTo: anchor.centerYAnchor, constant: gap + 32)])
        case "sizes":
            NSLayoutConstraint.activate([
                item.leftAnchor.constraint(equalTo: anchor.leftAnchor),
                item.topAnchor.constraint(equalTo: anchor.bottomAnchor, constant: 8),
                item.widthAnchor.constraint(equalTo: anchor.widthAnchor, constant: gap),
                item.heightAnchor.constraint(equalTo: anchor.heightAnchor, constant: gap)])
        default: preconditionFailure()
        }
    }
    parent.layoutSubtreeIfNeeded()
    return [("anchor", anchor), ("target", item)]
}

func layered(_ group: String, _ amount: CGFloat?, _ parent: Canvas) -> [(String, NSView)] {
    let value = amount ?? 0
    let tile = NSView(frame: CGRect(x: group == "left" ? value : 32,
                                    y: group == "top" ? value : 40, width: 80, height: 24))
    parent.addSubview(tile)
    var items: [(String, NSView)] = [("target", tile)]
    if group == "depth" {
        for (i, x) in [32, 80].enumerated() {
            let peer = NSView(frame: CGRect(x: x, y: 32, width: 32, height: 40))
            parent.addSubview(peer)
            items.append(("peer" + String(i), peer))
        }
    }
    return items
}

func record(_ id: String, _ group: String, _ amount: CGFloat?, _ frame: CGRect, _ scale: Int) throws {
    let parent = Canvas(frame: frame)
    let layers = ["depth", "left", "top"].contains(group)
    let items = layers ? layered(group, amount, parent) : siblings(group, amount, parent)
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    let page = CALayer()
    page.frame = frame
    page.backgroundColor = NSColor.white.cgColor
    var boxes: Row = ["case": rectangle(parent.frame)]
    for (i, entry) in items.enumerated() {
        let (key, item) = entry
        precondition(!item.hasAmbiguousLayout && item.window == nil)
        boxes[key] = rectangle(item.frame)
        if let content = item.subviews.first {
            boxes["inner"] = rectangle(item.convert(content.frame, to: parent))
        }
        let layer = CALayer()
        layer.frame = item.frame
        layer.backgroundColor = key == "target" ? blue : NSColor.black.cgColor
        if group == "depth" {
            if i != 0 { layer.zPosition = CGFloat(2 * i - 1) }
            else if let amount { layer.zPosition = amount }
        }
        page.addSublayer(layer)
    }
    let data = render(page, scale)
    try data.write(to: out.appendingPathComponent(id + ".rgba"))
    try JSONSerialization.data(withJSONObject: boxes, options: [.sortedKeys])
        .write(to: out.appendingPathComponent(id + ".json"))
}

let size = CommandLine.arguments.dropFirst(2).map { Int($0)! }
let frame = CGRect(x: 0, y: 0, width: size[0], height: size[1])
for group in ["edges", "centers", "sizes", "depth", "left", "top"] {
    let step: CGFloat = group == "depth" ? 2 : 8
    for (name, n) in [("given", step), ("other", step * (group == "depth" ? 2 : 4)), ("omitted", nil)] {
        try autoreleasepool { try record(group + "-" + name, group, n, frame, size[2]) }
    }
}
