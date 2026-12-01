import DuiMacModel
import SwiftUI

struct DuiChildLayoutInfo: @unchecked Sendable {
    var style: SwiftUIResolvedStyle
    var intrinsic: Bool
}

struct DuiChildLayoutKey: LayoutValueKey {
    static let defaultValue = DuiChildLayoutInfo(style: SwiftUIResolvedStyle(), intrinsic: false)
}

private struct EdgeValues {
    var top: CGFloat = 0
    var right: CGFloat = 0
    var bottom: CGFloat = 0
    var left: CGFloat = 0
    var horizontal: CGFloat { left + right }
    var vertical: CGFloat { top + bottom }
}

private struct PlannedChild {
    var index: Int
    var frame: CGRect
    var zIndex: Double
}

private struct Plan {
    var size: CGSize
    var children: [PlannedChild]
}

struct DuiElementLayout: Layout {
    let style: SwiftUIResolvedStyle
    let resolver: SwiftUIStyleResolver

    private func scalar(_ values: [String: StyleValue], _ property: String, axis: SwiftUILengthAxis, cw: CGFloat, ch: CGFloat, font: CGFloat = 16) -> CGFloat? {
        resolver.scalar(values[property], axis: axis, fontSize: Double(font), containerWidth: Double(cw), containerHeight: Double(ch)).map { CGFloat($0) }
    }

    private func fontSize(cw: CGFloat, ch: CGFloat) -> CGFloat {
        scalar(style.values, "fontSize", axis: .font, cw: cw, ch: ch) ?? 16
    }

    private func logicalEdges(_ values: [String: StyleValue], prefix: String, cw: CGFloat, ch: CGFloat) -> EdgeValues {
        let font = scalar(values, "fontSize", axis: .font, cw: cw, ch: ch) ?? 16
        let start = scalar(values, "\(prefix)Start", axis: .horizontal, cw: cw, ch: ch, font: font) ?? 0
        let end = scalar(values, "\(prefix)End", axis: .horizontal, cw: cw, ch: ch, font: font) ?? 0
        let rtl = (values["writingDirection"].flatMap { value -> String? in
            if case .keyword(let keyword) = value { return keyword }
            return nil
        }) == "rtl"
        return EdgeValues(
            top: scalar(values, "\(prefix)Top", axis: .horizontal, cw: cw, ch: ch, font: font) ?? 0,
            right: rtl ? start : end,
            bottom: scalar(values, "\(prefix)Bottom", axis: .horizontal, cw: cw, ch: ch, font: font) ?? 0,
            left: rtl ? end : start
        )
    }

    private func borderEdges(cw: CGFloat, ch: CGFloat) -> EdgeValues {
        let font = fontSize(cw: cw, ch: ch)
        func edge(_ name: String) -> CGFloat {
            scalar(style.values, name, axis: .horizontal, cw: cw, ch: ch, font: font)
                ?? scalar(style.values, "borderWidth", axis: .horizontal, cw: cw, ch: ch, font: font)
                ?? 0
        }
        return EdgeValues(top: edge("borderTopWidth"), right: edge("borderRightWidth"), bottom: edge("borderBottomWidth"), left: edge("borderLeftWidth"))
    }

    private func gap(horizontal: Bool, cw: CGFloat, ch: CGFloat) -> CGFloat {
        let font = fontSize(cw: cw, ch: ch)
        let axis: SwiftUILengthAxis = horizontal ? .horizontal : .vertical
        let specific = horizontal ? "columnGap" : "rowGap"
        return scalar(style.values, specific, axis: axis, cw: cw, ch: ch, font: font)
            ?? scalar(style.values, "gap", axis: axis, cw: cw, ch: ch, font: font)
            ?? 0
    }

    private func childInfo(_ view: LayoutSubview) -> DuiChildLayoutInfo { view[DuiChildLayoutKey.self] }
    private func visible(_ view: LayoutSubview) -> Bool { childInfo(view).style.keyword("display", default: "") != "none" }
    private func zIndex(_ style: SwiftUIResolvedStyle) -> Double { style.number("zIndex", default: 0) }

    private func mode() -> String {
        let direction = style.keyword("direction", default: "")
        if direction == "row" || direction == "column" || direction == "overlay" { return direction }
        let display = style.keyword("display", default: "block")
        return display == "flex" || display == "inline-flex" ? "row" : "block"
    }

