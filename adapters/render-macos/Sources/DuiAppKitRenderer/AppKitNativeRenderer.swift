import AppKit
import DuiMacModel

private struct RenderedNode {
    var id: String
    var view: NSView
    var style: NativeResolvedStyle
    var intrinsic: Bool
}

private struct EdgeValues {
    var top = 0.0
    var right = 0.0
    var bottom = 0.0
    var left = 0.0
    var horizontal: Double { left + right }
    var vertical: Double { top + bottom }
}

private class DuiBoxView: NSView {
    var fill: RGBAColor?
    var fillLayers: StyleValue?
    var radii = CornerRadii()
    var borders = BorderEdges()
    var dotColor: RGBAColor?
    var dotRadius = 1.0
    var tileWidth = 8.0
    var tileHeight = 8.0

    override var isFlipped: Bool { true }
    override var isOpaque: Bool { false }

    override func draw(_ dirtyRect: NSRect) {
        let rect = bounds
        guard rect.width > 0, rect.height > 0 else { return }
        let shape = bezierPath(rect: rect, radii: radii)
        if let fill {
            fill.nsColor.setFill()
            shape.fill()
        }
        if fillLayers != nil {
            shape.addClip()
            if let context = NSGraphicsContext.current?.cgContext {
                DuiFillLayers.draw(fillLayers, in: rect, context: context)
            }
        }
        if fillLayers == nil, let dotColor, tileWidth > 0, tileHeight > 0, dotRadius > 0 {
            dotColor.nsColor.setFill()
            var y = rect.minY + tileHeight / 2
            while y < rect.maxY {
                var x = rect.minX + tileWidth / 2
                while x < rect.maxX {
                    NSBezierPath(ovalIn: CGRect(x: x - dotRadius, y: y - dotRadius, width: dotRadius * 2, height: dotRadius * 2)).fill()
                    x += tileWidth
                }
                y += tileHeight
            }
        }
        drawBorders(in: rect)
    }

    private func drawBorders(in rect: CGRect) {
        func stroke(_ edge: BorderEdge, _ from: CGPoint, _ to: CGPoint) {
            guard !["none", "hidden"].contains(edge.style) else { return }
            let path = NSBezierPath()
            path.lineWidth = max(0.5, edge.width)
            path.move(to: from)
            path.line(to: to)
            switch edge.style {
            case "dashed": path.setLineDash([edge.width * 3, edge.width * 2], count: 2, phase: 0)
            case "dotted": path.setLineDash([0.1, edge.width * 1.7], count: 2, phase: 0)
            default: break
            }
            edge.color.nsColor.setStroke()
            path.stroke()
        }
        if let edge = borders.top { stroke(edge, CGPoint(x: rect.minX, y: rect.minY + edge.width / 2), CGPoint(x: rect.maxX, y: rect.minY + edge.width / 2)) }
        if let edge = borders.right { stroke(edge, CGPoint(x: rect.maxX - edge.width / 2, y: rect.minY), CGPoint(x: rect.maxX - edge.width / 2, y: rect.maxY)) }
        if let edge = borders.bottom { stroke(edge, CGPoint(x: rect.minX, y: rect.maxY - edge.width / 2), CGPoint(x: rect.maxX, y: rect.maxY - edge.width / 2)) }
        if let edge = borders.left { stroke(edge, CGPoint(x: rect.minX + edge.width / 2, y: rect.minY), CGPoint(x: rect.minX + edge.width / 2, y: rect.maxY)) }
    }
}

private func bezierPath(rect: CGRect, radii: CornerRadii) -> NSBezierPath {
    let tl = min(radii.topLeft, min(rect.width, rect.height) / 2)
    let tr = min(radii.topRight, min(rect.width, rect.height) / 2)
    let br = min(radii.bottomRight, min(rect.width, rect.height) / 2)
    let bl = min(radii.bottomLeft, min(rect.width, rect.height) / 2)
    if tl == tr, tr == br, br == bl {
        if tl == 0 { return NSBezierPath(rect: rect) }
        return NSBezierPath(roundedRect: rect, xRadius: tl, yRadius: tl)
    }
    let path = NSBezierPath()
    let k = 0.5522847498
    path.move(to: CGPoint(x: rect.minX + tl, y: rect.minY))
    path.line(to: CGPoint(x: rect.maxX - tr, y: rect.minY))
    if tr > 0 { path.curve(to: CGPoint(x: rect.maxX, y: rect.minY + tr), controlPoint1: CGPoint(x: rect.maxX - tr + tr * k, y: rect.minY), controlPoint2: CGPoint(x: rect.maxX, y: rect.minY + tr - tr * k)) }
    path.line(to: CGPoint(x: rect.maxX, y: rect.maxY - br))
    if br > 0 { path.curve(to: CGPoint(x: rect.maxX - br, y: rect.maxY), controlPoint1: CGPoint(x: rect.maxX, y: rect.maxY - br + br * k), controlPoint2: CGPoint(x: rect.maxX - br + br * k, y: rect.maxY)) }
    path.line(to: CGPoint(x: rect.minX + bl, y: rect.maxY))
    if bl > 0 { path.curve(to: CGPoint(x: rect.minX, y: rect.maxY - bl), controlPoint1: CGPoint(x: rect.minX + bl - bl * k, y: rect.maxY), controlPoint2: CGPoint(x: rect.minX, y: rect.maxY - bl + bl * k)) }
    path.line(to: CGPoint(x: rect.minX, y: rect.minY + tl))
    if tl > 0 { path.curve(to: CGPoint(x: rect.minX + tl, y: rect.minY), controlPoint1: CGPoint(x: rect.minX + tl - tl * k, y: rect.minY), controlPoint2: CGPoint(x: rect.minX + tl - tl * k, y: rect.minY)) }
    path.close()
    return path
}

private final class DuiElementView: DuiBoxView {
    let contentGuide = NSLayoutGuide()
    private var guideConstraints: [NSLayoutConstraint] = []

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        translatesAutoresizingMaskIntoConstraints = false
        addLayoutGuide(contentGuide)
    }

    required init?(coder: NSCoder) { nil }

    func installContent(_ content: NSView, insets: EdgeValues, contentDrivenHeight: Bool) {
        NSLayoutConstraint.deactivate(guideConstraints)
        guideConstraints = [
            contentGuide.leadingAnchor.constraint(equalTo: leadingAnchor, constant: insets.left),
            contentGuide.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -insets.right),
            contentGuide.topAnchor.constraint(equalTo: topAnchor, constant: insets.top),
            contentGuide.bottomAnchor.constraint(equalTo: bottomAnchor, constant: -insets.bottom),
        ]
        NSLayoutConstraint.activate(guideConstraints)
        addSubview(content)
        content.translatesAutoresizingMaskIntoConstraints = false
        var constraints = [
            content.leadingAnchor.constraint(equalTo: contentGuide.leadingAnchor),
            content.trailingAnchor.constraint(equalTo: contentGuide.trailingAnchor),
            content.topAnchor.constraint(equalTo: contentGuide.topAnchor),
        ]
        let bottom = content.bottomAnchor.constraint(equalTo: contentGuide.bottomAnchor)
        let fillExplicitHeight = !contentDrivenHeight && (content is DuiFlexContainerView || content is NSGridView)
        bottom.priority = (contentDrivenHeight || fillExplicitHeight) ? .defaultHigh : NSLayoutConstraint.Priority(250)
        constraints.append(bottom)
        NSLayoutConstraint.activate(constraints)
    }
}


private final class DuiSVGMeasurementView: NSView {
    override var isFlipped: Bool { true }
    override var isOpaque: Bool { false }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
}

private final class DuiSVGContentView: NSView {
    let document: DuiSVGDocument
    let image: NSImage?
    var measurementViews: [String: NSView] = [:]

    init(document: DuiSVGDocument) {
        self.document = document
        image = NSImage(data: Data(document.xml.utf8))
        super.init(frame: .zero)
        translatesAutoresizingMaskIntoConstraints = false
        for (id, _) in document.childFrames {
            let child = DuiSVGMeasurementView()
            child.alphaValue = 0
            addSubview(child)
            measurementViews[id] = child
        }
    }

    required init?(coder: NSCoder) { nil }
    override var isFlipped: Bool { true }
    override var isOpaque: Bool { false }
    override var intrinsicContentSize: NSSize { document.intrinsicSize }

    override func layout() {
        super.layout()
        let base = document.intrinsicSize
        guard base.width > 0, base.height > 0, bounds.width > 0, bounds.height > 0 else { return }
        let scale = min(bounds.width / base.width, bounds.height / base.height)
        let ox = (bounds.width - base.width * scale) / 2
        let oy = (bounds.height - base.height * scale) / 2
        for (id, rect) in document.childFrames {
            measurementViews[id]?.frame = CGRect(x: ox + rect.minX * scale, y: oy + rect.minY * scale, width: rect.width * scale, height: rect.height * scale)
        }
    }

    override func draw(_ dirtyRect: NSRect) {
        guard let image else { return }
        image.draw(in: bounds, from: .zero, operation: .sourceOver, fraction: 1, respectFlipped: true, hints: nil)
    }
}

private final class DuiUnresolvedOverlayView: NSView {
    override var isFlipped: Bool { true }
    override var isOpaque: Bool { false }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func draw(_ dirtyRect: NSRect) {
        let path = NSBezierPath(rect: bounds.insetBy(dx: 0.5, dy: 0.5))
        path.lineWidth = 1
        path.setLineDash([3, 2], count: 2, phase: 0)
        RGBAColor(hex: "#d97706")!.nsColor.setStroke()
        path.stroke()
    }
}

