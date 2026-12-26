// A custom anchored overlay, not a system popover. Required edge clearance
// wins over the preferred center. Auto Layout alone computes the result.
final class Pane: NSView {
    override var isFlipped: Bool { true }
}
let dims = CommandLine.arguments.dropFirst(2).prefix(3).map { Int($0)! }
let frame = CGRect(x: 0, y: 0, width: dims[0], height: dims[1])

func pin(_ anchor: NSView, _ popup: NSView, to root: NSView, side: String, room: CGFloat?) {
    let horizontal = side == "Left" || side == "Right"
    let center = horizontal ? popup.centerXAnchor.constraint(equalTo: anchor.centerXAnchor)
        : popup.centerYAnchor.constraint(equalTo: anchor.centerYAnchor)
    center.priority = .defaultHigh
    let offset = room ?? 0
    NSLayoutConstraint.activate([
        center,
        horizontal ? popup.topAnchor.constraint(equalTo: anchor.bottomAnchor)
                   : popup.leftAnchor.constraint(equalTo: anchor.rightAnchor),
        popup.leftAnchor.constraint(greaterThanOrEqualTo: root.leftAnchor, constant: side == "Left" ? offset : 0),
        popup.topAnchor.constraint(greaterThanOrEqualTo: root.topAnchor, constant: side == "Top" ? offset : 0),
        popup.rightAnchor.constraint(lessThanOrEqualTo: root.rightAnchor, constant: side == "Right" ? -offset : 0),
        popup.bottomAnchor.constraint(lessThanOrEqualTo: root.bottomAnchor, constant: side == "Bottom" ? -offset : 0)
    ])
}

func position(_ anchor: NSView, _ popup: NSView, in root: NSView, placement: String) {
    switch placement {
    case "omitted", "auto":
        NSLayoutConstraint.activate([popup.leadingAnchor.constraint(equalTo: root.leadingAnchor),
                                     popup.topAnchor.constraint(equalTo: root.topAnchor)])
    case "over":
        NSLayoutConstraint.activate([popup.leadingAnchor.constraint(equalTo: anchor.leadingAnchor),
                                     popup.topAnchor.constraint(equalTo: anchor.topAnchor)])
    case "bottom":
        NSLayoutConstraint.activate([popup.centerXAnchor.constraint(equalTo: anchor.centerXAnchor),
                                     popup.topAnchor.constraint(equalTo: anchor.bottomAnchor)])
    case "start", "end":
        let edge = placement == "start" ? popup.trailingAnchor.constraint(equalTo: anchor.leadingAnchor)
            : popup.leadingAnchor.constraint(equalTo: anchor.trailingAnchor)
        NSLayoutConstraint.activate([edge, popup.centerYAnchor.constraint(equalTo: anchor.centerYAnchor)])
    default: preconditionFailure()
    }
}

func save(_ rtl: Bool, _ key: String, _ side: String? = nil, _ room: CGFloat? = nil) throws {
    let canvas = Pane(frame: frame)
    let root = Control(frame: frame)
    canvas.addSubview(root)
    root.translatesAutoresizingMaskIntoConstraints = false
    NSLayoutConstraint.activate([
        root.leftAnchor.constraint(equalTo: canvas.leftAnchor),
        root.topAnchor.constraint(equalTo: canvas.topAnchor),
        root.widthAnchor.constraint(equalToConstant: frame.width),
        root.heightAnchor.constraint(equalToConstant: frame.height)
    ])
    let anchor = Pane(frame: .zero), popup = Control(frame: .zero)
    let faces = [font(root, 18), font(popup, 23)]
    for view in [root, anchor, popup] {
        view.userInterfaceLayoutDirection = rtl ? .rightToLeft : .leftToRight
    }
    root.addSubview(anchor)
    root.addSubview(popup)
    anchor.translatesAutoresizingMaskIntoConstraints = false
    popup.translatesAutoresizingMaskIntoConstraints = false
    let x = side == "Left" ? 0 : side == "Right" ? frame.width - 24 : 160
    let y = side == "Top" ? 0 : side == "Bottom" ? frame.height - 24 : 160
    NSLayoutConstraint.activate([
        anchor.leftAnchor.constraint(equalTo: root.leftAnchor, constant: x),
        anchor.topAnchor.constraint(equalTo: root.topAnchor, constant: y),
        anchor.widthAnchor.constraint(equalToConstant: 24),
        anchor.heightAnchor.constraint(equalToConstant: 24),
        popup.widthAnchor.constraint(equalToConstant: 96),
        popup.heightAnchor.constraint(equalToConstant: 64)
    ])
    if let side { pin(anchor, popup, to: root, side: side, room: room) }
    else { position(anchor, popup, in: root, placement: key) }
    canvas.layoutSubtreeIfNeeded()
    precondition(root.frame == frame)
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    let page = CALayer()
    page.frame = frame
    page.backgroundColor = NSColor.white.cgColor
    for item in [anchor, popup] {
        precondition(item.window == nil && !item.hasAmbiguousLayout)
        let layer = CALayer()
        layer.frame = item.frame
        layer.backgroundColor = item === popup ? blue : NSColor.black.cgColor
        page.addSublayer(layer)
    }
    let output = (rtl ? "rtl-" : "ltr-") + (side ?? "place") + "-" + key
    let bytes = render(page, dims[2])
    try JSONSerialization.data(withJSONObject: faces, options: [.sortedKeys])
        .write(to: out.appendingPathComponent(output + ".fonts"))
    let boxes = ["case": rectangle(frame), "anchor": rectangle(anchor.frame), "panel": rectangle(popup.frame)]
    try JSONSerialization.data(withJSONObject: boxes, options: [.sortedKeys])
        .write(to: out.appendingPathComponent(output + ".json"))
    try bytes.write(to: out.appendingPathComponent(output + ".rgba"))
}

let rtl = CommandLine.arguments[5] == "rtl"
for key in ["omitted", "auto", "start", "end", "over", "bottom"] {
    try autoreleasepool { try save(rtl, key) }
}
for side in ["Top", "Bottom", "Left", "Right"] {
    for (key, room) in [("given", CGFloat(40)), ("other", 60), ("omitted", nil)] {
        try autoreleasepool { try save(rtl, key, side, room) }
    }
}