    private struct Item {
        var index: Int
        var size: CGSize
        var margins: EdgeValues
        var main: CGFloat
        var grow: CGFloat
        var shrink: CGFloat
        var order: Int
        var zIndex: Double
    }

    private func plan(subviews: Subviews, cw: CGFloat?, ch: CGFloat?) -> Plan {
        let baseW = cw ?? CGFloat(resolver.environment.viewportWidth)
        let baseH = ch ?? CGFloat(resolver.environment.viewportHeight)
        var planned: [PlannedChild] = []
        switch mode() {
        case "overlay":
            var size = CGSize.zero
            for index in subviews.indices where visible(subviews[index]) {
                let measured = subviews[index].sizeThatFits(ProposedViewSize(width: cw, height: ch))
                planned.append(PlannedChild(index: index, frame: CGRect(origin: .zero, size: measured), zIndex: zIndex(childInfo(subviews[index]).style)))
                size.width = max(size.width, measured.width)
                size.height = max(size.height, measured.height)
            }
            return Plan(size: size, children: planned)
        case "row", "column":
            let horizontal = mode() == "row"
            var items: [Item] = []
            var absolute: [PlannedChild] = []
            for index in subviews.indices where visible(subviews[index]) {
                let info = childInfo(subviews[index])
                let margins = logicalEdges(info.style.values, prefix: "margin", cw: baseW, ch: baseH)
                var measured = subviews[index].sizeThatFits(ProposedViewSize(
                    width: horizontal ? nil : cw.map { max(0, $0 - margins.horizontal) },
                    height: horizontal ? nil : nil
                ))
                if let basis = scalar(info.style.values, "flexBasis", axis: horizontal ? .horizontal : .vertical, cw: baseW, ch: baseH) {
                    if horizontal { measured.width = basis } else { measured.height = basis }
                }
                if info.style.keyword("position", default: "static") == "absolute" || info.style.keyword("position", default: "static") == "fixed" {
                    absolute.append(PlannedChild(index: index, frame: positionedFrame(index: index, subviews: subviews, size: measured, margins: margins, cw: cw, ch: ch), zIndex: zIndex(info.style)))
                    continue
                }
                items.append(Item(
                    index: index,
                    size: measured,
                    margins: margins,
                    main: horizontal ? measured.width : measured.height,
                    grow: CGFloat(max(0, info.style.number("grow", default: 0))),
                    shrink: CGFloat(max(0, info.style.number("shrink", default: 1))),
                    order: Int(info.style.number("order", default: 0)),
                    zIndex: zIndex(info.style)
                ))
            }
            items.sort { $0.order == $1.order ? $0.index < $1.index : $0.order < $1.order }
            let mainGap = gap(horizontal: horizontal, cw: baseW, ch: baseH)
            let containerMain = horizontal ? cw : ch
            var used = items.reduce(0) { total, item in
                total + item.main + (horizontal ? item.margins.horizontal : item.margins.vertical)
            } + mainGap * CGFloat(max(0, items.count - 1))
            var free = (containerMain ?? used) - used
            let growTotal = items.reduce(0) { $0 + $1.grow }
            if free > 0, growTotal > 0 {
                for i in items.indices {
                    let extra = free * items[i].grow / growTotal
                    items[i].main += extra
                    if horizontal { items[i].size.width += extra } else { items[i].size.height += extra }
                }
            } else if free < 0 {
                let shrinkTotal = items.reduce(0) { $0 + $1.shrink * max(1, $1.main) }
                if shrinkTotal > 0 {
                    for i in items.indices {
                        let reduction = min(items[i].main, -free * items[i].shrink * max(1, items[i].main) / shrinkTotal)
                        items[i].main -= reduction
                        if horizontal { items[i].size.width -= reduction } else { items[i].size.height -= reduction }
                    }
                }
            }
            used = items.reduce(0) { total, item in
                total + item.main + (horizontal ? item.margins.horizontal : item.margins.vertical)
            } + mainGap * CGFloat(max(0, items.count - 1))
            free = (containerMain ?? used) - used
            var cursor: CGFloat = 0
            var itemGap = mainGap
            switch style.keyword("justifyContent", default: "start") {
            case "center": cursor = max(0, free / 2)
            case "end": cursor = max(0, free)
            case "spaceBetween": if items.count > 1 { itemGap += max(0, free) / CGFloat(items.count - 1) }
            case "spaceEvenly":
                itemGap += max(0, free) / CGFloat(items.count + 1)
                cursor = itemGap
            default: break
            }
            var crossMax: CGFloat = 0
            var mainMax: CGFloat = 0
            let align = style.keyword("alignItems", default: "stretch")
            for item in items {
                let marginMainStart = horizontal ? item.margins.left : item.margins.top
                let marginCrossStart = horizontal ? item.margins.top : item.margins.left
                let marginCrossEnd = horizontal ? item.margins.bottom : item.margins.right
                let cross = horizontal ? item.size.height : item.size.width
                var crossSize = cross
                let crossAvailable = horizontal ? ch : cw
                if align == "stretch", let crossAvailable {
                    crossSize = max(0, crossAvailable - marginCrossStart - marginCrossEnd)
                }
                var crossPos = marginCrossStart
                if align == "center", let crossAvailable { crossPos = max(0, (crossAvailable - cross) / 2) }
                if align == "end", let crossAvailable { crossPos = max(0, crossAvailable - cross - marginCrossEnd) }
                var childSize = item.size
                if align == "stretch" {
                    if horizontal { childSize.height = crossSize } else { childSize.width = crossSize }
                }
                let mainPos = cursor + marginMainStart
                let frame = horizontal
                    ? CGRect(x: mainPos, y: crossPos, width: max(0, childSize.width), height: max(0, childSize.height))
                    : CGRect(x: crossPos, y: mainPos, width: max(0, childSize.width), height: max(0, childSize.height))
                planned.append(PlannedChild(index: item.index, frame: frame, zIndex: item.zIndex))
                cursor += item.main + (horizontal ? item.margins.horizontal : item.margins.vertical) + itemGap
                crossMax = max(crossMax, cross + marginCrossStart + marginCrossEnd)
                mainMax = max(mainMax, mainPos + item.main + (horizontal ? item.margins.right : item.margins.bottom))
            }
            planned.append(contentsOf: absolute)
            let contentMain = containerMain ?? mainMax
            return Plan(
                size: horizontal ? CGSize(width: contentMain, height: ch ?? crossMax) : CGSize(width: cw ?? crossMax, height: contentMain),
                children: planned
            )
        default:
            let rowGap = gap(horizontal: false, cw: baseW, ch: baseH)
            var y: CGFloat = 0
            var width: CGFloat = 0
            for index in subviews.indices where visible(subviews[index]) {
                let info = childInfo(subviews[index])
                let margins = logicalEdges(info.style.values, prefix: "margin", cw: baseW, ch: baseH)
                let offer = cw.map { max(0, $0 - margins.horizontal) }
                var measured = subviews[index].sizeThatFits(ProposedViewSize(width: offer, height: nil))
                if !info.intrinsic, let offer, !info.style.has("width") { measured.width = offer }
                if info.style.keyword("position", default: "static") == "absolute" || info.style.keyword("position", default: "static") == "fixed" {
                    planned.append(PlannedChild(index: index, frame: positionedFrame(index: index, subviews: subviews, size: measured, margins: margins, cw: cw, ch: ch), zIndex: zIndex(info.style)))
                    continue
                }
                planned.append(PlannedChild(index: index, frame: CGRect(x: margins.left, y: y + margins.top, width: measured.width, height: measured.height), zIndex: zIndex(info.style)))
                y += margins.top + measured.height + margins.bottom + rowGap
                width = max(width, margins.horizontal + measured.width)
            }
            if !planned.isEmpty { y -= rowGap }
            return Plan(size: CGSize(width: width, height: max(0, y)), children: planned)
        }
    }

