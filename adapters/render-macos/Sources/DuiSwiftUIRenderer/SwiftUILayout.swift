import DuiMacModel
import SwiftUI

/// Child style facts needed only by the small flex layout below. Native stacks do not
/// read this key; it is the interface to the custom Layout cases documented in the PR.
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

private struct LayoutPlan {
    var size: CGSize
    var children: [PlannedChild]
}

/// SwiftUI has no native API for proportional flex-grow/shrink, flex-basis, or line
/// wrapping. This layout is deliberately limited to row/column flex containers. Block,
/// overlay, simple non-proportional flex, painting, padding, margins, sizing and
/// positioning stay in ordinary SwiftUI stacks and modifiers in SwiftUINativeRenderer.
struct DuiFlexLayout: Layout {
    let horizontal: Bool
    let wrapping: Bool
    let style: SwiftUIResolvedStyle
    let resolver: SwiftUIStyleResolver

    private struct Item {
        var index: Int
        var size: CGSize
        var margins: EdgeValues
        var main: CGFloat
        var cross: CGFloat
        var grow: CGFloat
        var shrink: CGFloat
        var order: Int
        var zIndex: Double
    }

    private struct Line {
        var items: [Item]
        var main: CGFloat
        var cross: CGFloat
    }

    private func scalar(_ values: [String: StyleValue], _ property: String, axis: SwiftUILengthAxis, cw: CGFloat, ch: CGFloat, font: CGFloat = 16) -> CGFloat? {
        resolver.scalar(values[property], axis: axis, fontSize: Double(font), containerWidth: Double(cw), containerHeight: Double(ch)).map { CGFloat($0) }
    }

    private func fontSize(_ values: [String: StyleValue], cw: CGFloat, ch: CGFloat) -> CGFloat {
        scalar(values, "fontSize", axis: .font, cw: cw, ch: ch) ?? 16
    }

    private func logicalEdges(_ values: [String: StyleValue], prefix: String, cw: CGFloat, ch: CGFloat) -> EdgeValues {
        let font = fontSize(values, cw: cw, ch: ch)
        let start = scalar(values, "\(prefix)Start", axis: .horizontal, cw: cw, ch: ch, font: font) ?? 0
        let end = scalar(values, "\(prefix)End", axis: .horizontal, cw: cw, ch: ch, font: font) ?? 0
        let rtl = style.keyword("writingDirection", default: "ltr") == "rtl"
        return EdgeValues(
            top: scalar(values, "\(prefix)Top", axis: .horizontal, cw: cw, ch: ch, font: font) ?? 0,
            right: rtl ? start : end,
            bottom: scalar(values, "\(prefix)Bottom", axis: .horizontal, cw: cw, ch: ch, font: font) ?? 0,
            left: rtl ? end : start
        )
    }

    private func childInfo(_ view: LayoutSubview) -> DuiChildLayoutInfo { view[DuiChildLayoutKey.self] }
    private func visible(_ view: LayoutSubview) -> Bool { childInfo(view).style.keyword("display", default: "") != "none" }

    private func gap(cw: CGFloat, ch: CGFloat) -> CGFloat {
        let font = fontSize(style.values, cw: cw, ch: ch)
        let axis: SwiftUILengthAxis = horizontal ? .horizontal : .vertical
        let specific = horizontal ? "columnGap" : "rowGap"
        return scalar(style.values, specific, axis: axis, cw: cw, ch: ch, font: font)
            ?? scalar(style.values, "gap", axis: axis, cw: cw, ch: ch, font: font)
            ?? 0
    }

    private func crossGap(cw: CGFloat, ch: CGFloat) -> CGFloat {
        let font = fontSize(style.values, cw: cw, ch: ch)
        let axis: SwiftUILengthAxis = horizontal ? .vertical : .horizontal
        let specific = horizontal ? "rowGap" : "columnGap"
        return scalar(style.values, specific, axis: axis, cw: cw, ch: ch, font: font)
            ?? scalar(style.values, "gap", axis: axis, cw: cw, ch: ch, font: font)
            ?? 0
    }

    private func measureItems(subviews: Subviews, cw: CGFloat, ch: CGFloat) -> [Item] {
        var items: [Item] = []
        for index in subviews.indices where visible(subviews[index]) {
            let info = childInfo(subviews[index])
            let margins = logicalEdges(info.style.values, prefix: "margin", cw: cw, ch: ch)
            let crossLimit = horizontal ? ch - margins.vertical : cw - margins.horizontal
            let selfAlign = info.style.keyword("alignSelf", default: "auto")
            let effectiveAlign = selfAlign == "auto" ? style.keyword("alignItems", default: "stretch") : selfAlign
            let stretchesUnconstrainedCross = effectiveAlign == "stretch" && !(horizontal ? info.style.has("height") : info.style.has("width"))
            var measured = subviews[index].sizeThatFits(ProposedViewSize(
                width: horizontal ? nil : (stretchesUnconstrainedCross ? nil : max(0, crossLimit)),
                height: horizontal ? (stretchesUnconstrainedCross ? nil : max(0, crossLimit)) : nil
            ))
            let basisAxis: SwiftUILengthAxis = horizontal ? .horizontal : .vertical
            if let basis = scalar(info.style.values, "flexBasis", axis: basisAxis, cw: cw, ch: ch) {
                if horizontal { measured.width = basis } else { measured.height = basis }
            }
            let main = horizontal ? measured.width : measured.height
            let cross = horizontal ? measured.height : measured.width
            items.append(Item(
                index: index,
                size: measured,
                margins: margins,
                main: max(0, main),
                cross: max(0, cross),
                grow: max(0, CGFloat(info.style.number("grow", default: 0))),
                shrink: max(0, CGFloat(info.style.number("shrink", default: 1))),
                order: Int(info.style.number("order", default: 0)),
                zIndex: info.style.number("zIndex", default: 0)
            ))
        }
        items.sort { $0.order == $1.order ? $0.index < $1.index : $0.order < $1.order }
        return items
    }

