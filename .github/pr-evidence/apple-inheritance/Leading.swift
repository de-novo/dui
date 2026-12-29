// Use the same SwiftUI image destination as the original title control.
// Each style is drawn independently, without an NSWindow.
@MainActor
func linesForStyle(_ name: String, _ style: Font) throws {
    for (variant, leading) in [
        ("standard", Font.Leading.standard), ("tight", .tight), ("loose", .loose), ("omitted", nil)
    ] {
        let face = leading.map { style.leading($0) } ?? style
        let content = Text(lines).font(face).foregroundStyle(Color(nsColor: blue))
            .frame(width: size.width, height: size.height, alignment: .topLeading)
            .background(Color.white).environment(\.colorScheme, .light)
        let renderer = ImageRenderer(content: content)
        renderer.scale = scale
        try render(name + "-" + variant, ["style": name, "variant": variant, "text": lines]) { ctx in
            renderer.render(rasterizationScale: scale) { measured, paint in
                precondition(measured == size)
                paint(ctx)
            }
        }
    }
}

try MainActor.assumeIsolated {
    for (name, style) in [
        ("title", Font.title), ("title2", .title2), ("title3", .title3), ("largeTitle", .largeTitle),
        ("body", .body), ("headline", .headline), ("subheadline", .subheadline),
        ("caption", .caption), ("caption2", .caption2), ("callout", .callout), ("footnote", .footnote)
    ] {
        try autoreleasepool { try linesForStyle(name, style) }
    }
}