private final class DuiBadgeView: NSView {
    var count = 0
    override var isFlipped: Bool { true }
    override var isOpaque: Bool { false }
    override var intrinsicContentSize: NSSize { NSSize(width: max(14, String(count).count * 6 + 8), height: 13) }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func draw(_ dirtyRect: NSRect) {
        RGBAColor(hex: "#fff7ed")!.nsColor.setFill()
        bounds.fill()
        let path = NSBezierPath(rect: bounds.insetBy(dx: 0.5, dy: 0.5))
        path.lineWidth = 1
        path.setLineDash([2, 1], count: 2, phase: 0)
        RGBAColor(hex: "#d97706")!.nsColor.setStroke()
        path.stroke()
        let attrs: [NSAttributedString.Key: Any] = [
            .font: NSFont.monospacedSystemFont(ofSize: 9, weight: .regular),
            .foregroundColor: RGBAColor(hex: "#9a3412")!.nsColor,
        ]
        NSAttributedString(string: "!\(count)", attributes: attrs).draw(at: CGPoint(x: 3, y: 1))
    }
}

private final class DuiPlaceholderView: NSView {
    let reason: String
    let subject: String
    let dark: Bool
    private let ink: NSColor
    private let border: NSColor
    private let fill: NSColor
    private let hatch: NSColor
    private let reasonSize: NSSize

    init(reason: String, subject: String = "placeholder", dark: Bool = false) {
        self.reason = reason
        self.subject = subject.isEmpty ? "placeholder" : subject
        self.dark = dark
        ink = RGBAColor(hex: dark ? "#d4d4d4" : "#525252")!.nsColor
        border = RGBAColor(hex: dark ? "#707070" : "#737373")!.nsColor
        fill = RGBAColor(hex: dark ? "#242424" : "#f5f5f5")!.nsColor
        hatch = NSColor(calibratedWhite: dark ? 1 : 0, alpha: dark ? 0.055 : 0.045)
        let font = NSFont.monospacedSystemFont(ofSize: 11, weight: .regular)
        let measured = (reason as NSString).size(withAttributes: [.font: font])
        reasonSize = NSSize(width: ceil(measured.width) + 10, height: 19.4)
        super.init(frame: .zero)
        translatesAutoresizingMaskIntoConstraints = false
        setAccessibilityLabel("Unknown placeholder: \(self.subject)")
        setAccessibilityHelp(reason)
    }

    required init?(coder: NSCoder) { nil }
    override var isFlipped: Bool { true }
    override var isOpaque: Bool { false }
    override var intrinsicContentSize: NSSize { reasonSize }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    override func draw(_ dirtyRect: NSRect) {
        let rect = bounds
        fill.setFill()
        rect.fill()
        hatch.setStroke()
        let hatchPath = NSBezierPath()
        hatchPath.lineWidth = 1
        var x = rect.minX - rect.height
        while x < rect.maxX {
            hatchPath.move(to: CGPoint(x: x, y: rect.maxY))
            hatchPath.line(to: CGPoint(x: x + rect.height, y: rect.minY))
            x += 6
        }
        hatchPath.stroke()
        let outline = NSBezierPath(roundedRect: rect.insetBy(dx: 0.5, dy: 0.5), xRadius: 3, yRadius: 3)
        outline.lineWidth = 1
        outline.setLineDash([3, 2], count: 2, phase: 0)
        border.setStroke()
        outline.stroke()

        let glyphRect = CGRect(x: 5, y: floor((rect.height - 12) / 2), width: 12, height: 12)
        let glyphPath = NSBezierPath(ovalIn: glyphRect)
        glyphPath.lineWidth = 1
        glyphPath.setLineDash([2, 1], count: 2, phase: 0)
        ink.setStroke()
        glyphPath.stroke()
        let glyphAttributes: [NSAttributedString.Key: Any] = [
            .font: NSFont.monospacedSystemFont(ofSize: 9, weight: .regular),
            .foregroundColor: ink.withAlphaComponent(0.82),
        ]
        let question = NSAttributedString(string: "?", attributes: glyphAttributes)
        let qsize = question.size()
        question.draw(at: CGPoint(x: glyphRect.midX - qsize.width / 2, y: glyphRect.midY - qsize.height / 2 - 1))

        let font = NSFont.monospacedSystemFont(ofSize: 11, weight: .regular)
        let paragraph = NSMutableParagraphStyle()
        paragraph.lineBreakMode = .byTruncatingTail
        let attributes: [NSAttributedString.Key: Any] = [
            .font: font,
            .foregroundColor: ink,
            .paragraphStyle: paragraph,
        ]
        let textRect = CGRect(x: glyphRect.maxX + 3, y: 1, width: max(0, rect.width - glyphRect.maxX - 7), height: rect.height - 2)
        NSAttributedString(string: subject, attributes: attributes).draw(in: textRect)
    }
}

private final class DuiTextView: NSTextField {
    override var isFlipped: Bool { true }

    override func layout() {
        super.layout()
        if preferredMaxLayoutWidth != bounds.width {
            preferredMaxLayoutWidth = bounds.width
            invalidateIntrinsicContentSize()
        }
    }
}

private final class DuiSpacerView: NSView {
    override var intrinsicContentSize: NSSize { .zero }
}

private final class DuiFlexContainerView: NSView {
    struct Child {
        var view: NSView
        var style: NativeResolvedStyle
    }

    var horizontal = false
    var wrapping = false
    var gap = 0.0
    var crossGap = 0.0
    var justify = "start"
    var align = "stretch"
    var alignContent = "stretch"
    var children: [Child] = []
    private var stretchedConstraints: [NSLayoutConstraint] = []

    override var isFlipped: Bool { true }

    override func layout() {
        super.layout()
        layoutChildren(in: bounds.size)
    }

    override var intrinsicContentSize: NSSize {
        measuredSize(width: bounds.width > 0 ? bounds.width : nil)
    }

    private func measure(_ child: Child, crossLimit: CGFloat?) -> CGSize {
        var size = child.view.fittingSize
        if size.width <= 0 { size.width = child.view.intrinsicContentSize.width }
        if size.height <= 0 { size.height = child.view.intrinsicContentSize.height }
        if size.width < 0 || size.width > 100000 { size.width = crossLimit ?? 0 }
        if size.height < 0 || size.height > 100000 { size.height = 0 }
        if let basis = number(child.style, "flexBasis") {
            if horizontal { size.width = basis } else { size.height = basis }
        }
        return CGSize(width: max(0, size.width), height: max(0, size.height))
    }

    private func number(_ style: NativeResolvedStyle, _ property: String) -> CGFloat? {
        if case .number(let value) = style.values[property] { return CGFloat(value) }
        if case .length(let length) = style.values[property], length.unit == "px" { return CGFloat(length.value) }
        return nil
    }

    private func margins(_ style: NativeResolvedStyle) -> (mainStart: CGFloat, mainEnd: CGFloat, crossStart: CGFloat, crossEnd: CGFloat) {
        func px(_ property: String) -> CGFloat {
            if case .length(let length) = style.values[property], length.unit == "px" { return CGFloat(length.value) }
            return 0
        }
        return horizontal
            ? (px("marginStart"), px("marginEnd"), px("marginTop"), px("marginBottom"))
            : (px("marginTop"), px("marginBottom"), px("marginStart"), px("marginEnd"))
    }

