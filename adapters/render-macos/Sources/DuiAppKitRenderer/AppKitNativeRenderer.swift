import AppKit
import DuiMacModel

private final class NativeUnresolvedOverlayView: NSView {
    var label = ""
    override var isFlipped: Bool { true }
    override var isOpaque: Bool { false }
    override func draw(_ dirtyRect: NSRect) {
        RGBAColor(hex: "#f4f4f4")!.nsColor.setFill()
        NSBezierPath(rect: bounds).fill()
        RGBAColor(hex: "#777777")!.nsColor.setStroke()
        NSBezierPath(rect: bounds).stroke()
        let attributes: [NSAttributedString.Key: Any] = [
            .font: NSFont.systemFont(ofSize: 8),
            .foregroundColor: RGBAColor(hex: "#555555")!.nsColor,
        ]
        NSAttributedString(string: label, attributes: attributes).draw(at: CGPoint(x: bounds.minX + 3, y: bounds.minY + 3))
    }
}

private final class NativePaintView: NSView {
    var nativeStyle: NativeStyle?
    override var isFlipped: Bool { true }
    override var isOpaque: Bool { false }

    override func draw(_ dirtyRect: NSRect) {
        guard let style = nativeStyle else { return }
        let rect = bounds
        if let fill = style.background {
            fill.nsColor.setFill()
            bezierPath(rect: rect, radii: style.radii).fill()
        }
        if let edge = style.borders.top {
            edge.color.nsColor.setFill()
            NSBezierPath(rect: CGRect(x: rect.minX, y: rect.minY, width: rect.width, height: edge.width)).fill()
        }
        if let edge = style.borders.right {
            edge.color.nsColor.setFill()
            NSBezierPath(rect: CGRect(x: rect.maxX - edge.width, y: rect.minY, width: edge.width, height: rect.height)).fill()
        }
        if let edge = style.borders.bottom {
            edge.color.nsColor.setFill()
            NSBezierPath(rect: CGRect(x: rect.minX, y: rect.maxY - edge.width, width: rect.width, height: edge.width)).fill()
        }
        if let edge = style.borders.left {
            edge.color.nsColor.setFill()
            NSBezierPath(rect: CGRect(x: rect.minX, y: rect.minY, width: edge.width, height: rect.height)).fill()
        }
    }

    private func bezierPath(rect: CGRect, radii: CornerRadii) -> NSBezierPath {
        let tl = min(radii.topLeft, min(rect.width, rect.height) / 2)
        let tr = min(radii.topRight, min(rect.width, rect.height) / 2)
        let br = min(radii.bottomRight, min(rect.width, rect.height) / 2)
        let bl = min(radii.bottomLeft, min(rect.width, rect.height) / 2)
        let path = NSBezierPath()
        func arc(_ center: CGPoint, _ radius: Double, _ start: Double, _ end: Double) {
            guard radius > 0 else { return }
            for index in 0...16 {
                let theta = (start + (end - start) * Double(index) / 16) * .pi / 180
                path.line(to: CGPoint(x: center.x + radius * cos(theta), y: center.y + radius * sin(theta)))
            }
        }
        path.move(to: CGPoint(x: rect.minX + tl, y: rect.minY))
        path.line(to: CGPoint(x: rect.maxX - tr, y: rect.minY))
        arc(CGPoint(x: rect.maxX - tr, y: rect.minY + tr), tr, -90, 0)
        path.line(to: CGPoint(x: rect.maxX, y: rect.maxY - br))
        arc(CGPoint(x: rect.maxX - br, y: rect.maxY - br), br, 0, 90)
        path.line(to: CGPoint(x: rect.minX + bl, y: rect.maxY))
        arc(CGPoint(x: rect.minX + bl, y: rect.maxY - bl), bl, 90, 180)
        path.line(to: CGPoint(x: rect.minX, y: rect.minY + tl))
        arc(CGPoint(x: rect.minX + tl, y: rect.minY + tl), tl, 180, 270)
        path.close()
        return path
    }}

@MainActor
public final class AppKitNativeModelView: NSView {
    private let model: SourceModel
    private let environment: RenderEnvironment