    private func packLines(_ items: [Item], availableMain: CGFloat?, gap: CGFloat) -> [Line] {
        guard wrapping, let availableMain, availableMain.isFinite, !items.isEmpty else {
            return [Line(items: items, main: 0, cross: 0)]
        }
        var lines: [[Item]] = [[]]
        var used: CGFloat = 0
        for item in items {
            let itemMain = item.main + (horizontal ? item.margins.horizontal : item.margins.vertical)
            let needed = itemMain + (lines[lines.count - 1].isEmpty ? 0 : gap)
            if !lines[lines.count - 1].isEmpty, used + needed > availableMain {
                lines.append([item])
                used = itemMain
            } else {
                lines[lines.count - 1].append(item)
                used += needed
            }
        }
        return lines.map { Line(items: $0, main: 0, cross: 0) }
    }

    private func distribute(lines input: [Line], availableMain: CGFloat?, gap: CGFloat) -> [Line] {
        input.map { line in
            var items = line.items
            let fixed = items.reduce(0) { total, item in
                total + item.main + (horizontal ? item.margins.horizontal : item.margins.vertical)
            } + gap * CGFloat(max(0, items.count - 1))
            var free = (availableMain ?? fixed) - fixed
            let growTotal = items.reduce(0) { $0 + $1.grow }
            if free > 0, growTotal > 0 {
                for index in items.indices where items[index].grow > 0 {
                    let extra = free * items[index].grow / growTotal
                    items[index].main += extra
                }
            } else if free < 0 {
                let weighted = items.reduce(0) { $0 + $1.shrink * max(1, $1.main) }
                if weighted > 0 {
                    for index in items.indices where items[index].shrink > 0 {
                        let reduction = min(items[index].main, -free * items[index].shrink * max(1, items[index].main) / weighted)
                        items[index].main -= reduction
                    }
                }
            }
            let main = items.reduce(0) { total, item in
                total + item.main + (horizontal ? item.margins.horizontal : item.margins.vertical)
            } + gap * CGFloat(max(0, items.count - 1))
            free = (availableMain ?? main) - main
            let cross = items.reduce(0) { total, item in
                max(total, item.cross + (horizontal ? item.margins.vertical : item.margins.horizontal))
            }
            return Line(items: items, main: main, cross: cross)
        }
    }