    private func layoutChildren(in size: CGSize) {
        NSLayoutConstraint.deactivate(stretchedConstraints)
        stretchedConstraints.removeAll()
        let horizontal = self.horizontal
        let availableMain = horizontal ? size.width : size.height
        let availableCross = horizontal ? size.height : size.width
        typealias Margins = (mainStart: CGFloat, mainEnd: CGFloat, crossStart: CGFloat, crossEnd: CGFloat)
        typealias LineItem = (child: Child, size: CGSize, margins: Margins, main: CGFloat)
        struct Line {
            var items: [LineItem]
            var cross: CGFloat
        }

        var lines: [Line] = []
        var currentItems: [LineItem] = []
        var currentMain: CGFloat = 0
        var currentCross: CGFloat = 0

        for child in children {
            var measured = measure(child, crossLimit: availableCross)
            let m = margins(child.style)
            var main = horizontal ? measured.width : measured.height
            if let basis = number(child.style, "flexBasis") {
                main = basis
                if horizontal { measured.width = basis } else { measured.height = basis }
            }
            let needed = main + m.mainStart + m.mainEnd + (currentItems.isEmpty ? 0 : gap)
            if wrapping, !currentItems.isEmpty, currentMain + needed > availableMain {
                lines.append(Line(items: currentItems, cross: currentCross))
                currentItems = []
                currentMain = 0
                currentCross = 0
            }
            let step = main + m.mainStart + m.mainEnd + (currentItems.isEmpty ? 0 : gap)
            currentItems.append((child, measured, m, main))
            currentMain += step
            currentCross = max(currentCross, (horizontal ? measured.height : measured.width) + m.crossStart + m.crossEnd)
        }
        if !currentItems.isEmpty {
            lines.append(Line(items: currentItems, cross: currentCross))
        }
        guard !lines.isEmpty else { return }

        let naturalCross = lines.reduce(CGFloat(0)) { $0 + $1.cross } + crossGap * CGFloat(max(0, lines.count - 1))
        let freeCross = max(0, availableCross - naturalCross)
        var lineCross: CGFloat = 0
        var distributedCrossGap = crossGap
        var lineCrossSizes = lines.map(\.cross)
        if !wrapping, lines.count == 1, availableCross > 0 {
            lineCrossSizes[0] = max(lines[0].cross, availableCross)
        } else if freeCross > 0 {
            switch alignContent {
            case "center":
                lineCross = freeCross / 2
            case "end":
                lineCross = freeCross
            case "stretch":
                let extra = freeCross / CGFloat(lines.count)
                lineCrossSizes = lineCrossSizes.map { $0 + extra }
            case "spaceBetween":
                if lines.count > 1 {
                    distributedCrossGap += freeCross / CGFloat(lines.count - 1)
                }
            case "spaceAround":
                let extra = freeCross / CGFloat(lines.count)
                distributedCrossGap += extra
                lineCross = extra / 2
            case "spaceEvenly":
                let extra = freeCross / CGFloat(lines.count + 1)
                distributedCrossGap += extra
                lineCross = extra
            default:
                break
            }
        }

        for (lineIndex, line) in lines.enumerated() {
            var lineItems = line.items
            let lineCrossLimit = lineCrossSizes[lineIndex]
            let used = lineItems.reduce(CGFloat(0)) { $0 + $1.main + $1.margins.mainStart + $1.margins.mainEnd } + gap * CGFloat(max(0, lineItems.count - 1))
            var free = max(0, availableMain - used)
            let growTotal = lineItems.reduce(CGFloat(0)) { $0 + max(0, CGFloat($1.child.style.number("grow", default: 0))) }
            if growTotal > 0, free > 0 {
                for index in lineItems.indices {
                    let grow = max(0, CGFloat(lineItems[index].child.style.number("grow", default: 0)))
                    if grow > 0 {
                        let extra = free * grow / growTotal
                        lineItems[index].main += extra
                        if horizontal { lineItems[index].size.width = lineItems[index].main } else { lineItems[index].size.height = lineItems[index].main }
                    }
                }
                free = 0
            }
            var itemGap = gap
            var start: CGFloat = 0
            switch justify {
            case "center": start = free / 2
            case "end": start = free
            case "spaceBetween":
                if lineItems.count > 1 { itemGap += free / CGFloat(lineItems.count - 1) }
            case "spaceAround":
                if !lineItems.isEmpty {
                    let extra = free / CGFloat(lineItems.count)
                    itemGap += extra
                    start = extra / 2
                }
            case "spaceEvenly":
                if !lineItems.isEmpty {
                    let extra = free / CGFloat(lineItems.count + 1)
                    itemGap += extra
                    start = extra
                }
            default: break
            }
            var mainCursor = start
            for item in lineItems {
                var childSize = item.size
                if horizontal { childSize.width = item.main } else { childSize.height = item.main }
                var crossPos = lineCross + item.margins.crossStart
                let availableItemCross = max(0, lineCrossLimit - item.margins.crossStart - item.margins.crossEnd)
                let selfAlign = item.child.style.keyword("alignSelf", default: "auto")
                let effectiveAlign = selfAlign == "auto" ? align : selfAlign
                let hasExplicitCross = horizontal ? item.child.style.has("height") : item.child.style.has("width")
                switch effectiveAlign {
                case "center":
                    crossPos = lineCross + max(0, (lineCrossLimit - (horizontal ? childSize.height : childSize.width)) / 2)
                case "end":
                    crossPos = lineCross + max(0, lineCrossLimit - (horizontal ? childSize.height : childSize.width) - item.margins.crossEnd)
                case "stretch":
                    if !hasExplicitCross {
                        if horizontal {
                            childSize.height = availableItemCross
                            let constraint = item.child.view.heightAnchor.constraint(equalToConstant: availableItemCross)
                            constraint.priority = NSLayoutConstraint.Priority(999)
                            constraint.isActive = true
                            stretchedConstraints.append(constraint)
                        } else {
                            childSize.width = availableItemCross
                            let constraint = item.child.view.widthAnchor.constraint(equalToConstant: availableItemCross)
                            constraint.priority = NSLayoutConstraint.Priority(999)
                            constraint.isActive = true
                            stretchedConstraints.append(constraint)
                        }
                    }
                default:
                    break
                }
                let x = horizontal ? mainCursor + item.margins.mainStart : crossPos
                let y = horizontal ? crossPos : mainCursor + item.margins.mainStart
                item.child.view.frame = CGRect(x: x, y: y, width: max(0, childSize.width), height: max(0, childSize.height))
                item.child.view.layoutSubtreeIfNeeded()
                item.child.view.frame = CGRect(x: x, y: y, width: max(0, childSize.width), height: max(0, childSize.height))
                mainCursor += item.main + item.margins.mainStart + item.margins.mainEnd + itemGap
            }
            lineCross += lineCrossLimit + distributedCrossGap
        }
    }

    private func measuredSize(width: CGFloat?) -> NSSize {
        guard !children.isEmpty else { return .zero }
        var maxMain: CGFloat = 0
        var maxCross: CGFloat = 0
        for child in children {
            let size = measure(child, crossLimit: width)
            if horizontal {
                maxMain += size.width
                maxCross = max(maxCross, size.height)
            } else {
                maxMain += size.height
                maxCross = max(maxCross, size.width)
            }
        }
        maxMain += gap * CGFloat(max(0, children.count - 1))
        return horizontal ? NSSize(width: width ?? maxMain, height: maxCross) : NSSize(width: maxCross, height: maxMain)
    }
}

@MainActor
public final class AppKitNativeModelView: NSView {
    private let model: SourceModel
    private let environment: RenderEnvironment
    private let unresolvedLabels: Bool
    private let frameStore: DuiMacFrameStore?
    private let diagnosticsStore: DuiDiagnosticStore?
    private let resolver: NativeStyleResolver
    private let documentParent: NativeResolvedStyle
    private var frameViews: [String: NSView] = [:]
    public private(set) var diagnosticIssues: [String: [String]] = [:]

    public init(
        model: SourceModel,
        environment: RenderEnvironment,
        unresolvedLabels: Bool = true,
        frameStore: DuiMacFrameStore? = nil,
        diagnosticsStore: DuiDiagnosticStore? = nil
    ) {
        self.model = model
        self.environment = environment
        self.unresolvedLabels = unresolvedLabels
        self.frameStore = frameStore
        self.diagnosticsStore = diagnosticsStore
        let base = NativeStyleResolver(model: model, environment: environment)
        let initialRoot = base.documentStyle(model.documentStyle?.root)
        let rootSize = base.scalar(initialRoot.values["fontSize"], axis: .font, fontSize: 16, containerWidth: environment.viewportWidth, containerHeight: environment.viewportHeight) ?? 16
        resolver = base.withRootFontSize(rootSize)
        let root = resolver.documentStyle(model.documentStyle?.root)
        let body = resolver.documentStyle(model.documentStyle?.body)
        var parent = root
        for (key, value) in body.values { parent.values[key] = value }
        parent.issues.append(contentsOf: body.issues)
        documentParent = parent
        super.init(frame: CGRect(x: 0, y: 0, width: environment.viewportWidth, height: environment.viewportHeight))
        wantsLayer = true
        layer?.backgroundColor = (canvasColor().map { $0.nsColor } ?? NSColor.white).cgColor
        build()
    }

    required init?(coder: NSCoder) { nil }
    public override var isFlipped: Bool { true }

    public override func layout() {
        super.layout()
        publishFrames()
    }

    public func publishFrames() {
        guard let frameStore else { return }
        var frames: [String: CGRect] = [:]
        for (id, view) in frameViews {
            frames[id] = view.convert(view.bounds, to: self)
        }
        frameStore.update(frames)
    }

    private var documentFontSize: Double {
        resolver.scalar(documentParent.values["fontSize"], axis: .font, fontSize: resolver.rootFontSize, containerWidth: environment.viewportWidth, containerHeight: environment.viewportHeight) ?? resolver.rootFontSize
    }

    private func build() {
        guard let component = model.components.first else { return }
        guard let rendered = nodeView(component.root, parent: documentParent, parentFontSize: documentFontSize) else { return }
        addSubview(rendered.view)
        NSLayoutConstraint.activate([
            rendered.view.leadingAnchor.constraint(equalTo: leadingAnchor),
            rendered.view.topAnchor.constraint(equalTo: topAnchor),
            rendered.view.widthAnchor.constraint(equalToConstant: environment.viewportWidth),
        ])
        if environment.colorSchemeUnproven {
            let overlay = DuiUnresolvedOverlayView()
            overlay.translatesAutoresizingMaskIntoConstraints = false
            addSubview(overlay)
            NSLayoutConstraint.activate([
                overlay.leadingAnchor.constraint(equalTo: leadingAnchor),
                overlay.trailingAnchor.constraint(equalTo: trailingAnchor),
                overlay.topAnchor.constraint(equalTo: topAnchor),
                overlay.bottomAnchor.constraint(equalTo: bottomAnchor),
            ])
            if unresolvedLabels {
                let badge = DuiBadgeView()
                badge.count = 1
                badge.translatesAutoresizingMaskIntoConstraints = false
                badge.setAccessibilityLabel("unresolved properties")
                badge.setAccessibilityValue("unresolved: colorScheme: document color scheme - Document color scheme is unproven; using the visible light fallback")
                addSubview(badge)
                NSLayoutConstraint.activate([
                    badge.leadingAnchor.constraint(equalTo: trailingAnchor, constant: 4),
                    badge.topAnchor.constraint(equalTo: topAnchor, constant: -2),
                ])
            }
        }
        let height = rendered.view.heightAnchor.constraint(lessThanOrEqualToConstant: environment.viewportHeight)
        height.priority = NSLayoutConstraint.Priority(250)
        height.isActive = true
    }

