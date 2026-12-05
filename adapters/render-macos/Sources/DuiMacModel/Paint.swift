import AppKit
import Foundation

extension ModelSceneBuilder {
    func emit(_ box: LayoutBox, parentTransform: Affine2D, clip inheritedClip: CGRect?, primitives: inout [ScenePrimitive]) {
        if keyword(box.style, "display", default: "block") == "none" { return }
        let localTransform = transform(for: box)
        let transform = parentTransform.concatenated(after: localTransform)
        let opacity = max(0, min(1, box.opacity))
        var clip = inheritedClip
        let overflowX = keyword(box.style, "overflowX", default: "visible")
        let overflowY = keyword(box.style, "overflowY", default: "visible")
        let clipsX = overflowX != "visible"
        let clipsY = overflowY != "visible"
        if clipsX || clipsY {
            let paddingClip = box.frame.insetBy(dx: box.border.left, dy: box.border.top)
            clip = clip?.intersection(paddingClip) ?? paddingClip
        }

        if box.nodeKind == "text" {
            emitText(box, transform: transform, clip: clip, opacity: opacity, primitives: &primitives)
            return
        }
        if box.nodeKind == "placeholder" || box.nodeKind == "unsupported" {
            primitives.append(.placeholder(PlaceholderPrimitive(
                frame: box.frame,
                label: box.text ?? box.nodeKind,
                opacity: opacity,
                transform: transform,
                clip: clip
            )))
            return
        }

        let visual = boxPrimitive(box, transform: transform, clip: clip, opacity: opacity)
        if visual.frame.width > 0 || visual.frame.height > 0 {
            primitives.append(.box(visual))
        }

        let sortedChildren = box.children.enumerated().sorted { lhs, rhs in
            let lz = zIndex(lhs.element)
            let rz = zIndex(rhs.element)
            if lz == rz { return lhs.offset < rhs.offset }
            return lz < rz
        }
        for child in sortedChildren.map(\.element) {
            emit(child, parentTransform: transform, clip: clip, primitives: &primitives)
        }

        for property in box.style.unresolvedProperties {
            let label = "unresolved: \(property)"
            let width = min(max(80, box.frame.width - 4), 150)
            primitives.append(.placeholder(PlaceholderPrimitive(
                frame: CGRect(x: box.frame.minX + 2, y: box.frame.minY + 2, width: width, height: 16),
                label: label,
                opacity: opacity,
                transform: transform,
                clip: clip
            )))
        }
    }

    private func zIndex(_ box: LayoutBox) -> Int {
        if case .keyword(let auto) = box.style.values["zIndex"], auto == "auto" { return 0 }
        return Int(number(box.style, "zIndex", default: 0))
    }

    private func transform(for box: LayoutBox) -> Affine2D {
        guard case .transforms(let operations) = box.style.values["transform"], !operations.isEmpty else {
            return .identity
        }
        let fontSize = fontSize(for: box.style, parent: ComputedStyle(), containerWidth: box.frame.width, containerHeight: box.frame.height)
        let centerX = box.frame.midX
        let centerY = box.frame.midY
        let originValue = { (property: String, axis: Axis, center: Double) -> Double? in
            guard let value = box.style.values[property] else { return center }
            return self.resolveStyleLength(value, property: property, axis: axis, fontSize: fontSize, containerWidth: box.frame.width, containerHeight: box.frame.height)
        }
        guard
            let originX = originValue("transformOriginX", .width, centerX),
            let originY = originValue("transformOriginY", .height, centerY)
        else {
            // A present but unresolved origin is not the CSS initial center. Dropping the
            // transform is conservative; silently rotating or scaling around center would invent it.
            return .identity
        }
        var operationsMatrix = Affine2D.identity
        for operation in operations {
            let next: Affine2D
            switch operation {
            case .translate(let xLength, let yLength):
                let tx = resolve(xLength, property: "transform", axis: .width, fontSize: fontSize, containerWidth: box.frame.width, containerHeight: box.frame.height)
                let ty = resolve(yLength, property: "transform", axis: .height, fontSize: fontSize, containerWidth: box.frame.width, containerHeight: box.frame.height)
                next = .translation(x: tx, y: ty)
            case .scale(let x, let y):
                next = .scale(x: x, y: y)
            case .rotate(let degrees):
                next = .rotation(degrees: degrees)
            }
            operationsMatrix = next.concatenated(after: operationsMatrix)
        }
        return Affine2D.translation(x: originX, y: originY)
            .concatenated(after: operationsMatrix)
            .concatenated(after: .translation(x: -originX, y: -originY))
    }

