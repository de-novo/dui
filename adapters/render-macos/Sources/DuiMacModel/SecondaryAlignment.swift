import Foundation

public let secondaryJustifyItemsSupported: Set<String> = ["start", "center", "end", "stretch"]
public let secondaryJustifySelfSupported: Set<String> = ["auto", "start", "center", "end", "stretch"]
public let secondaryAlignSelfSupported: Set<String> = ["auto", "start", "center", "end", "stretch"]
public let secondaryAlignContentSupported: Set<String> = [
    "start", "center", "end", "stretch", "spaceBetween", "spaceAround", "spaceEvenly",
]

public final class DuiDiagnosticStore: @unchecked Sendable {
    private let lock = NSLock()
    private var issues: [String: [String]] = [:]

    public init() {}

    public func replace(_ issues: [String: [String]]) {
        lock.lock()
        self.issues = issues
        lock.unlock()
    }

    public func record(nodeId: String, details: [String]) {
        guard !details.isEmpty else { return }
        lock.lock()
        var existing = issues[nodeId] ?? []
        for detail in details where !existing.contains(detail) {
            existing.append(detail)
        }
        issues[nodeId] = existing
        lock.unlock()
    }

    public func snapshot() -> [String: [String]] {
        lock.lock()
        let copy = issues
        lock.unlock()
        return copy
    }
}

public func secondaryAlignmentValueText(_ value: StyleValue) -> String {
    switch value {
    case .keyword(let keyword): return keyword
    case .number(let number): return String(number)
    case .length(let length): return "\(length.value)\(length.unit)"
    case .color(let color): return color
    case .clamp: return "clamp"
    case .tracks: return "tracks"
    case .transforms: return "transforms"
    case .fillLayers: return "fillLayers"
    case .token(let token, _): return token
    case .unresolved(let text, _, _): return text
    }
}

public func secondaryAlignmentIssues(
    values: [String: StyleValue],
    direction: String?,
    parentDirection: String?,
    sharedLayout: Bool,
    rendererName: String
) -> [NativeRenderIssue] {
    var issues: [NativeRenderIssue] = []

    if let value = values["justifyItems"] {
        if case .keyword(let keyword) = value {
            if keyword == "baseline" {
                issues.append(NativeRenderIssue(
                    property: "justifyItems",
                    text: keyword,
                    reason: sharedLayout
                        ? "inline-axis baseline alignment is not supported by dui-layout or macOS"
                        : "\(rendererName) grid-cell alignment has no inline baseline sharing",
                    unrenderable: true
                ))
            } else if !secondaryJustifyItemsSupported.contains(keyword) {
                issues.append(NativeRenderIssue(
                    property: "justifyItems",
                    text: keyword,
                    reason: "unknown inline-alignment keyword",
                    unrenderable: true
                ))
            } else if !sharedLayout, direction != "grid" {
                issues.append(NativeRenderIssue(
                    property: "justifyItems",
                    text: keyword,
                    reason: "\(rendererName) native layout only supports justifyItems on grid containers",
                    unrenderable: true
                ))
            }
        } else {
            issues.append(NativeRenderIssue(
                property: "justifyItems",
                text: secondaryAlignmentValueText(value),
                reason: "unknown inline-alignment keyword",
                unrenderable: true
            ))
        }
    }

    if let value = values["justifySelf"] {
        if case .keyword(let keyword) = value {
            if keyword == "baseline" {
                issues.append(NativeRenderIssue(
                    property: "justifySelf",
                    text: keyword,
                    reason: sharedLayout
                        ? "inline-axis baseline alignment is not supported by dui-layout or macOS"
                        : "\(rendererName) grid-cell alignment has no inline baseline sharing",
                    unrenderable: true
                ))
            } else if !secondaryJustifySelfSupported.contains(keyword) {
                issues.append(NativeRenderIssue(
                    property: "justifySelf",
                    text: keyword,
                    reason: "unknown inline self-alignment keyword",
                    unrenderable: true
                ))
            } else if !sharedLayout, let parentDirection, parentDirection != "grid" {
                issues.append(NativeRenderIssue(
                    property: "justifySelf",
                    text: keyword,
                    reason: "\(rendererName) native layout only supports justifySelf inside grid containers",
                    unrenderable: true
                ))
            }
        } else {
            issues.append(NativeRenderIssue(
                property: "justifySelf",
                text: secondaryAlignmentValueText(value),
                reason: "unknown inline self-alignment keyword",
                unrenderable: true
            ))
        }
    }

    if let value = values["alignSelf"] {
        if case .keyword(let keyword) = value {
            if keyword == "baseline" {
                issues.append(NativeRenderIssue(
                    property: "alignSelf",
                    text: keyword,
                    reason: sharedLayout
                        ? "cross-axis baseline alignment is not proven in the macOS renderer"
                        : "\(rendererName) native layout has no shared cross-axis baseline placement",
                    unrenderable: true
                ))
            } else if !secondaryAlignSelfSupported.contains(keyword) {
                issues.append(NativeRenderIssue(
                    property: "alignSelf",
                    text: keyword,
                    reason: "unknown cross self-alignment keyword",
                    unrenderable: true
                ))
            } else if !sharedLayout, let parentDirection, !["row", "column", "grid"].contains(parentDirection) {
                issues.append(NativeRenderIssue(
                    property: "alignSelf",
                    text: keyword,
                    reason: "\(rendererName) native layout only supports alignSelf inside flex or grid containers",
                    unrenderable: true
                ))
            }
        } else {
            issues.append(NativeRenderIssue(
                property: "alignSelf",
                text: secondaryAlignmentValueText(value),
                reason: "unknown cross self-alignment keyword",
                unrenderable: true
            ))
        }
    }

    if let value = values["alignContent"] {
        if case .keyword(let keyword) = value {
            if keyword == "baseline" {
                issues.append(NativeRenderIssue(
                    property: "alignContent",
                    text: keyword,
                    reason: sharedLayout
                        ? "line baseline distribution is not supported by dui-layout or macOS"
                        : "\(rendererName) flex line distribution has no baseline line alignment",
                    unrenderable: true
                ))
            } else if !secondaryAlignContentSupported.contains(keyword) {
                issues.append(NativeRenderIssue(
                    property: "alignContent",
                    text: keyword,
                    reason: "unknown line-distribution alignment keyword",
                    unrenderable: true
                ))
            } else if !sharedLayout, direction != "row" && direction != "column" {
                issues.append(NativeRenderIssue(
                    property: "alignContent",
                    text: keyword,
                    reason: "\(rendererName) native layout only supports alignContent on flex containers",
                    unrenderable: true
                ))
            }
        } else {
            issues.append(NativeRenderIssue(
                property: "alignContent",
                text: secondaryAlignmentValueText(value),
                reason: "unknown line-distribution alignment keyword",
                unrenderable: true
            ))
        }
    }

    return issues
}

public func nativeAnnotateSecondaryAlignmentUnsupported(
    style input: NativeResolvedStyle,
    direction: String?,
    parentDirection: String? = nil,
    sharedLayout: Bool,
    rendererName: String = "macOS"
) -> NativeResolvedStyle {
    var style = input
    for issue in secondaryAlignmentIssues(
        values: style.values,
        direction: direction,
        parentDirection: parentDirection,
        sharedLayout: sharedLayout,
        rendererName: rendererName
    ) {
        if !style.issues.contains(where: { $0.property == issue.property && $0.text == issue.text && $0.unrenderable == issue.unrenderable }) {
            style.issues.append(issue)
        }
    }
    return style
}