    private func canvasColor() -> RGBAColor? {
        func nontransparent(_ style: NativeResolvedStyle) -> RGBAColor? {
            guard let color = style.color("background"), color.alpha > 0 else { return nil }
            return color
        }
        if let color = nontransparent(resolver.documentStyle(model.documentStyle?.root)) { return color }
        if let color = nontransparent(resolver.documentStyle(model.documentStyle?.body)) { return color }
        if case .element(let element) = model.components.first?.root {
            if let color = nontransparent(styleForElement(element, parent: documentParent)) { return color }
        }
        return nil
    }

    // MARK: Styles

    private func styleForLayer(_ layer: LayerNode, parent: NativeResolvedStyle, parentDirection: String? = nil) -> NativeResolvedStyle {
        annotateUnrenderable(style: resolver.resolvedStyle(declarations: layer.style, parent: parent), tag: "layer", parentDirection: parentDirection)
    }

    private func styleForElement(_ element: ElementNode, parent: NativeResolvedStyle, parentDirection: String? = nil) -> NativeResolvedStyle {
        let resolved = resolver.resolvedStyle(
            declarations: displayClassDeclarations(props: element.props) + element.style,
            unresolvedStyle: element.unresolvedStyle,
            parent: parent
        )
        return annotateUnrenderable(style: nativeApplyUserAgentDefaults(style: resolved, tag: element.tag, role: element.role), tag: element.tag, parentDirection: parentDirection)
    }

    private func displayClassDeclarations(props: [String: Expr]) -> [StyleDeclaration] {
        guard let document = model.documentStyle else { return [] }
        let names = Set(classNames(props: props))
        guard !names.isEmpty else { return [] }
        var rows = document.displayClasses["*"] ?? []
        if let component = model.components.first { rows.append(contentsOf: document.displayClasses[component.id] ?? []) }
        return rows.compactMap { row in names.contains(row.className) ? row.declaration : nil }
    }

    private func classNames(props: [String: Expr]) -> [String] {
        func strings(_ value: JSONValue) -> [String] {
            switch value {
            case .string(let value): return value.split(whereSeparator: { $0 == " " || $0 == "\n" || $0 == "\t" }).map(String.init)
            case .array(let values): return values.flatMap(strings)
            default: return []
            }
        }
        for key in ["className", "class"] {
            if case .literal(let value)? = props[key] { return strings(value) }
        }
        return []
    }

    private func annotateUnrenderable(style input: NativeResolvedStyle, tag: String, parentDirection: String? = nil) -> NativeResolvedStyle {
        var style = input
        func add(_ property: String, _ text: String, _ reason: String) {
            guard !style.issues.contains(where: { $0.property == property && $0.text == text && $0.unrenderable }) else { return }
            style.issues.append(NativeRenderIssue(property: property, text: text, reason: reason, unrenderable: true))
        }
        style = nativeAnnotateDecorationDetailsUnsupported(style: style)
        style = nativeAnnotateSecondaryAlignmentUnsupported(
            style: style,
            direction: layoutDirection(style),
            parentDirection: parentDirection,
            sharedLayout: false,
            rendererName: "AppKit"
        )
        let display = style.keyword("display", default: "block")
        if ["inline", "inline-block", "contents", "table", "table-cell", "table-row", "list-item", "inline-grid"].contains(display) {
            add("display", display, "AppKit stack layout has no exact CSS \(display) layout")
        }
        if let direction = style.optionalKeyword("direction"), ["row-reverse", "column-reverse"].contains(direction) {
            add("direction", direction, "AppKit native stack has no reversed flex axis; use shared layout for exact order")
        }
        if style.has("gridColumnStart") || style.has("gridColumnSpan") || style.has("gridRowStart") || style.has("gridRowSpan") || (style.has("gridTemplateColumns") && fixedGridTracks(style) == nil) || (style.has("gridTemplateRows") && fixedGridRowTracks(style) == nil) {
            add("grid", "grid placement", "NSGridView supports only fixed pixel grid tracks in the native grid path")
        }
        if style.keyword("position", default: "static") == "sticky" { add("position", "sticky", "AppKit has no document-scroll sticky positioning in a static capture") }
        for reason in DuiFillLayers.unsupportedReasons(style.values["fillLayers"]) {
            add("fillLayers", "layered fills", reason)
        }
        if style.has("transform") { add("transform", "transform", "ordered CSS transform origins have no single native AppKit constraint equivalent") }
        if style.has("backdropBlur") { add("backdropBlur", "backdropBlur", "AppKit visual-effect materials do not expose exact per-element CSS blur radii") }
        if tag == "img" || tag == "image" || style.optionalKeyword("role") == "image" { add("content", tag, "image resource loading is outside the expanded-model renderer") }
        return style
    }

    private func recordDiagnostics(nodeId: String, issues: [NativeRenderIssue]) {
        let details = issues.map(\.detail)
        guard !details.isEmpty else { return }
        var existing = diagnosticIssues[nodeId] ?? []
        for detail in details where !existing.contains(detail) {
            existing.append(detail)
        }
        diagnosticIssues[nodeId] = existing
        diagnosticsStore?.record(nodeId: nodeId, details: details)
    }

    private func inheritedOnly(_ parent: NativeResolvedStyle) -> NativeResolvedStyle {
        NativeResolvedStyle(values: parent.values.filter { NativeStyleResolver.inheritedProperties.contains($0.key) })
    }

    // MARK: Nodes

    private func nodeView(_ node: ModelNode, parent: NativeResolvedStyle, parentFontSize: Double, parentDirection: String? = nil) -> RenderedNode? {
        switch node {
        case .element(let element):
            let style = styleForElement(element, parent: parent, parentDirection: parentDirection)
            guard style.keyword("display", default: "") != "none" else { return nil }
            recordDiagnostics(nodeId: element.id, issues: style.issues)
            let view = elementView(element, style: style, parent: parent, parentFontSize: parentFontSize)
            register(element.id, view: view)
            return RenderedNode(id: element.id, view: view, style: style, intrinsic: false)
        case .layer(let layer):
            let style = styleForLayer(layer, parent: parent, parentDirection: parentDirection)
            guard style.keyword("display", default: "") != "none" else { return nil }
            recordDiagnostics(nodeId: layer.id, issues: style.issues)
            let view = elementView(id: layer.id, tag: "layer", props: [:], children: layer.children, style: style, parent: parent, parentFontSize: parentFontSize)
            register(layer.id, view: view)
            return RenderedNode(id: layer.id, view: view, style: style, intrinsic: false)
        case .text(let text):
            let style = inheritedOnly(parent)
            let view = textView(text, style: style, parentFontSize: parentFontSize)
            return RenderedNode(id: text.id, view: view, style: style, intrinsic: true)
        case .fragment(let fragment):
            let container = NSStackView()
            container.orientation = .vertical
            container.alignment = .width
            container.spacing = 0
            container.translatesAutoresizingMaskIntoConstraints = false
            for child in fragment.children {
                if let rendered = nodeView(child, parent: parent, parentFontSize: parentFontSize, parentDirection: parentDirection) {
                    container.addView(rendered.view, in: .top)
                }
            }
            return RenderedNode(id: fragment.id, view: container, style: NativeResolvedStyle(), intrinsic: false)
        case .placeholder(let placeholder):
            let view = DuiPlaceholderView(reason: placeholder.reason, subject: placeholder.subject ?? "placeholder", dark: environment.colorScheme == "dark")
            return RenderedNode(id: placeholder.id, view: view, style: NativeResolvedStyle(), intrinsic: true)
        case .unsupported(let unsupported):
            var style = NativeResolvedStyle()
            style.issues.append(NativeRenderIssue(property: unsupported.nodeKind, text: unsupported.id, reason: "unsupported node kind in expanded input", unrenderable: true))
            recordDiagnostics(nodeId: unsupported.id, issues: style.issues)
            let view = DuiPlaceholderView(reason: "unrenderable: \(unsupported.nodeKind)", subject: "unrenderable", dark: environment.colorScheme == "dark")
            attachUnresolvedOverlay(to: view, style: style)
            return RenderedNode(id: unsupported.id, view: view, style: style, intrinsic: true)
        }
    }

    private func register(_ id: String, view: NSView) {
        frameViews[id] = view
        view.setAccessibilityIdentifier(id)
    }

    private func presentationStyle(_ node: ModelNode, parent: NativeResolvedStyle, parentDirection: String? = nil) -> NativeResolvedStyle {
        switch node {
        case .element(let element): return styleForElement(element, parent: parent, parentDirection: parentDirection)
        case .layer(let layer): return styleForLayer(layer, parent: parent, parentDirection: parentDirection)
        default: return NativeResolvedStyle()
        }
    }

    private func elementView(_ element: ElementNode, style: NativeResolvedStyle, parent: NativeResolvedStyle, parentFontSize: Double) -> NSView {
        elementView(id: element.id, tag: element.tag, props: element.props, children: element.children, style: style, parent: parent, parentFontSize: parentFontSize)
    }

