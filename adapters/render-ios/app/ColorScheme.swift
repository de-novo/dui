import Foundation

/// Renderer host scheme selection: explicit caller value, then the expanded model's
/// proven document scheme, then light explicitly marked as unproven.
func resolvedDocumentColorScheme(
    model: SourceModel,
    explicit: String?,
    viewportWidth: Double = 390,
    viewportHeight: Double = 844,
    initialFontSize: Double = 16
) -> (scheme: String, unproven: Bool) {
    if explicit == "light" || explicit == "dark" { return (explicit!, false) }
    if let proven = model.documentStyle?.colorScheme, proven == "light" || proven == "dark" {
        return (proven, false)
    }
    guard let root = model.documentStyle?.root else { return ("light", true) }
    let environment = RenderEnvironment(
        viewportWidth: viewportWidth,
        viewportHeight: viewportHeight,
        colorScheme: "light"
    )
    let resolver = SwiftUIStyleResolver(model: model, environment: environment, rootFontSize: initialFontSize)
    var selected: String?
    for declaration in root.style where declaration.property == "colorScheme" {
        guard documentProofConditionMatches(
            declaration.when,
            viewportWidth: viewportWidth,
            viewportHeight: viewportHeight,
            resolver: resolver
        ) else { continue }
        selected = documentColorSchemeValue(declaration.value)
    }
    if let selected { return (selected, false) }
    return ("light", true)
}

private func documentColorSchemeValue(_ value: StyleValue, depth: Int = 0) -> String? {
    guard depth <= 8 else { return nil }
    switch value {
    case .keyword(let keyword) where keyword == "light" || keyword == "dark":
        return keyword
    case .token(_, let resolved):
        guard let resolved else { return nil }
        return documentColorSchemeValue(resolved, depth: depth + 1)
    default:
        return nil
    }
}

private func documentProofConditionMatches(
    _ condition: Condition?,
    viewportWidth: Double,
    viewportHeight: Double,
    resolver: SwiftUIStyleResolver
) -> Bool {
    guard let condition else { return true }
    if condition.interaction != nil || condition.colorScheme != nil || condition.expr != nil || condition.equals != nil {
        return false
    }
    if let minWidth = condition.minWidth {
        let px = resolver.resolveLength(
            minWidth,
            axis: .horizontal,
            fontSize: resolver.rootFontSize,
            containerWidth: viewportWidth,
            containerHeight: viewportHeight
        )
        if viewportWidth < px { return false }
    }
    if let maxWidth = condition.maxWidth {
        let px = resolver.resolveLength(
            maxWidth,
            axis: .horizontal,
            fontSize: resolver.rootFontSize,
            containerWidth: viewportWidth,
            containerHeight: viewportHeight
        )
        if viewportWidth > px { return false }
    }
    return true
}