    public init(model: SourceModel, environment: RenderEnvironment) {
        self.model = model
        self.environment = environment
        super.init(frame: CGRect(x: 0, y: 0, width: environment.viewportWidth, height: environment.viewportHeight))
        wantsLayer = true
        // CSS root-background propagation: the root element background paints the canvas.
        var canvas = NSColor.white.cgColor
        if let component = model.components.first, case .element(let rootElement) = component.root {
            let rootStyle = NativeStyle(declarations: rootElement.style, environment: environment)
            if let fill = rootStyle.background { canvas = NSColor(red: fill.red, green: fill.green, blue: fill.blue, alpha: fill.alpha).cgColor }
        }
        layer?.backgroundColor = canvas
        build()
    }

    required init?(coder: NSCoder) { nil }

    public override var isFlipped: Bool { true }

    private func build() {
        guard let component = model.components.first, case .element(let root) = component.root else { return }
        let rootView = makeView(root)
        addSubview(rootView)
        rootView.translatesAutoresizingMaskIntoConstraints = false
        NSLayoutConstraint.activate([
            rootView.leadingAnchor.constraint(equalTo: leadingAnchor),
            rootView.topAnchor.constraint(equalTo: topAnchor),
            rootView.widthAnchor.constraint(equalToConstant: CGFloat(environment.viewportWidth)),
            rootView.heightAnchor.constraint(equalToConstant: CGFloat(environment.viewportHeight)),
        ])
    }