    private func elementView(id: String, tag: String, props: [String: Expr], children: [ModelNode], style: NativeResolvedStyle, parent: NativeResolvedStyle, parentFontSize: Double) -> NSView {
        let fontSize = scalar(style, "fontSize", axis: .font, fontSize: parentFontSize) ?? parentFontSize
        let view = DuiElementView()
        configurePaint(view, style: style, fontSize: fontSize)
        view.alphaValue = CGFloat(max(0, min(1, style.number("opacity", default: 1))))
        if style.optionalKeyword("writingDirection") == "rtl" { view.userInterfaceLayoutDirection = .rightToLeft }

        let childParent = style.withoutIssues
        // Select/options are a form control, not a normal document flow subtree. Keeping the
        // control box resolved avoids painting the option list inline inside the closed control.
        let flowChildren = tag.lowercased() == "select" ? children.filter { child in
            if case .element(let element) = child { return element.tag.lowercased() != "option" }
            return true
        } : children
        if tag.lowercased() == "select" {
            for child in children {
                guard case .element(let option) = child, option.tag.lowercased() == "option" else { continue }
                // HTML option elements do not generate layout boxes inside a closed select in
                // the web reference. Preserve their ids as zero-sized, non-intersecting frames.
                let zero = NSView(frame: .zero)
                zero.translatesAutoresizingMaskIntoConstraints = false
                view.addSubview(zero)
                NSLayoutConstraint.activate([
                    zero.leadingAnchor.constraint(equalTo: view.leadingAnchor),
                    zero.topAnchor.constraint(equalTo: view.topAnchor),
                    zero.widthAnchor.constraint(equalToConstant: 0),
                    zero.heightAnchor.constraint(equalToConstant: 0),
                ])
                register(option.id, view: zero)
            }
        }
        var direction = layoutDirection(style)
        let presentations = flowChildren.map { ($0, presentationStyle($0, parent: childParent, parentDirection: direction)) }
        let normal = presentations.filter { presentation in
            let position = presentation.1.keyword("position", default: "static")
            return position != "absolute" && position != "fixed"
        }
        let absolute = presentations.filter { presentation in
            let position = presentation.1.keyword("position", default: "static")
            return position == "absolute" || position == "fixed"
        }
        let renderedNormal = normal.compactMap { child -> RenderedNode? in
            nodeView(child.0, parent: childParent, parentFontSize: fontSize, parentDirection: direction)
        }
        var effectiveStyle = style
        if direction == "block", inlineOnlyChildren(normal.map(\.0), styles: normal.map(\.1)) {
            // HTML inline flow is the remaining non-native case. A horizontal stack is the
            // closest native representation for the common single-line run; the issue list
            // keeps the unrenderable inline-layout diagnostic visible.
            direction = "row"
            effectiveStyle.values["alignItems"] = .keyword("center")
            if style.keyword("textAlign", default: "start") == "center" {
                effectiveStyle.values["justifyContent"] = .keyword("center")
            }
        }
        let custom = usesCustomFlexLayout(style: effectiveStyle, childStyles: normal.map(\.1))
        let content: NSView
        var svgDocument: DuiSVGDocument?
        if tag.lowercased() == "svg" {
            let document = DuiSVGDocument(
                tag: tag,
                props: props,
                children: children,
                intrinsicWidth: scalar(style, "width", axis: .horizontal, fontSize: fontSize),
                intrinsicHeight: scalar(style, "height", axis: .vertical, fontSize: fontSize)
            )
            svgDocument = document
            let svg = DuiSVGContentView(document: document)
            for (id, measurement) in svg.measurementViews { register(id, view: measurement) }
            content = svg
        } else if tag.lowercased() == "select" {
            content = selectControlContent(props: props, children: children, style: childParent, parentFontSize: fontSize)
        } else if custom, direction == "row" || direction == "column" {
            content = flexContainer(direction: direction, style: effectiveStyle, children: renderedNormal, fontSize: fontSize)
        } else if direction == "grid" {
            content = gridContainer(style: effectiveStyle, children: renderedNormal, fontSize: fontSize)
        } else if direction == "overlay" {
            content = overlayContainer(children: renderedNormal)
        } else {
            content = stackContainer(direction: direction, style: effectiveStyle, children: renderedNormal, fontSize: fontSize)
        }

        let insets = contentInsets(style: style, fontSize: fontSize)
        let explicitHeight = scalar(style, "height", axis: .vertical, fontSize: fontSize) != nil || style.keyword("height", default: "") == "fill"
        view.installContent(content, insets: insets, contentDrivenHeight: !explicitHeight)

        for child in absolute {
            guard let rendered = nodeView(child.0, parent: childParent, parentFontSize: fontSize) else { continue }
            view.addSubview(rendered.view)
            positionAbsolute(rendered.view, style: rendered.style, in: view, fontSize: fontSize)
        }

        applySizing(to: view, style: style, insets: insets, fontSize: fontSize, formControlBorderBox: tag.lowercased() == "select")
        if let svgDocument {
            if !style.has("width") {
                view.widthAnchor.constraint(equalToConstant: svgDocument.intrinsicSize.width + insets.horizontal).isActive = true
            }
            if !style.has("height") {
                view.heightAnchor.constraint(equalToConstant: svgDocument.intrinsicSize.height + insets.vertical).isActive = true
            }
        }
        attachUnresolvedOverlay(to: view, style: style)
        return view
    }

    private func layoutDirection(_ style: NativeResolvedStyle) -> String {
        if let direction = style.optionalKeyword("direction") {
            switch direction {
            case "row", "column", "overlay": return direction
            case "row-reverse": return "row"
            case "column-reverse": return "column"
            default: break
            }
        }
        let display = style.keyword("display", default: "block")
        if display == "flex" || display == "inline-flex" { return "row" }
        if display == "grid" || display == "inline-grid" { return "grid" }
        return "block"
    }

    private func expandedLiteralText(_ parts: [Expr]) -> String? {
        var output = ""
        for part in parts {
            switch part {
            case .literal(.string(let value)): output += value
            case .literal(.number(let value)): output += value.truncatingRemainder(dividingBy: 1) == 0 ? String(Int(value)) : String(value)
            case .literal(.bool(let value)): output += value ? "true" : "false"
            case .undefined, .literal(.null): break
            default: return nil
            }
        }
        return output
    }

    private func literalTextTree(_ node: ModelNode) -> String? {
        switch node {
        case .text(let text): return expandedLiteralText(text.parts)
        case .element(let element):
            var output = ""
            for child in element.children {
                guard let text = literalTextTree(child) else { return nil }
                output += text
            }
            return output
        case .fragment(let fragment):
            var output = ""
            for child in fragment.children {
                guard let text = literalTextTree(child) else { return nil }
                output += text
            }
            return output
        default: return nil
        }
    }

    private func literalProp(_ props: [String: Expr], _ name: String) -> String? {
        guard case .literal(.string(let value))? = props[name] else { return nil }
        return value
    }

    private func selectedSelectText(props: [String: Expr], children: [ModelNode]) -> String {
        let options = children.compactMap { child -> ElementNode? in
            guard case .element(let element) = child, element.tag.lowercased() == "option" else { return nil }
            return element
        }
        let selectedValue = literalProp(props, "value")
        let selected = selectedValue.flatMap { value in
            options.first { literalProp($0.props, "value") == value }
        } ?? options.first
        return selected.flatMap { literalTextTree(.element($0)) } ?? ""
    }

    private func selectControlContent(props: [String: Expr], children: [ModelNode], style: NativeResolvedStyle, parentFontSize: Double) -> NSView {
        let fontSize = scalar(style, "fontSize", axis: .font, fontSize: parentFontSize) ?? parentFontSize
        var families: [String] = []
        if case .keyword(let list) = style.values["fontFamily"] {
            families = list.split(separator: ",").map { String($0).trimmingCharacters(in: .whitespacesAndNewlines) }
        }
        let spec = FontSpec(
            families: families,
            size: fontSize,
            weight: style.number("fontWeight", default: 400),
            italic: style.keyword("fontStyle", default: "normal") == "italic"
        )
        let color = style.color("color")?.nsColor ?? NSColor.labelColor
        var attributes: [NSAttributedString.Key: Any] = [
            .font: TextEngine.makeCTFont(spec),
            .foregroundColor: color,
        ]
        if let spacing = scalar(style, "letterSpacing", axis: .font, fontSize: fontSize) { attributes[.kern] = spacing }
        if let lineHeight = resolver.lineHeight(style.values["lineHeight"], fontSize: fontSize, containerWidth: environment.viewportWidth, containerHeight: environment.viewportHeight) {
            let paragraph = NSMutableParagraphStyle()
            paragraph.minimumLineHeight = lineHeight
            paragraph.maximumLineHeight = lineHeight
            paragraph.lineSpacing = 0
            attributes[.paragraphStyle] = paragraph
        }
        let label = NSTextField(labelWithAttributedString: NSAttributedString(string: selectedSelectText(props: props, children: children), attributes: attributes))
        label.translatesAutoresizingMaskIntoConstraints = false
        label.isBezeled = false
        label.isEditable = false
        label.isSelectable = false
        label.drawsBackground = false
        label.lineBreakMode = .byClipping
        label.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        let chrome = NSView()
        chrome.translatesAutoresizingMaskIntoConstraints = false
        chrome.widthAnchor.constraint(equalToConstant: 17).isActive = true
        let stack = NSStackView(views: [label, chrome])
        stack.orientation = .horizontal
        stack.alignment = .centerY
        stack.spacing = 0
        stack.translatesAutoresizingMaskIntoConstraints = false
        return stack
    }