    private func positionedFrame(index: Int, subviews: Subviews, size: CGSize, margins: EdgeValues, cw: CGFloat?, ch: CGFloat?) -> CGRect {
        let values = childInfo(subviews[index]).style.values
        let baseW = cw ?? CGFloat(resolver.environment.viewportWidth)
        let baseH = ch ?? CGFloat(resolver.environment.viewportHeight)
        var x = margins.left
        var y = margins.top
        if let left = scalar(values, "left", axis: .horizontal, cw: baseW, ch: baseH) { x = left + margins.left }
        if let right = scalar(values, "right", axis: .horizontal, cw: baseW, ch: baseH), let cw { x = cw - right - margins.right - size.width }
        if let top = scalar(values, "top", axis: .vertical, cw: baseW, ch: baseH) { y = top + margins.top }
        if let bottom = scalar(values, "bottom", axis: .vertical, cw: baseW, ch: baseH), let ch { y = ch - bottom - margins.bottom - size.height }
        return CGRect(x: x, y: y, width: size.width, height: size.height)
    }

    private func metrics(proposal: ProposedViewSize) -> (padding: EdgeValues, border: EdgeValues, width: CGFloat?, height: CGFloat?, cw: CGFloat, ch: CGFloat) {
        let cw = proposal.width ?? CGFloat(resolver.environment.viewportWidth)
        let ch = proposal.height ?? CGFloat(resolver.environment.viewportHeight)
        let padding = logicalEdges(style.values, prefix: "padding", cw: cw, ch: ch)
        let border = borderEdges(cw: cw, ch: ch)
        var width = scalar(style.values, "width", axis: .horizontal, cw: cw, ch: ch)
        var height = scalar(style.values, "height", axis: .vertical, cw: cw, ch: ch)
        if style.keyword("width", default: "") == "fill" { width = proposal.width }
        if style.keyword("height", default: "") == "fill" { height = proposal.height }
        return (padding, border, width, height, cw, ch)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) -> CGSize {
        let m = metrics(proposal: proposal)
        let borderBox = style.keyword("boxSizing", default: "content-box") == "border-box"
        var contentW: CGFloat?
        var contentH: CGFloat?
        if let width = m.width {
            contentW = max(0, width - (borderBox ? m.padding.horizontal + m.border.horizontal : 0))
        } else if let proposed = proposal.width, proposed.isFinite {
            contentW = max(0, proposed - m.padding.horizontal - m.border.horizontal)
        }
        if let height = m.height {
            contentH = max(0, height - (borderBox ? m.padding.vertical + m.border.vertical : 0))
        } else if style.keyword("height", default: "") == "fill", let proposed = proposal.height, proposed.isFinite {
            contentH = max(0, proposed - m.padding.vertical - m.border.vertical)
        }
        let p = plan(subviews: subviews, cw: contentW, ch: contentH)
        var width = m.width.map { borderBox ? $0 : $0 + m.padding.horizontal + m.border.horizontal }
            ?? contentW.map { $0 + m.padding.horizontal + m.border.horizontal }
            ?? p.size.width + m.padding.horizontal + m.border.horizontal
        var height = m.height.map { borderBox ? $0 : $0 + m.padding.vertical + m.border.vertical }
            ?? contentH.map { $0 + m.padding.vertical + m.border.vertical }
            ?? p.size.height + m.padding.vertical + m.border.vertical
        if let minW = scalar(style.values, "minWidth", axis: .horizontal, cw: m.cw, ch: m.ch) { width = max(width, minW) }
        if let maxW = scalar(style.values, "maxWidth", axis: .horizontal, cw: m.cw, ch: m.ch) { width = min(width, maxW) }
        if let minH = scalar(style.values, "minHeight", axis: .vertical, cw: m.cw, ch: m.ch) { height = max(height, minH) }
        if let maxH = scalar(style.values, "maxHeight", axis: .vertical, cw: m.cw, ch: m.ch) { height = min(height, maxH) }
        return CGSize(width: max(0, width), height: max(0, height))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) {
        let m = metrics(proposal: ProposedViewSize(width: proposal.width ?? bounds.width, height: proposal.height ?? bounds.height))
        let contentW = max(0, bounds.width - m.padding.horizontal - m.border.horizontal)
        let contentH = max(0, bounds.height - m.padding.vertical - m.border.vertical)
        let p = plan(subviews: subviews, cw: contentW, ch: contentH)
        let origin = CGPoint(x: bounds.minX + m.border.left + m.padding.left, y: bounds.minY + m.border.top + m.padding.top)
        for child in p.children.sorted(by: { lhs, rhs in lhs.zIndex == rhs.zIndex ? lhs.index < rhs.index : lhs.zIndex < rhs.zIndex }) {
            let frame = child.frame
            subviews[child.index].place(
                at: CGPoint(x: origin.x + frame.minX, y: origin.y + frame.minY),
                anchor: .topLeading,
                proposal: ProposedViewSize(width: frame.width, height: frame.height)
            )
        }
    }
}