    private func boxPrimitive(_ box: LayoutBox, transform: Affine2D, clip: CGRect?, opacity: Double) -> BoxPrimitive {
        var fill = color(box.style, "background")
        var radii = CornerRadii()
        let containerWidth = max(1, box.frame.width)
        let containerHeight = max(1, box.frame.height)
        radii.topLeft = resolveStyleLength(box.style.values["borderTopLeftRadius"], property: "borderTopLeftRadius", axis: .width, fontSize: 16, containerWidth: containerWidth, containerHeight: containerHeight)
            ?? resolveStyleLength(box.style.values["borderRadius"], property: "borderRadius", axis: .width, fontSize: 16, containerWidth: containerWidth, containerHeight: containerHeight) ?? 0
        radii.topRight = resolveStyleLength(box.style.values["borderTopRightRadius"], property: "borderTopRightRadius", axis: .width, fontSize: 16, containerWidth: containerWidth, containerHeight: containerHeight)
            ?? resolveStyleLength(box.style.values["borderRadius"], property: "borderRadius", axis: .width, fontSize: 16, containerWidth: containerWidth, containerHeight: containerHeight) ?? 0
        radii.bottomRight = resolveStyleLength(box.style.values["borderBottomRightRadius"], property: "borderBottomRightRadius", axis: .width, fontSize: 16, containerWidth: containerWidth, containerHeight: containerHeight)
            ?? resolveStyleLength(box.style.values["borderRadius"], property: "borderRadius", axis: .width, fontSize: 16, containerWidth: containerWidth, containerHeight: containerHeight) ?? 0
        radii.bottomLeft = resolveStyleLength(box.style.values["borderBottomLeftRadius"], property: "borderBottomLeftRadius", axis: .width, fontSize: 16, containerWidth: containerWidth, containerHeight: containerHeight)
            ?? resolveStyleLength(box.style.values["borderRadius"], property: "borderRadius", axis: .width, fontSize: 16, containerWidth: containerWidth, containerHeight: containerHeight) ?? 0

        var borders = BorderEdges()
        let uniformColor = color(box.style, "borderColor") ?? RGBAColor(red: 0, green: 0, blue: 0)
        let uniformStyle = keyword(box.style, "borderStyle", default: "none")
        func edge(width: Double, colorProperty: String, styleProperty: String) -> BorderEdge? {
            guard width > 0 else { return nil }
            let style = keyword(box.style, styleProperty, default: uniformStyle)
            guard style != "none", style != "hidden" else { return nil }
            let edgeColor = color(box.style, colorProperty) ?? uniformColor
            return BorderEdge(width: width, color: edgeColor, style: style)
        }
        borders.top = edge(width: box.border.top, colorProperty: "borderTopColor", styleProperty: "borderTopStyle")
        borders.right = edge(width: box.border.right, colorProperty: "borderRightColor", styleProperty: "borderRightStyle")
        borders.bottom = edge(width: box.border.bottom, colorProperty: "borderBottomColor", styleProperty: "borderBottomStyle")
        borders.left = edge(width: box.border.left, colorProperty: "borderLeftColor", styleProperty: "borderLeftStyle")

        let shadows = shadows(for: box)
        var dots: DotPattern? = nil
        if let dotColor = color(box.style, "dotColor") {
            let radius = resolveStyleLength(box.style.values["dotRadius"], property: "dotRadius", axis: .width, fontSize: 16, containerWidth: containerWidth, containerHeight: containerHeight) ?? 2
            let tileWidth = resolveStyleLength(box.style.values["tileWidth"], property: "tileWidth", axis: .width, fontSize: 16, containerWidth: containerWidth, containerHeight: containerHeight) ?? 12
            let tileHeight = resolveStyleLength(box.style.values["tileHeight"], property: "tileHeight", axis: .height, fontSize: 16, containerWidth: containerWidth, containerHeight: containerHeight) ?? 12
            dots = DotPattern(radius: radius, color: dotColor, tileWidth: tileWidth, tileHeight: tileHeight)
        }

        let overflowX = keyword(box.style, "overflowX", default: "visible")
        let overflowY = keyword(box.style, "overflowY", default: "visible")
        let horizontalScrollbar = overflowX == "scroll" || (overflowX == "auto" && box.contentHeight > 0 && box.frame.width < intrinsicChildrenWidth(box))
        let verticalScrollbar = overflowY == "scroll" || (overflowY == "auto" && box.contentHeight > box.frame.height - box.padding.vertical - box.border.vertical)

        if let role = box.role {
            switch role {
            case "button":
                if fill == nil { fill = RGBAColor(hex: "#007aff") }
                if radii.topLeft == 0 { radii = CornerRadii(6) }
            case "textField":
                if fill == nil { fill = RGBAColor(hex: "#ffffff") }
                if borders.isEmpty {
                    let edge = BorderEdge(width: 1, color: RGBAColor(hex: "#8e8e93")!, style: "solid")
                    borders = BorderEdges(top: edge, right: edge, bottom: edge, left: edge)
                }
                if radii.topLeft == 0 { radii = CornerRadii(5) }
            case "image":
                if fill == nil { fill = RGBAColor(hex: "#d1d1d6") }
            case "scroll":
                if fill == nil { fill = RGBAColor(hex: "#f2f2f7") }
            default: break
            }
        }

        let backdropBlur = resolveStyleLength(box.style.values["backdropBlur"], property: "backdropBlur", axis: .width, fontSize: 16, containerWidth: containerWidth, containerHeight: containerHeight)
        return BoxPrimitive(
            id: box.id,
            frame: box.frame,
            fill: fill,
            radii: radii,
            borders: borders,
            shadows: shadows,
            dotPattern: dots,
            opacity: opacity,
            transform: transform,
            clip: clip,
            role: box.role,
            backdropBlur: backdropBlur,
            horizontalScrollbar: horizontalScrollbar || box.role == "scroll",
            verticalScrollbar: verticalScrollbar || box.role == "scroll"
        )
    }