    private func inlineOnlyChildren(_ nodes: [ModelNode], styles: [NativeResolvedStyle]) -> Bool {
        guard !nodes.isEmpty else { return false }
        let inlineTags: Set<String> = ["a", "abbr", "b", "cite", "code", "em", "i", "label", "small", "span", "strong", "sub", "sup", "time", "u"]
        for (index, node) in nodes.enumerated() {
            switch node {
            case .text:
                continue
            case .element(let element):
                let display = styles[index].optionalKeyword("display")
                if ["inline", "inline-block", "inline-flex"].contains(display ?? "") || inlineTags.contains(element.tag.lowercased()) { continue }
                return false
            case .placeholder:
                continue
            default:
                return false
            }
        }
        return true
    }

    private func usesCustomFlexLayout(style: NativeResolvedStyle, childStyles: [NativeResolvedStyle]) -> Bool {
        let direction = layoutDirection(style)
        guard direction == "row" || direction == "column" else { return false }
        if style.keyword("wrap", default: "nowrap") == "wrap" { return true }
        // Native stacks share one cross-axis alignment. Only an effective
        // child override needs independent placement on a single line.
        let alignment = style.keyword("alignItems", default: "stretch")
        if childStyles.contains(where: { child in
            let own = child.keyword("alignSelf", default: "auto")
            return own != "auto" && own != alignment && secondaryAlignSelfSupported.contains(own)
        }) { return true }
        return childStyles.contains { child in
            child.number("grow", default: 0) != 0
                || child.number("shrink", default: 1) != 1
                || child.has("flexBasis")
                || child.optionalKeyword("marginTop") == "auto"
                || child.optionalKeyword("marginBottom") == "auto"
                || child.optionalKeyword("marginStart") == "auto"
                || child.optionalKeyword("marginEnd") == "auto"
        }
    }

    private func ordered(_ children: [RenderedNode]) -> [RenderedNode] {
        children.enumerated().sorted { lhs, rhs in
            let a = lhs.element.style.number("order", default: 0)
            let b = rhs.element.style.number("order", default: 0)
            return a == b ? lhs.offset < rhs.offset : a < b
        }.map(\.element)
    }

    private func stackContainer(direction: String, style: NativeResolvedStyle, children input: [RenderedNode], fontSize: Double) -> NSView {
        let children = ordered(input)
        let horizontal = direction == "row"
        let stack = NSStackView()
        stack.orientation = horizontal ? .horizontal : .vertical
        stack.translatesAutoresizingMaskIntoConstraints = false
        stack.spacing = CGFloat((horizontal ? scalar(style, "columnGap", axis: .horizontal, fontSize: fontSize) : scalar(style, "rowGap", axis: .vertical, fontSize: fontSize)) ?? scalar(style, "gap", axis: horizontal ? .horizontal : .vertical, fontSize: fontSize) ?? 0)
        stack.edgeInsets = NSEdgeInsetsZero
        let align = style.keyword("alignItems", default: "stretch")
        if horizontal {
            stack.alignment = switch align {
            case "center": .centerY
            case "end": .bottom
            case "stretch": .height
            default: .top
            }
        } else {
            stack.alignment = switch align {
            case "center": .centerX
            case "end": .trailing
            default: .leading
            }
        }
        let justify = style.keyword("justifyContent", default: "start")
        switch justify {
        case "spaceBetween": stack.distribution = .equalSpacing
        case "spaceAround", "spaceEvenly": stack.distribution = .equalCentering
        default: stack.distribution = .gravityAreas
        }
        let gravity: NSStackView.Gravity = switch justify {
        case "center": .center
        case "end": horizontal ? .trailing : .bottom
        default: horizontal ? .leading : .top
        }
        var edgeInsets = NSEdgeInsetsZero
        var previous: RenderedNode? = nil
        let baseSpacing = stack.spacing
        for child in children {
            if stack.distribution == .gravityAreas {
                stack.addView(child.view, in: gravity)
            } else {
                stack.addArrangedSubview(child.view)
            }
            if !horizontal, align == "stretch" {
                let widthValue = child.style.values["width"]
                var percentWidthIsFill = false
                if case .length(let length)? = widthValue, length.unit == "percent" {
                    percentWidthIsFill = length.value == 100
                }
                let display = child.style.keyword("display", default: "block")
                let fillWidth = percentWidthIsFill || child.style.keyword("width", default: "") == "fill" || (!child.style.has("width") && ["block", "flex", "grid"].contains(display))
                if fillWidth {
                    let constraint = child.view.widthAnchor.constraint(equalTo: stack.widthAnchor)
                    constraint.priority = NSLayoutConstraint.Priority(999)
                    constraint.isActive = true
                }
            }
            let margins = edge(child.style, prefix: "margin", fontSize: fontSize)
            if horizontal {
                if let previous {
                    let previousMargins = edge(previous.style, prefix: "margin", fontSize: fontSize)
                    stack.setCustomSpacing(baseSpacing + CGFloat(previousMargins.right + margins.left), after: previous.view)
                } else {
                    edgeInsets.left = CGFloat(margins.left)
                }
                edgeInsets.right = CGFloat(margins.right)
            } else {
                if let previous {
                    let previousMargins = edge(previous.style, prefix: "margin", fontSize: fontSize)
                    stack.setCustomSpacing(baseSpacing + CGFloat(previousMargins.bottom + margins.top), after: previous.view)
                } else {
                    edgeInsets.top = CGFloat(margins.top)
                }
                edgeInsets.bottom = CGFloat(margins.bottom)
            }
            previous = child
        }
        stack.edgeInsets = edgeInsets
        return stack
    }

    private func fixedGridTracks(_ style: NativeResolvedStyle) -> [CGFloat]? {
        fixedPixelTracks(style.values["gridTemplateColumns"])
    }

    private func fixedGridRowTracks(_ style: NativeResolvedStyle) -> [CGFloat]? {
        fixedPixelTracks(style.values["gridTemplateRows"])
    }

    private func fixedPixelTracks(_ value: StyleValue?) -> [CGFloat]? {
        guard case .tracks(let tracks)? = value, !tracks.isEmpty else { return nil }
        var sizes: [CGFloat] = []
        for track in tracks {
            guard case .length(let length) = track, length.unit == "px" else { return nil }
            sizes.append(CGFloat(length.value))
        }
        return sizes
    }

    private func gridContainer(style: NativeResolvedStyle, children input: [RenderedNode], fontSize: Double) -> NSView {
        let children = ordered(input)
        let grid = NSGridView()
        grid.translatesAutoresizingMaskIntoConstraints = false
        grid.xPlacement = .leading
        grid.yPlacement = .top
        grid.rowSpacing = CGFloat(scalar(style, "rowGap", axis: .vertical, fontSize: fontSize) ?? scalar(style, "gap", axis: .vertical, fontSize: fontSize) ?? 0)
        grid.columnSpacing = CGFloat(scalar(style, "columnGap", axis: .horizontal, fontSize: fontSize) ?? scalar(style, "gap", axis: .horizontal, fontSize: fontSize) ?? 0)
        let explicitColumns = fixedGridTracks(style)
        let explicitRows = fixedGridRowTracks(style)
        let padding = edge(style, prefix: "padding", fontSize: fontSize)
        let border = borderEdges(style, fontSize: fontSize)
        let borderLeft = border.left?.width ?? 0
        let borderRight = border.right?.width ?? 0
        let borderTop = border.top?.width ?? 0
        let borderBottom = border.bottom?.width ?? 0
        let implicitColumnWidth: CGFloat? = explicitColumns == nil
            ? scalar(style, "width", axis: .horizontal, fontSize: fontSize).map { CGFloat(max(0, $0 - padding.left - padding.right - borderLeft - borderRight)) }
            : nil
        let implicitRowHeight: CGFloat? = (explicitRows == nil && children.count == 1)
            ? scalar(style, "height", axis: .vertical, fontSize: fontSize).map { CGFloat(max(0, $0 - padding.top - padding.bottom - borderTop - borderBottom)) }
            : nil
        let tracks = explicitColumns ?? [implicitColumnWidth ?? 0]
        let containerJustify = style.keyword("justifyItems", default: "stretch")
        let containerAlign = style.keyword("alignItems", default: "stretch")
        var rowViews: [NSView] = []
        var rowChildren: [RenderedNode] = []
        var rowIndex = 0
        func flushRow() {
            guard !rowViews.isEmpty else { return }
            let row = grid.addRow(with: rowViews)
            let rowHeight: CGFloat? = explicitRows.flatMap { rowIndex < $0.count ? $0[rowIndex] : nil }
                ?? (children.count == 1 ? implicitRowHeight : nil)
            if let rowHeight, rowHeight > 0 {
                row.height = rowHeight
            }
            for (column, child) in rowChildren.enumerated() {
                if tracks[column] > 0 { grid.column(at: column).width = tracks[column] }
                let margins = edge(child.style, prefix: "margin", fontSize: fontSize)
                row.topPadding = max(row.topPadding, CGFloat(margins.top))
                row.bottomPadding = max(row.bottomPadding, CGFloat(margins.bottom))
                let selfJustify = child.style.keyword("justifySelf", default: "auto")
                let effectiveJustify = selfJustify == "auto" ? containerJustify : selfJustify
                let selfAlign = child.style.keyword("alignSelf", default: "auto")
                let effectiveAlign = selfAlign == "auto" ? containerAlign : selfAlign
                let cell = row.cell(at: column)
                cell.xPlacement = switch effectiveJustify {
                case "center": .center
                case "end": .trailing
                case "stretch": .fill
                default: .leading
                }
                cell.yPlacement = switch effectiveAlign {
                case "center": .center
                case "end": .bottom
                case "stretch": .fill
                default: .top
                }
                let widthValue = child.style.values["width"]
                if case .length(let length)? = widthValue, length.unit == "percent" {
                    let constraint = child.view.widthAnchor.constraint(equalTo: grid.widthAnchor, multiplier: CGFloat(length.value / 100))
                    constraint.priority = .defaultHigh
                    constraint.isActive = true
                } else if tracks[column] > 0, effectiveJustify == "stretch", !child.style.has("width") {
                    child.view.widthAnchor.constraint(equalToConstant: tracks[column]).isActive = true
                } else if tracks[column] > 0 {
                    child.view.widthAnchor.constraint(lessThanOrEqualToConstant: tracks[column]).isActive = true
                } else if effectiveJustify == "stretch", !child.style.has("width") {
                    let constraint = child.view.widthAnchor.constraint(equalTo: grid.widthAnchor)
                    constraint.priority = NSLayoutConstraint.Priority(999)
                    constraint.isActive = true
                }
                if let rowHeight, rowHeight > 0, effectiveAlign == "stretch", !child.style.has("height") {
                    child.view.heightAnchor.constraint(equalToConstant: rowHeight).isActive = true
                } else if let rowHeight, rowHeight > 0 {
                    child.view.heightAnchor.constraint(lessThanOrEqualToConstant: rowHeight).isActive = true
                }
            }
            rowIndex += 1
            rowViews = []
            rowChildren = []
        }
        for child in children {
            rowViews.append(child.view)
            rowChildren.append(child)
            if rowViews.count == tracks.count { flushRow() }
        }
        flushRow()
        return grid
    }

