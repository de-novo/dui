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
        layer?.backgroundColor = NSColor.white.cgColor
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

        let children = element.children.compactMap { child -> ElementNode? in
            if case .element(let childElement) = child { return childElement }
            return nil
        }
        guard !children.isEmpty else { return view }
        let childViews = children.map { child -> (ElementNode, NativeStyle, NativePaintView) in
            let childStyle = NativeStyle(declarations: child.style, environment: environment)
            let childView = makeView(child)
            view.addSubview(childView)
            return (child, childStyle, childView)
        }
        let horizontal = style.keyword("direction", default: "column") == "row"
        var constraints: [NSLayoutConstraint] = []
        var previous: (NativeStyle, NativePaintView)?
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
        if let property = style.unresolvedProperties.first {
            let overlay = NativeUnresolvedOverlayView()
            overlay.label = "unresolved: \(property)"
            overlay.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(overlay)
            NSLayoutConstraint.activate([
                overlay.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 2),
                overlay.topAnchor.constraint(equalTo: view.topAnchor, constant: 2),
                overlay.widthAnchor.constraint(equalToConstant: 150),
                overlay.heightAnchor.constraint(equalToConstant: 16),
            ])
        }
        return view
    }
}

public enum DuiAppKitNativeRenderer {
    @MainActor public static func makeView(model: SourceModel, environment: RenderEnvironment) -> NSView {
        AppKitNativeModelView(model: model, environment: environment)
    }
}
