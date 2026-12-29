// Compiled with the offscreen CARenderer and color constants from apple-metrics.
class Surface: NSView {
    override var isFlipped: Bool { true }
}

final class Tile: Surface {
    let content = NSView(frame: CGRect(x: 0, y: 0, width: 80, height: 24))
    override var intrinsicContentSize: NSSize { content.frame.size }
}

func placement(_ id: String, _ property: String, _ amount: Int?, _ frame: CGRect, _ scale: Int) throws {
    let parent = Surface(frame: frame)
    var items = [Tile]()
    var boxes: Row = ["case": rectangle(parent.frame)]
    let position = property == "edgeConstraint"
    let hugging = property.hasPrefix("contentHugging")
    let vertical = property.hasSuffix("Y")
    let axis: NSLayoutConstraint.Orientation = vertical ? .vertical : .horizontal
    let natural = vertical ? NSSize(width: 24, height: 80) : NSSize(width: 80, height: 24)
    var priorities = [Float]()
    for i in 0..<(position ? 1 : 2) {
        let item = Tile(frame: CGRect(origin: .zero, size: natural))
        item.content.frame = item.bounds
        item.addSubview(item.content)
        items.append(item)
        parent.addSubview(item)
        if position && amount == nil { continue }
        item.translatesAutoresizingMaskIntoConstraints = false
        let x = position ? amount! : 32 + (vertical ? 48 * i : 0)
        let y = position ? x + 8 : 40 + (vertical ? 0 : 48 * i)
        let length = vertical ? item.heightAnchor : item.widthAnchor
        let cross = vertical ? item.widthAnchor : item.heightAnchor
        let constraint = length.constraint(equalToConstant: position ? natural.width : (hugging ? 120 : 40))
        if !position {
            constraint.priority = .init(rawValue: Float((hugging ? 300 : 500) + 200 * i))
            if let amount {
                let p = NSLayoutConstraint.Priority(rawValue: Float(amount))
                if hugging { item.setContentHuggingPriority(p, for: axis) }
                else { item.setContentCompressionResistancePriority(p, for: axis) }
            }
            let actual = hugging ? item.contentHuggingPriority(for: axis)
                : item.contentCompressionResistancePriority(for: axis)
            priorities.append(actual.rawValue)
        }
        NSLayoutConstraint.activate([
            item.leftAnchor.constraint(equalTo: parent.leftAnchor, constant: CGFloat(x)),
            item.topAnchor.constraint(equalTo: parent.topAnchor, constant: CGFloat(y)),
            cross.constraint(equalToConstant: 24), constraint,
        ])
    }
    parent.layoutSubtreeIfNeeded()
    precondition(parent.window == nil)
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    let page = CALayer()
    page.frame = frame
    page.backgroundColor = NSColor.white.cgColor
    for (i, item) in items.enumerated() {
        precondition(!item.hasAmbiguousLayout && item.window == nil)
        let key = "case.\(i)"
        boxes[key] = rectangle(item.frame)
        boxes[key + ".0"] = rectangle(item.convert(item.content.frame, to: parent))
        let layer = CALayer()
        layer.frame = item.frame
        layer.backgroundColor = blue
        page.addSublayer(layer)
    }
    let bytes = render(page, scale)
    let row: Row = ["boxes": boxes, "priority": priorities]
    try bytes.write(to: out.appendingPathComponent(id + ".rgba"))
    try JSONSerialization.data(withJSONObject: row, options: [.sortedKeys])
        .write(to: out.appendingPathComponent(id + ".json"))
}

let size = CommandLine.arguments.dropFirst(2).prefix(3).map { Int($0)! }
let frame = CGRect(x: 0, y: 0, width: size[0], height: size[1])
for (property, given, other) in [
    ("contentHuggingX", 400, 600), ("contentResistanceX", 600, 400),
    ("contentHuggingY", 400, 600), ("contentResistanceY", 600, 400), ("edgeConstraint", 32, 64)
] {
    for (name, amount) in [("given", given), ("other", other), ("omitted", nil)] {
        try autoreleasepool { try placement(property + "-" + name, property, amount, frame, size[2]) }
    }
}