    private func overlayContainer(children input: [RenderedNode]) -> NSView {
        let container = NSView()
        container.translatesAutoresizingMaskIntoConstraints = false
        let children = input.enumerated().sorted { lhs, rhs in
            let az = lhs.element.style.number("zIndex", default: 0)
            let bz = rhs.element.style.number("zIndex", default: 0)
            return az == bz ? lhs.offset < rhs.offset : az < bz
        }.map(\.element)
        var previousBottom: NSLayoutYAxisAnchor? = nil
        for child in children {
            container.addSubview(child.view)
            child.view.translatesAutoresizingMaskIntoConstraints = false
            NSLayoutConstraint.activate([
                child.view.leadingAnchor.constraint(equalTo: container.leadingAnchor),
                child.view.topAnchor.constraint(equalTo: container.topAnchor),
                child.view.widthAnchor.constraint(equalTo: container.widthAnchor),
            ])
            previousBottom = child.view.bottomAnchor
        }
        if let first = children.first {
            // Give the overlay a content-driven fallback height while still letting every
            // child overlap at the same origin.
            let bottom = container.bottomAnchor.constraint(greaterThanOrEqualTo: first.view.bottomAnchor)
            bottom.priority = .defaultLow
            bottom.isActive = true
        }
        _ = previousBottom
        return container
    }

    private func flexContainer(direction: String, style: NativeResolvedStyle, children input: [RenderedNode], fontSize: Double) -> NSView {
        let view = DuiFlexContainerView()
        view.translatesAutoresizingMaskIntoConstraints = false
        view.horizontal = direction == "row"
        view.wrapping = style.keyword("wrap", default: "nowrap") == "wrap"
        view.gap = CGFloat((view.horizontal ? scalar(style, "columnGap", axis: .horizontal, fontSize: fontSize) : scalar(style, "rowGap", axis: .vertical, fontSize: fontSize)) ?? scalar(style, "gap", axis: view.horizontal ? .horizontal : .vertical, fontSize: fontSize) ?? 0)
        view.crossGap = CGFloat((view.horizontal ? scalar(style, "rowGap", axis: .vertical, fontSize: fontSize) : scalar(style, "columnGap", axis: .horizontal, fontSize: fontSize)) ?? scalar(style, "gap", axis: .horizontal, fontSize: fontSize) ?? 0)
        view.justify = style.keyword("justifyContent", default: "start")
        view.align = style.keyword("alignItems", default: "stretch")
        view.alignContent = style.keyword("alignContent", default: "stretch")
        view.children = ordered(input).map { DuiFlexContainerView.Child(view: $0.view, style: $0.style) }
        for child in view.children { view.addSubview(child.view) }
        return view
    }

    private func positionAbsolute(_ child: NSView, style: NativeResolvedStyle, in parent: NSView, fontSize: Double) {
        child.translatesAutoresizingMaskIntoConstraints = false
        var constraints: [NSLayoutConstraint] = []
        if let left = scalar(style, "left", axis: .horizontal, fontSize: fontSize) {
            constraints.append(child.leadingAnchor.constraint(equalTo: parent.leadingAnchor, constant: left))
        } else if let right = scalar(style, "right", axis: .horizontal, fontSize: fontSize) {
            constraints.append(child.trailingAnchor.constraint(equalTo: parent.trailingAnchor, constant: -right))
        } else {
            constraints.append(child.leadingAnchor.constraint(equalTo: parent.leadingAnchor))
        }
        if let top = scalar(style, "top", axis: .vertical, fontSize: fontSize) {
            constraints.append(child.topAnchor.constraint(equalTo: parent.topAnchor, constant: top))
        } else if let bottom = scalar(style, "bottom", axis: .vertical, fontSize: fontSize) {
            constraints.append(child.bottomAnchor.constraint(equalTo: parent.bottomAnchor, constant: -bottom))
        } else {
            constraints.append(child.topAnchor.constraint(equalTo: parent.topAnchor))
        }
        NSLayoutConstraint.activate(constraints)
    }

    // MARK: Dimensions and paint

    private func scalar(_ style: NativeResolvedStyle, _ property: String, axis: NativeLengthAxis, fontSize: Double, fallback: String? = nil) -> Double? {
        resolver.scalar(style.values[property], axis: axis, fontSize: fontSize, containerWidth: environment.viewportWidth, containerHeight: environment.viewportHeight)
            ?? fallback.flatMap { resolver.scalar(style.values[$0], axis: axis, fontSize: fontSize, containerWidth: environment.viewportWidth, containerHeight: environment.viewportHeight) }
    }

    private func edge(_ style: NativeResolvedStyle, prefix: String, fontSize: Double) -> EdgeValues {
        var result = EdgeValues()
        result.top = scalar(style, "\(prefix)Top", axis: .vertical, fontSize: fontSize) ?? 0
        result.bottom = scalar(style, "\(prefix)Bottom", axis: .vertical, fontSize: fontSize) ?? 0
        let start = scalar(style, "\(prefix)Start", axis: .horizontal, fontSize: fontSize) ?? 0
        let end = scalar(style, "\(prefix)End", axis: .horizontal, fontSize: fontSize) ?? 0
        if style.keyword("writingDirection", default: "ltr") == "rtl" {
            result.left = end
            result.right = start
        } else {
            result.left = start
            result.right = end
        }
        return result
    }

    private func borderEdges(_ style: NativeResolvedStyle, fontSize: Double) -> BorderEdges {
        func width(_ edge: String) -> Double { scalar(style, "border\(edge)Width", axis: .horizontal, fontSize: fontSize, fallback: "borderWidth") ?? 0 }
        func color(_ edge: String) -> RGBAColor {
            if case .color(let hex) = style.values["border\(edge)Color"] ?? style.values["borderColor"] { return RGBAColor(hex: hex) ?? RGBAColor(red: 0, green: 0, blue: 0) }
            return RGBAColor(red: 0, green: 0, blue: 0)
        }
        func edgeStyle(_ edge: String) -> String {
            if case .keyword(let value) = style.values["border\(edge)Style"] ?? style.values["borderStyle"] { return value }
            return "solid"
        }
        func edge(_ name: String) -> BorderEdge? {
            let width = width(name)
            guard width > 0, !["none", "hidden"].contains(edgeStyle(name)) else { return nil }
            return BorderEdge(width: width, color: color(name), style: edgeStyle(name))
        }
        return BorderEdges(top: edge("Top"), right: edge("Right"), bottom: edge("Bottom"), left: edge("Left"))
    }

    private func contentInsets(style: NativeResolvedStyle, fontSize: Double) -> EdgeValues {
        var padding = edge(style, prefix: "padding", fontSize: fontSize)
        let borders = borderEdges(style, fontSize: fontSize)
        padding.top += borders.top?.width ?? 0
        padding.right += borders.right?.width ?? 0
        padding.bottom += borders.bottom?.width ?? 0
        padding.left += borders.left?.width ?? 0
        return padding
    }