    private func intrinsicChildrenWidth(_ box: LayoutBox) -> Double {
        box.children.map { $0.frame.maxX - box.frame.minX }.max() ?? 0
    }

    private func shadows(for box: LayoutBox) -> [ShadowSpec] {
        if case .keyword(let text) = box.style.values["boxShadow"] {
            return parseBoxShadows(text)
        }
        let x = resolveStyleLength(box.style.values["shadowX"], property: "shadowX", axis: .width, fontSize: 16, containerWidth: box.frame.width, containerHeight: box.frame.height)
        let y = resolveStyleLength(box.style.values["shadowY"], property: "shadowY", axis: .height, fontSize: 16, containerWidth: box.frame.width, containerHeight: box.frame.height)
        let blur = resolveStyleLength(box.style.values["shadowBlur"], property: "shadowBlur", axis: .width, fontSize: 16, containerWidth: box.frame.width, containerHeight: box.frame.height)
        let spread = resolveStyleLength(box.style.values["shadowSpread"], property: "shadowSpread", axis: .width, fontSize: 16, containerWidth: box.frame.width, containerHeight: box.frame.height)
        let shadowColor = color(box.style, "shadowColor")
        guard x != nil || y != nil || blur != nil || spread != nil || shadowColor != nil else { return [] }
        return [ShadowSpec(
            x: x ?? 0,
            y: y ?? 0,
            blur: blur ?? 0,
            spread: spread ?? 0,
            color: shadowColor ?? RGBAColor(red: 0, green: 0, blue: 0, alpha: 1)
        )]
    }

    private func parseBoxShadows(_ text: String) -> [ShadowSpec] {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed == "none" || trimmed.isEmpty { return [] }
        return splitShadowList(trimmed).compactMap { layer in
            var lengths: [Double] = []
            var color = RGBAColor(red: 0, green: 0, blue: 0, alpha: 1)
            var inset = false
            for part in layer.split(whereSeparator: { $0 == " " || $0 == "\t" }).map(String.init) {
                if part == "inset" {
                    inset = true
                } else if part.hasPrefix("#"), let parsed = RGBAColor(hex: part) {
                    color = parsed
                } else if part.hasSuffix("px"), let value = Double(part.dropLast(2)) {
                    lengths.append(value)
                } else if let value = Double(part) {
                    lengths.append(value)
                }
            }
            guard lengths.count >= 2 else { return nil }
            return ShadowSpec(
                x: lengths[0],
                y: lengths[1],
                blur: lengths.count > 2 ? lengths[2] : 0,
                spread: lengths.count > 3 ? lengths[3] : 0,
                color: color,
                inset: inset
            )
        }
    }

    private func splitShadowList(_ text: String) -> [String] {
        var result: [String] = []
        var current = ""
        var depth = 0
        for character in text {
            if character == "(" { depth += 1 }
            if character == ")" { depth = max(0, depth - 1) }
            if character == ",", depth == 0 {
                result.append(current.trimmingCharacters(in: .whitespaces))
                current = ""
            } else {
                current.append(character)
            }
        }
        if !current.trimmingCharacters(in: .whitespaces).isEmpty {
            result.append(current.trimmingCharacters(in: .whitespaces))
        }
        return result
    }

    private func emitText(_ box: LayoutBox, transform: Affine2D, clip: CGRect?, opacity: Double, primitives: inout [ScenePrimitive]) {
        let style = box.style
        let font = fontSpec(for: style, containerWidth: box.frame.width, containerHeight: box.frame.height)
        let textColor = color(style, "color") ?? RGBAColor(red: 0, green: 0, blue: 0)
        let letterSpacing = resolveStyleLength(style.values["letterSpacing"], property: "letterSpacing", axis: .font, fontSize: font.size, containerWidth: box.frame.width, containerHeight: box.frame.height) ?? 0
        let decoration = keyword(style, "textDecorationLine", default: "none")
        let lines = box.textLines.map { line in
            TextLinePrimitive(
                text: line.text,
                frame: line.frame.offsetBy(dx: box.frame.minX, dy: box.frame.minY),
                font: font,
                color: textColor,
                letterSpacing: letterSpacing,
                wordSpacing: line.wordSpacing,
                decoration: decoration == "none" ? nil : decoration,
                opacity: opacity,
                transform: transform,
                clip: clip
            )
        }
        primitives.append(.text(TextPrimitive(id: box.id, lines: lines)))
    }
}