    private func plan(subviews: Subviews, proposedWidth width: CGFloat?, proposedHeight height: CGFloat?) -> LayoutPlan {
        let cw = width ?? CGFloat(resolver.environment.viewportWidth)
        let ch = height ?? CGFloat(resolver.environment.viewportHeight)
        let items = measureItems(subviews: subviews, cw: cw, ch: ch)
        let mainGap = gap(cw: cw, ch: ch)
        let lineGap = crossGap(cw: cw, ch: ch)
        let availableMain = horizontal ? width : height
        // A parent proposal is only a measurement limit. Auto-sized flex
        // containers have no spare line space until their cross size is definite.
        let crossIsDefinite = scalar(style.values, horizontal ? "height" : "width",
                                     axis: horizontal ? .vertical : .horizontal, cw: cw, ch: ch) != nil
        let availableCross = crossIsDefinite ? (horizontal ? height : width) : nil
        let lines = distribute(lines: packLines(items, availableMain: availableMain, gap: mainGap), availableMain: availableMain, gap: mainGap)
        let justify = style.keyword("justifyContent", default: "start")
        let align = style.keyword("alignItems", default: "stretch")
        let alignContent = style.keyword("alignContent", default: "stretch")
        var planned: [PlannedChild] = []
        let naturalCross = lines.reduce(0) { $0 + $1.cross } + lineGap * CGFloat(max(0, lines.count - 1))
        let freeCross = max(0, (availableCross ?? naturalCross) - naturalCross)
        var crossCursor: CGFloat = 0
        var distributedLineGap = lineGap
        var lineCrossSizes = lines.map(\.cross)
        if !wrapping, lines.count == 1, let availableCross {
            // Oversized content may overflow a definite single line without
            // expanding the stretch proposal for its siblings.
            lineCrossSizes[0] = availableCross
        } else if !lines.isEmpty, freeCross > 0 {
            switch alignContent {
            case "center":
                crossCursor = freeCross / 2
            case "end":
                crossCursor = freeCross
            case "stretch":
                let extra = freeCross / CGFloat(lines.count)
                lineCrossSizes = lineCrossSizes.map { $0 + extra }
            case "spaceBetween":
                if lines.count > 1 {
                    distributedLineGap += freeCross / CGFloat(lines.count - 1)
                }
            case "spaceAround":
                let extra = freeCross / CGFloat(lines.count)
                distributedLineGap += extra
                crossCursor = extra / 2
            case "spaceEvenly":
                let extra = freeCross / CGFloat(lines.count + 1)
                distributedLineGap += extra
                crossCursor = extra
            default:
                break
            }
        }
        var farthestMain: CGFloat = 0

        for lineIndex in lines.indices {
            let line = lines[lineIndex]
            let lineCross = lineCrossSizes[lineIndex]
            var cursor: CGFloat = 0
            var itemGap = mainGap
            let free = max(0, (availableMain ?? line.main) - line.main)
            switch justify {
            case "center": cursor = free / 2
            case "end": cursor = free
            case "spaceBetween":
                if line.items.count > 1 { itemGap += free / CGFloat(line.items.count - 1) }
            case "spaceAround":
                if !line.items.isEmpty {
                    let extra = free / CGFloat(line.items.count)
                    itemGap += extra
                    cursor = extra / 2
                }
            case "spaceEvenly":
                if !line.items.isEmpty {
                    let extra = free / CGFloat(line.items.count + 1)
                    itemGap += extra
                    cursor = extra
                }
            default: break
            }

            for item in line.items {
                let childStyle = childInfo(subviews[item.index]).style
                let marginMainStart = horizontal ? item.margins.left : item.margins.top
                let marginMainEnd = horizontal ? item.margins.right : item.margins.bottom
                let marginCrossStart = horizontal ? item.margins.top : item.margins.left
                let marginCrossEnd = horizontal ? item.margins.bottom : item.margins.right
                var crossSize = item.cross
                var crossPos = crossCursor + marginCrossStart
                let lineCrossLimit = lineCross
                let selfAlign = childStyle.keyword("alignSelf", default: "auto")
                let effectiveAlign = selfAlign == "auto" ? align : selfAlign
                let hasExplicitCross = horizontal ? childStyle.has("height") : childStyle.has("width")
                switch effectiveAlign {
                case "center": crossPos = crossCursor + max(0, (lineCrossLimit - item.cross) / 2)
                case "end": crossPos = crossCursor + max(0, lineCrossLimit - item.cross - marginCrossEnd)
                case "stretch":
                    if !hasExplicitCross {
                        crossSize = max(0, lineCrossLimit - marginCrossStart - marginCrossEnd)
                    }
                default: break
                }
                var childSize = item.size
                if horizontal {
                    childSize.width = item.main
                    if effectiveAlign == "stretch" && !hasExplicitCross { childSize.height = crossSize }
                } else {
                    childSize.height = item.main
                    if effectiveAlign == "stretch" && !hasExplicitCross { childSize.width = crossSize }
                }
                let mainPos = cursor + marginMainStart
                let frame = horizontal
                    ? CGRect(x: mainPos, y: crossPos, width: max(0, childSize.width), height: max(0, childSize.height))
                    : CGRect(x: crossPos, y: mainPos, width: max(0, childSize.width), height: max(0, childSize.height))
                planned.append(PlannedChild(index: item.index, frame: frame, zIndex: item.zIndex))
                cursor += item.main + marginMainStart + marginMainEnd + itemGap
                farthestMain = max(farthestMain, mainPos + item.main + marginMainEnd)
            }
            crossCursor += lineCross + distributedLineGap
        }
        if !lines.isEmpty { crossCursor -= distributedLineGap }
        let contentMain = max(farthestMain, lines.map(\.main).max() ?? 0)
        let inline = style.keyword("display", default: "flex") == "inline-flex"
        let mainSize = (!inline ? availableMain : nil) ?? contentMain
        let crossSize = availableCross ?? max(0, crossCursor)
        return LayoutPlan(
            size: horizontal ? CGSize(width: max(0, mainSize), height: max(0, crossSize)) : CGSize(width: max(0, crossSize), height: max(0, mainSize)),
            children: planned
        )
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) -> CGSize {
        plan(subviews: subviews, proposedWidth: proposal.width, proposedHeight: proposal.height).size
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) {
        let plan = plan(subviews: subviews, proposedWidth: bounds.width, proposedHeight: bounds.height)
        for child in plan.children.sorted(by: { lhs, rhs in
            lhs.zIndex == rhs.zIndex ? lhs.index < rhs.index : lhs.zIndex < rhs.zIndex
        }) {
            subviews[child.index].place(
                at: CGPoint(x: bounds.minX + child.frame.minX, y: bounds.minY + child.frame.minY),
                anchor: .topLeading,
                proposal: ProposedViewSize(width: child.frame.width, height: child.frame.height)
            )
        }
    }
}