    private func configurePaint(_ view: DuiElementView, style: NativeResolvedStyle, fontSize: Double) {
        view.fill = style.color("background")
        view.fillLayers = style.values["fillLayers"]
        func radius(_ name: String) -> Double { scalar(style, name, axis: .horizontal, fontSize: fontSize, fallback: "borderRadius") ?? 0 }
        view.radii.topLeft = radius("borderTopLeftRadius")
        view.radii.topRight = radius("borderTopRightRadius")
        view.radii.bottomRight = radius("borderBottomRightRadius")
        view.radii.bottomLeft = radius("borderBottomLeftRadius")
        view.borders = borderEdges(style, fontSize: fontSize)
        view.dotColor = style.color("dotColor")
        view.dotRadius = scalar(style, "dotRadius", axis: .horizontal, fontSize: fontSize) ?? 1
        view.tileWidth = scalar(style, "tileWidth", axis: .horizontal, fontSize: fontSize) ?? 8
        view.tileHeight = scalar(style, "tileHeight", axis: .vertical, fontSize: fontSize) ?? 8
        if case .color(let hex) = style.values["shadowColor"], let color = RGBAColor(hex: hex) {
            view.wantsLayer = true
            view.shadow = NSShadow()
            view.shadow?.shadowColor = color.nsColor
            view.shadow?.shadowBlurRadius = CGFloat((scalar(style, "shadowBlur", axis: .horizontal, fontSize: fontSize) ?? 0) / 2)
            view.shadow?.shadowOffset = NSSize(width: scalar(style, "shadowX", axis: .horizontal, fontSize: fontSize) ?? 0, height: scalar(style, "shadowY", axis: .vertical, fontSize: fontSize) ?? 0)
        }
    }

    private func applySizing(to view: NSView, style: NativeResolvedStyle, insets: EdgeValues, fontSize: Double, formControlBorderBox: Bool = false) {
        let borderBox = style.has("boxSizing") ? style.keyword("boxSizing", default: "content-box") == "border-box" : formControlBorderBox
        func outerWidth(_ value: Double) -> Double { borderBox ? value : value + insets.left + insets.right }
        func outerHeight(_ value: Double) -> Double { borderBox ? value : value + insets.top + insets.bottom }
        func constraint(_ anchor: NSLayoutDimension, _ value: Double, limited: Bool) {
            let constraint = anchor.constraint(equalToConstant: value)
            constraint.priority = limited ? .defaultHigh : .required
            constraint.isActive = true
        }
        let widthValue = style.values["width"]
        var percentWidthIsFill = false
        var width = scalar(style, "width", axis: .horizontal, fontSize: fontSize).map(outerWidth)
        if case .length(let length)? = widthValue, length.unit == "percent" {
            width = nil
            percentWidthIsFill = length.value == 100
        }
        if let width { constraint(view.widthAnchor, width, limited: style.has("minWidth") || style.has("maxWidth")) }
        if let height = scalar(style, "height", axis: .vertical, fontSize: fontSize).map(outerHeight) { constraint(view.heightAnchor, height, limited: style.has("minHeight") || style.has("maxHeight")) }
        if let minWidth = scalar(style, "minWidth", axis: .horizontal, fontSize: fontSize).map(outerWidth) { view.widthAnchor.constraint(greaterThanOrEqualToConstant: minWidth).isActive = true }
        if let maxWidth = scalar(style, "maxWidth", axis: .horizontal, fontSize: fontSize).map(outerWidth) { view.widthAnchor.constraint(lessThanOrEqualToConstant: maxWidth).isActive = true }
        if let minHeight = scalar(style, "minHeight", axis: .vertical, fontSize: fontSize).map(outerHeight) { view.heightAnchor.constraint(greaterThanOrEqualToConstant: minHeight).isActive = true }
        if let maxHeight = scalar(style, "maxHeight", axis: .vertical, fontSize: fontSize).map(outerHeight) { view.heightAnchor.constraint(lessThanOrEqualToConstant: maxHeight).isActive = true }
        let display = style.keyword("display", default: "block")
        let fillWidth = percentWidthIsFill || style.keyword("width", default: "") == "fill" || (!style.has("width") && ["block", "flex", "grid"].contains(display))
        if fillWidth {
            // In a native vertical stack/grid the width-fill constraint is supplied by the
            // container alignment. At the root, build() supplies the logical viewport width.
            view.setContentHuggingPriority(.defaultLow, for: .horizontal)
        }
        if style.keyword("height", default: "") == "fill" {
            view.setContentHuggingPriority(.defaultLow, for: .vertical)
        }
    }

    private func attachUnresolvedOverlay(to view: NSView, style: NativeResolvedStyle) {
        guard !style.issues.isEmpty else { return }
        let overlay = DuiUnresolvedOverlayView()
        overlay.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(overlay)
        NSLayoutConstraint.activate([
            overlay.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            overlay.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            overlay.topAnchor.constraint(equalTo: view.topAnchor),
            overlay.bottomAnchor.constraint(equalTo: view.bottomAnchor),
        ])
        guard unresolvedLabels else { return }
        let badge = DuiBadgeView()
        badge.count = style.issues.count
        badge.translatesAutoresizingMaskIntoConstraints = false
        badge.setAccessibilityLabel("unresolved properties")
        badge.setAccessibilityValue(style.issues.map(\.detail).joined(separator: "\n"))
        view.addSubview(badge)
        NSLayoutConstraint.activate([
            badge.leadingAnchor.constraint(equalTo: view.trailingAnchor, constant: 4),
            badge.topAnchor.constraint(equalTo: view.topAnchor, constant: -2),
        ])
    }

    // MARK: Text

    private func textView(_ text: TextNode, style: NativeResolvedStyle, parentFontSize: Double) -> NSView {
        var parts: [String] = []
        var issueStyle = style
        for part in text.parts {
            switch part {
            case .literal(.string(let value)): parts.append(value)
            case .literal(.number(let value)): parts.append(value.truncatingRemainder(dividingBy: 1) == 0 ? String(Int(value)) : String(value))
            case .literal(.bool(let value)): parts.append(value ? "true" : "false")
            case .undefined, .literal(.null): break
            case .opaque(let syntax):
                parts.append("[\(syntax)]")
                issueStyle.issues.append(NativeRenderIssue(property: "text", text: syntax, reason: "text expression did not expand to a string", unrenderable: false))
            default:
                parts.append("[unresolved expression]")
                issueStyle.issues.append(NativeRenderIssue(property: "text", text: "expression", reason: "text expression did not expand to a string", unrenderable: false))
            }
        }
        let fontSize = scalar(style, "fontSize", axis: .font, fontSize: parentFontSize) ?? parentFontSize
        var families: [String] = []
        if case .keyword(let list) = style.values["fontFamily"] {
            families = list.split(separator: ",")
                .map { String($0).trimmingCharacters(in: .whitespaces) }
                .filter { family in
                    // A shorthand remainder such as `.875rem/1.45 system-ui` is not a valid
                    // CSS font-family component; browsers discard it rather than using it as a name.
                    !family.contains("/") && !(family.first?.isNumber ?? false) && !(family.first == ".")
                }
        }
        let weight = style.number("fontWeight", default: 400)
        let italic = style.keyword("fontStyle", default: "normal") == "italic"
        let spec = FontSpec(families: families, size: fontSize, weight: weight, italic: italic)
        let ctFont = TextEngine.makeCTFont(spec)
        var joined = parts.joined()
        switch style.keyword("textTransform", default: "none") {
        case "uppercase": joined = joined.uppercased()
        case "lowercase": joined = joined.lowercased()
        case "capitalize": joined = joined.capitalized
        default: break
        }
        let color = style.color("color")?.nsColor ?? NSColor.labelColor
        var attributes: [NSAttributedString.Key: Any] = [
            .font: ctFont,
            .foregroundColor: color,
        ]
        if let spacing = scalar(style, "letterSpacing", axis: .font, fontSize: fontSize) { attributes[.kern] = spacing }
        if let lineHeight = resolver.lineHeight(style.values["lineHeight"], fontSize: fontSize, containerWidth: environment.viewportWidth, containerHeight: environment.viewportHeight) {
            let paragraph = NSMutableParagraphStyle()
            paragraph.minimumLineHeight = lineHeight
            paragraph.maximumLineHeight = lineHeight
            paragraph.lineSpacing = 0
            attributes[.paragraphStyle] = paragraph
        }
        if style.keyword("textDecorationLine", default: "none") == "underline" {
            attributes[.underlineStyle] = NSUnderlineStyle.single.rawValue
            attributes[.underlineColor] = color
        }
        if style.keyword("textDecorationLine", default: "none") == "line-through" {
            attributes[.strikethroughStyle] = NSUnderlineStyle.single.rawValue
            attributes[.strikethroughColor] = color
        }
        let view = DuiTextView()
        view.translatesAutoresizingMaskIntoConstraints = false
        view.attributedStringValue = NSAttributedString(string: joined, attributes: attributes)
        view.isBezeled = false
        view.isEditable = false
        view.isSelectable = false
        view.drawsBackground = false
        view.maximumNumberOfLines = style.keyword("whiteSpace", default: "normal") == "nowrap" ? 1 : 0
        view.lineBreakMode = style.keyword("whiteSpace", default: "normal") == "nowrap" ? .byClipping : .byWordWrapping
        view.alignment = switch style.keyword("textAlign", default: "start") {
        case "center": .center
        case "right", "end": .right
        default: .left
        }
        view.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        view.setContentCompressionResistancePriority(.required, for: .vertical)
        attachUnresolvedOverlay(to: view, style: issueStyle)
        return view
    }
}

public enum DuiAppKitNativeRenderer {
    @MainActor public static func makeView(
        model: SourceModel,
        environment: RenderEnvironment,
        unresolvedLabels: Bool = true,
        frameStore: DuiMacFrameStore? = nil,
        diagnosticsStore: DuiDiagnosticStore? = nil
    ) -> NSView {
        AppKitNativeModelView(
            model: model,
            environment: environment,
            unresolvedLabels: unresolvedLabels,
            frameStore: frameStore,
            diagnosticsStore: diagnosticsStore
        )
    }
}