    private func makeView(_ element: ElementNode) -> NativePaintView {
        let style = NativeStyle(declarations: element.style, environment: environment)
        let view = NativePaintView()
        view.nativeStyle = style
        view.translatesAutoresizingMaskIntoConstraints = false

        if let width = style.width {
            let constraint = view.widthAnchor.constraint(equalToConstant: CGFloat(width))
            constraint.priority = style.minWidth == nil && style.maxWidth == nil ? .required : .defaultHigh
            constraint.isActive = true
        }
        if let height = style.height {
            let constraint = view.heightAnchor.constraint(equalToConstant: CGFloat(height))
            constraint.priority = style.minHeight == nil && style.maxHeight == nil ? .required : .defaultHigh
            constraint.isActive = true
        }
        if let minWidth = style.minWidth {
            view.widthAnchor.constraint(greaterThanOrEqualToConstant: CGFloat(minWidth)).isActive = true
        }
        if let maxWidth = style.maxWidth {
            view.widthAnchor.constraint(lessThanOrEqualToConstant: CGFloat(maxWidth)).isActive = true
        }
        if let minHeight = style.minHeight {
            view.heightAnchor.constraint(greaterThanOrEqualToConstant: CGFloat(minHeight)).isActive = true
        }
        if let maxHeight = style.maxHeight {
            view.heightAnchor.constraint(lessThanOrEqualToConstant: CGFloat(maxHeight)).isActive = true
        }

        guard !element.children.isEmpty else { return view }
        let childViews = element.children.map { child -> (ModelNode, NativeStyle, NSView) in
            let childView = makeNodeView(child)
            view.addSubview(childView)
            let declarations: [StyleDeclaration]
            switch child {
            case .element(let childElement): declarations = childElement.style
            case .layer(let layer): declarations = layer.style
            default: declarations = []
            }
            return (child, NativeStyle(declarations: declarations, environment: environment), childView)
        }
        let horizontal = style.keyword("direction", default: "column") == "row"
        var constraints: [NSLayoutConstraint] = []
        var previous: (NativeStyle, NSView)?
        for (_, childStyle, childView) in childViews {
            let dx = childStyle.left - childStyle.right
            let dy = childStyle.top - childStyle.bottom
            if horizontal {
                let leading = style.paddingStart + childStyle.marginStart + dx + (previous.map { $0.0.marginEnd } ?? 0)
                if let previous {
                    let spacingConstant = (style.columnGap ?? 0) + childStyle.marginStart + dx + previous.0.marginEnd
                    constraints.append(childView.leadingAnchor.constraint(equalTo: previous.1.trailingAnchor, constant: CGFloat(spacingConstant)))
                } else {
                    constraints.append(childView.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: CGFloat(leading)))
                }
                constraints.append(childView.topAnchor.constraint(equalTo: view.topAnchor, constant: CGFloat(style.paddingTop + childStyle.marginTop + dy)))
            } else {
                constraints.append(childView.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: CGFloat(style.paddingStart + childStyle.marginStart + dx)))
                if childStyle.fillWidth, childStyle.width == nil {
                    // CSS block layout: block-level boxes stretch to the containing width.
                    let fill = childView.widthAnchor.constraint(equalTo: view.widthAnchor, constant: CGFloat(-(style.paddingStart + style.paddingEnd + childStyle.marginStart + childStyle.marginEnd)))
                    fill.priority = .defaultHigh
                    constraints.append(fill)
                }
                let top = style.paddingTop + childStyle.marginTop + dy + (previous.map { $0.0.marginBottom } ?? 0)
                if let previous {
                    constraints.append(childView.topAnchor.constraint(equalTo: previous.1.bottomAnchor, constant: CGFloat((style.rowGap ?? 0) + top - style.paddingTop)))
                } else {
                    constraints.append(childView.topAnchor.constraint(equalTo: view.topAnchor, constant: CGFloat(top)))
                }
            }
            previous = (childStyle, childView)
        }
        if let (_, childStyle, childView) = childViews.last {
            if style.width == nil && !style.fillWidth {
                constraints.append(childView.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: CGFloat(-(style.paddingEnd + childStyle.marginEnd))))
            }
            if style.height == nil && !style.fillHeight {
                constraints.append(childView.bottomAnchor.constraint(equalTo: view.bottomAnchor, constant: CGFloat(-(style.paddingBottom + childStyle.marginBottom))))
            }
        }
        NSLayoutConstraint.activate(constraints)
        return view
    }

    private func makeNodeView(_ node: ModelNode) -> NSView {
        switch node {
        case .element(let element):
            return makeView(element)
        case .text(let text):
            let label = NSTextField(labelWithString: text.parts.map(exprText).joined())
            label.font = NSFont.systemFont(ofSize: 14)
            label.translatesAutoresizingMaskIntoConstraints = false
            return label
        case .fragment(let fragment):
            let container = NativePaintView()
            container.translatesAutoresizingMaskIntoConstraints = false
            var previous: NSView?
            var constraints: [NSLayoutConstraint] = []
            for child in fragment.children {
                let childView = makeNodeView(child)
                container.addSubview(childView)
                childView.translatesAutoresizingMaskIntoConstraints = false
                constraints.append(childView.leadingAnchor.constraint(equalTo: container.leadingAnchor))
                if let previous {
                    constraints.append(childView.topAnchor.constraint(equalTo: previous.bottomAnchor))
                } else {
                    constraints.append(childView.topAnchor.constraint(equalTo: container.topAnchor))
                }
                previous = childView
            }
            if let previous {
                constraints.append(container.bottomAnchor.constraint(equalTo: previous.bottomAnchor))
            }
            NSLayoutConstraint.activate(constraints)
            return container
        case .placeholder(let placeholder):
            return makePlaceholderView(placeholder.reason)
        case .layer(let layer):
            let container = NativePaintView()
            container.translatesAutoresizingMaskIntoConstraints = false
            for child in layer.children {
                let childView = makeNodeView(child)
                container.addSubview(childView)
            }
            return container
        case .unsupported(let unsupported):
            return makePlaceholderView("unsupported: \(unsupported.nodeKind)")
        }
    }

    private func makePlaceholderView(_ reason: String) -> NSView {
        let container = NSView()
        container.wantsLayer = true
        container.layer?.backgroundColor = NSColor(red: 1, green: 0.97, blue: 0.92, alpha: 1).cgColor
        container.layer?.borderColor = NSColor(red: 0.85, green: 0.45, blue: 0.02, alpha: 1).cgColor
        container.layer?.borderWidth = 1
        container.translatesAutoresizingMaskIntoConstraints = false
        let label = NSTextField(labelWithString: reason)
        label.font = NSFont.systemFont(ofSize: 10)
        label.textColor = NSColor(red: 0.6, green: 0.3, blue: 0, alpha: 1)
        label.translatesAutoresizingMaskIntoConstraints = false
        container.addSubview(label)
        NSLayoutConstraint.activate([
            label.leadingAnchor.constraint(equalTo: container.leadingAnchor, constant: 6),
            label.topAnchor.constraint(equalTo: container.topAnchor, constant: 6),
            container.heightAnchor.constraint(greaterThanOrEqualToConstant: 44),
        ])
        return container
    }
}

private func exprText(_ expr: Expr) -> String {
    guard case .literal(let value) = expr, case .string(let text) = value else { return "" }
    return text
}

public enum DuiAppKitNativeRenderer {
    @MainActor public static func makeView(model: SourceModel, environment: RenderEnvironment) -> NSView {
        AppKitNativeModelView(model: model, environment: environment)
    }
}
