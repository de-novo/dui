import AppKit
import XCTest
@testable import DuiMacModel
@testable import DuiAppKitRenderer

@MainActor
final class AppKitRendererTests: XCTestCase {
    private func model(_ rootJSON: String, tokens: String = "[]", documentStyle: String = "null") throws -> SourceModel {
        let json = """
        {"schemaVersion":1,"files":[],"components":[{"id":"root","name":"Root","root":\(rootJSON)}],"tokens":\(tokens),"documentStyle":\(documentStyle)}
        """
        return try JSONDecoder().decode(SourceModel.self, from: Data(json.utf8))
    }

    private func frames(rootJSON: String, width: Double = 390, height: Double = 844, labels: Bool = true, scheme: String = "dark") throws -> [String: DuiMacFrameBox] {
        let decoded = try model(rootJSON)
        let store = DuiMacFrameStore()
        let view = AppKitNativeModelView(
            model: decoded,
            environment: RenderEnvironment(viewportWidth: width, viewportHeight: height, colorScheme: scheme),
            unresolvedLabels: labels,
            frameStore: store
        )
        let host = NSView(frame: NSRect(x: 0, y: 0, width: width, height: height))
        host.addSubview(view)
        view.frame = NSRect(x: 0, y: 0, width: width, height: height)
        host.layoutSubtreeIfNeeded()
        view.layoutSubtreeIfNeeded()
        view.publishFrames()
        return Dictionary(uniqueKeysWithValues: store.snapshot().map { ($0.id, $0) })
    }

    func testLongTextWrapsAt390WithinParentWidth() throws {
        let longText = String(repeating: "wrapping evidence ", count: 24)
        let root = """
        {"kind":"element","id":"root","tag":"div","style":[{"property":"width","value":{"kind":"keyword","value":"fill"}}],"children":[
          {"kind":"text","id":"long-text","parts":[{"kind":"literal","value":"\(longText)"}]}
        ]}
        """
        let decoded = try model(root)
        let view = AppKitNativeModelView(
            model: decoded,
            environment: RenderEnvironment(viewportWidth: 390, viewportHeight: 844)
        )
        view.frame = NSRect(x: 0, y: 0, width: 390, height: 844)
        view.layoutSubtreeIfNeeded()
        func firstTextField(in root: NSView) -> NSTextField? {
            for subview in root.subviews {
                if let field = subview as? NSTextField { return field }
                if let found = firstTextField(in: subview) { return found }
            }
            return nil
        }
        let text = try XCTUnwrap(firstTextField(in: view))
        XCTAssertLessThanOrEqual(text.frame.width, 390)
        XCTAssertGreaterThan(text.frame.height, 30)
    }

    func testContentBoxMaxWidthIncludesPaddingAndBorderBoxDoesNot() throws {
        func target(boxSizing: String?) throws -> DuiMacFrameBox {
            let sizing = boxSizing.map { "{\"property\":\"boxSizing\",\"value\":{\"kind\":\"keyword\",\"value\":\"\($0)\"}}," } ?? ""
            let root = """
            {"kind":"element","id":"root","tag":"div","style":[{"property":"width","value":{"kind":"keyword","value":"fill"}}],"children":[
              {"kind":"element","id":"target","tag":"div","style":[
                \(sizing)
                {"property":"width","value":{"kind":"length","value":100,"unit":"percent"}},
                {"property":"maxWidth","value":{"kind":"length","value":200,"unit":"px"}},
                {"property":"paddingStart","value":{"kind":"length","value":20,"unit":"px"}},
                {"property":"paddingEnd","value":{"kind":"length","value":20,"unit":"px"}},
                {"property":"borderLeftWidth","value":{"kind":"length","value":1,"unit":"px"}},
                {"property":"borderRightWidth","value":{"kind":"length","value":1,"unit":"px"}},
                {"property":"height","value":{"kind":"length","value":40,"unit":"px"}}
              ],"children":[]}
            ]}
            """
            return try XCTUnwrap(frames(rootJSON: root)["target"])
        }
        XCTAssertEqual(try target(boxSizing: nil).width, 242, accuracy: 0.75)
        XCTAssertEqual(try target(boxSizing: "border-box").width, 200, accuracy: 0.75)
    }

    func testFormControlResolvedBoxHasBorderAdjustedHeightAndVisibleWidth() throws {
        let root = """
        {"kind":"element","id":"root","tag":"div","style":[{"property":"width","value":{"kind":"keyword","value":"fill"}}],"children":[
          {"kind":"element","id":"input","tag":"input","style":[
            {"property":"height","value":{"kind":"length","value":36,"unit":"px"}},
            {"property":"background","value":{"kind":"color","value":"#1f1f21"}},
            {"property":"borderWidth","value":{"kind":"length","value":1,"unit":"px"}},
            {"property":"paddingStart","value":{"kind":"length","value":12,"unit":"px"}},
            {"property":"paddingEnd","value":{"kind":"length","value":12,"unit":"px"}}
          ],"children":[]}
        ]}
        """
        let input = try XCTUnwrap(frames(rootJSON: root)["input"])
        XCTAssertGreaterThan(input.width, 100)
        XCTAssertEqual(input.height, 38, accuracy: 0.75)
    }

    func testUnresolvedInheritedPropertyFallsBackToParentAndLinkUADefaults() throws {
        let root = """
        {"kind":"element","id":"root","tag":"div","style":[
          {"property":"color","value":{"kind":"color","value":"#ff0000"}}
        ],"children":[
          {"kind":"element","id":"link","tag":"a","role":"link","style":[
            {"property":"color","value":{"kind":"unresolved","text":"var(--missing)","reason":"test"}},
            {"property":"textDecorationLine","value":{"kind":"unresolved","text":"text-decoration-line:underline","reason":"test"}}
          ],"children":[{"kind":"text","id":"link-text","parts":[{"kind":"literal","value":"link"}]}]}
        ]}
        """
        let decoded = try model(root)
        guard case .element(let rootElement) = decoded.components[0].root,
              case .element(let link) = rootElement.children[0] else {
            return XCTFail("fixture shape")
        }
        let resolver = NativeStyleResolver(model: decoded, environment: RenderEnvironment(viewportWidth: 390, viewportHeight: 844))
        let parent = resolver.resolvedStyle(declarations: rootElement.style, parent: NativeResolvedStyle())
        let resolved = resolver.resolvedStyle(declarations: link.style, parent: parent)
        XCTAssertEqual(resolved.color("color")?.red ?? 0, 1, accuracy: 0.001)
        let ua = nativeApplyUserAgentDefaults(style: resolved, tag: link.tag, role: link.role)
        XCTAssertEqual(ua.color("color")?.blue ?? 0, 238 / 255, accuracy: 0.01)
        XCTAssertEqual(ua.keyword("textDecorationLine", default: ""), "underline")

        let explicit = NativeResolvedStyle(values: ["color": .color("#ff0000")], declared: ["color"])
        let explicitLink = nativeApplyUserAgentDefaults(style: explicit, tag: link.tag, role: link.role)
        XCTAssertEqual(explicitLink.color("color")?.red ?? 0, 1, accuracy: 0.001)
    }

    func testNativeDecorationDetailsReportOnlyWhenRelevantToActiveLines() throws {
        func annotated(line: String) -> Set<String> {
            let style = NativeResolvedStyle(values: [
                "textDecorationLine": .keyword(line),
                "textDecorationColor": .color("#ff0000"),
                "textDecorationStyle": .keyword("wavy"),
                "textDecorationThickness": .length(Length(value: 2, unit: "px")),
                "textUnderlineOffset": .length(Length(value: 1, unit: "px")),
                "textUnderlinePosition": .keyword("under right"),
                "textDecorationSkipInk": .keyword("all"),
            ])
            return Set(nativeAnnotateDecorationDetailsUnsupported(style: style).issues.map(\.property))
        }
        XCTAssertEqual(annotated(line: "underline overline"), [
            "textDecorationColor", "textDecorationStyle", "textDecorationThickness",
            "textUnderlineOffset", "textUnderlinePosition", "textDecorationSkipInk",
        ])
        XCTAssertEqual(annotated(line: "line-through"), [
            "textDecorationColor", "textDecorationStyle", "textDecorationThickness",
        ])
        XCTAssertEqual(annotated(line: "none"), [])
    }

    func testUnresolvedBadgeOverlayDoesNotChangeGeometry() throws {
        let root = """
        {"kind":"element","id":"root","tag":"div","style":[{"property":"width","value":{"kind":"keyword","value":"fill"}}],"children":[
          {"kind":"element","id":"target","tag":"div","style":[
            {"property":"width","value":{"kind":"length","value":120,"unit":"px"}},
            {"property":"height","value":{"kind":"length","value":40,"unit":"px"}},
            {"property":"background","value":{"kind":"unresolved","text":"var(--missing)","reason":"test"}}
          ],"children":[]}
        ]}
        """
        let on = try XCTUnwrap(frames(rootJSON: root, labels: true)["target"])
        let off = try XCTUnwrap(frames(rootJSON: root, labels: false)["target"])
        XCTAssertEqual(on.x, off.x, accuracy: 0.01)
        XCTAssertEqual(on.y, off.y, accuracy: 0.01)
        XCTAssertEqual(on.width, off.width, accuracy: 0.01)
        XCTAssertEqual(on.height, off.height, accuracy: 0.01)
        XCTAssertEqual(on.width, 120, accuracy: 0.75)
        XCTAssertEqual(on.height, 40, accuracy: 0.75)
    }

    func testContentDrivenLastRowDoesNotStretchToCardHeight() throws {
        let root = """
        {"kind":"element","id":"root","tag":"div","style":[
          {"property":"display","value":{"kind":"keyword","value":"flex"}},
          {"property":"direction","value":{"kind":"keyword","value":"column"}},
          {"property":"width","value":{"kind":"keyword","value":"fill"}},
          {"property":"height","value":{"kind":"keyword","value":"fill"}}
        ],"children":[
          {"kind":"element","id":"first","tag":"div","style":[{"property":"height","value":{"kind":"length","value":30,"unit":"px"}}],"children":[]},
          {"kind":"element","id":"last","tag":"div","style":[{"property":"height","value":{"kind":"length","value":20,"unit":"px"}}],"children":[]}
        ]}
        """
        let frames = try frames(rootJSON: root, width: 390, height: 844)
        XCTAssertEqual(try XCTUnwrap(frames["first"]).height, 30, accuracy: 0.75)
        XCTAssertEqual(try XCTUnwrap(frames["last"]).height, 20, accuracy: 0.75)
        XCTAssertEqual(try XCTUnwrap(frames["last"]).y, 30, accuracy: 0.75)
    }

    func testNativeStackAndGridViewsAreUsed() throws {
        let root = """
        {"kind":"element","id":"root","tag":"div","style":[{"property":"width","value":{"kind":"keyword","value":"fill"}}],"children":[
          {"kind":"element","id":"row","tag":"div","style":[
            {"property":"display","value":{"kind":"keyword","value":"flex"}},
            {"property":"direction","value":{"kind":"keyword","value":"row"}},
            {"property":"gap","value":{"kind":"length","value":7,"unit":"px"}}
          ],"children":[
            {"kind":"element","id":"row-first","tag":"div","style":[
              {"property":"marginStart","value":{"kind":"length","value":5,"unit":"px"}},
              {"property":"marginEnd","value":{"kind":"length","value":3,"unit":"px"}},
              {"property":"width","value":{"kind":"length","value":10,"unit":"px"}},
              {"property":"height","value":{"kind":"length","value":10,"unit":"px"}}
            ],"children":[]},
            {"kind":"element","id":"row-second","tag":"div","style":[
              {"property":"marginStart","value":{"kind":"length","value":2,"unit":"px"}},
              {"property":"width","value":{"kind":"length","value":10,"unit":"px"}},
              {"property":"height","value":{"kind":"length","value":10,"unit":"px"}}
            ],"children":[]}
          ]},
          {"kind":"element","id":"grid","tag":"div","style":[
            {"property":"display","value":{"kind":"keyword","value":"grid"}},
            {"property":"gap","value":{"kind":"length","value":9,"unit":"px"}}
          ],"children":[]}
        ]}
        """
        let decoded = try model(root)
        let view = AppKitNativeModelView(model: decoded, environment: RenderEnvironment(viewportWidth: 390, viewportHeight: 844))
        func elementView(withAccessibilityIdentifier id: String, in root: NSView) -> NSView? {
            for sub in root.subviews {
                if sub.accessibilityIdentifier() == id { return sub }
                if let found = elementView(withAccessibilityIdentifier: id, in: sub) { return found }
            }
            return nil
        }
        let row = try XCTUnwrap(elementView(withAccessibilityIdentifier: "row", in: view))
        let gridElement = try XCTUnwrap(elementView(withAccessibilityIdentifier: "grid", in: view))
        let stack = row.subviews.compactMap { $0 as? NSStackView }.first
        XCTAssertEqual(stack?.orientation, .horizontal)
        XCTAssertEqual(stack?.spacing ?? 0, 7, accuracy: 0.01)
        XCTAssertEqual(stack?.edgeInsets.left ?? 0, 5, accuracy: 0.01)
        let first = stack?.arrangedSubviews.first
        XCTAssertEqual(first.flatMap { stack?.customSpacing(after: $0) } ?? 0, 12, accuracy: 0.01)
        let grid = gridElement.subviews.compactMap { $0 as? NSGridView }.first
        XCTAssertNotNil(grid)
        XCTAssertEqual(grid?.rowSpacing ?? 0, 9, accuracy: 0.01)
    }
    func testClosedSelectPaintsSelectedOptionTextInsideControl() throws {
        let root = """
        {"kind":"element","id":"root","tag":"div","style":[
          {"property":"width","value":{"kind":"keyword","value":"fill"}},
          {"property":"display","value":{"kind":"keyword","value":"flex"}},
          {"property":"direction","value":{"kind":"keyword","value":"row"}}
        ],"children":[
          {"kind":"element","id":"select","tag":"select","style":[
            {"property":"height","value":{"kind":"length","value":29.25,"unit":"px"}},
            {"property":"paddingStart","value":{"kind":"length","value":26,"unit":"px"}},
            {"property":"paddingEnd","value":{"kind":"length","value":26,"unit":"px"}},
            {"property":"borderWidth","value":{"kind":"length","value":1,"unit":"px"}},
            {"property":"fontSize","value":{"kind":"length","value":14,"unit":"px"}},
            {"property":"lineHeight","value":{"kind":"length","value":20,"unit":"px"}}
          ],"children":[
            {"kind":"element","id":"option-ko","tag":"option","props":{"value":{"kind":"literal","value":"ko"}},"children":[{"kind":"text","id":"ko-text","parts":[{"kind":"literal","value":"한국어"}]}]},
            {"kind":"element","id":"option-en","tag":"option","props":{"value":{"kind":"literal","value":"en"}},"children":[{"kind":"text","id":"en-text","parts":[{"kind":"literal","value":"영어"}]}]}
          ]}
        ]}
        """
        let decoded = try model(root)
        let view = AppKitNativeModelView(
            model: decoded,
            environment: RenderEnvironment(viewportWidth: 390, viewportHeight: 844)
        )
        view.frame = NSRect(x: 0, y: 0, width: 390, height: 844)
        view.layoutSubtreeIfNeeded()
        func textFields(in root: NSView) -> [NSTextField] {
            root.subviews.flatMap { sub in
                (sub as? NSTextField).map { [$0] } ?? textFields(in: sub)
            }
        }
        XCTAssertTrue(textFields(in: view).contains { $0.stringValue == "한국어" })
        let store = DuiMacFrameStore()
        let measured = AppKitNativeModelView(
            model: decoded,
            environment: RenderEnvironment(viewportWidth: 390, viewportHeight: 844),
            frameStore: store
        )
        measured.frame = NSRect(x: 0, y: 0, width: 390, height: 844)
        measured.layoutSubtreeIfNeeded()
        measured.publishFrames()
        let frame = try XCTUnwrap(store.snapshot().first { $0.id == "select" })
        XCTAssertGreaterThan(frame.width, 100)
        XCTAssertEqual(frame.height, 29.25, accuracy: 1)
    }


    func testDocumentColorSchemeResolution() throws {
        let json = """
        {"schemaVersion":1,"files":[],"components":[],"tokens":[],"documentStyle":{"colorScheme":"dark"}}
        """
        let decoded = try JSONDecoder().decode(SourceModel.self, from: Data(json.utf8))
        XCTAssertEqual(resolvedDocumentColorScheme(model: decoded, explicit: nil).scheme, "dark")
        XCTAssertFalse(resolvedDocumentColorScheme(model: decoded, explicit: nil).unproven)
        XCTAssertEqual(resolvedDocumentColorScheme(model: decoded, explicit: "light").scheme, "light")
        let bare = try JSONDecoder().decode(SourceModel.self, from: Data(#"{"schemaVersion":1,"files":[],"components":[],"tokens":[],"documentStyle":null}"#.utf8))
        XCTAssertEqual(resolvedDocumentColorScheme(model: bare, explicit: nil).scheme, "light")
        XCTAssertTrue(resolvedDocumentColorScheme(model: bare, explicit: nil).unproven)
    }

}

@MainActor
final class SharedLayoutRendererTests: XCTestCase {
    private func model(_ rootJSON: String) throws -> SourceModel {
        let json = """
        {"schemaVersion":1,"files":[],"components":[{"id":"root","name":"Root","root":\(rootJSON)}],"tokens":[],"documentStyle":null}
        """
        return try JSONDecoder().decode(SourceModel.self, from: Data(json.utf8))
    }

    private func tree(_ rootJSON: String) throws -> SharedLayoutTree {
        let json = """
        {"component":"root","viewport":{"width":240,"height":80},"root":\(rootJSON)}
        """
        return try JSONDecoder().decode(SharedLayoutTree.self, from: Data(json.utf8))
    }

    func testCjkEmojiGlyphFallbackMeasurerAndPainter() throws {
        let text = "한국어 中文 😀"
        let family = "Dui Missing Family 31e6f42d, system-ui, sans-serif"
        let measured = CoreTextMeasure.measureLayoutText(
            text: text,
            family: family,
            size: 14,
            weight: 500,
            italic: false,
            letterSpacing: 0,
            lineHeight: 20,
            whiteSpace: "normal",
            availableWidth: nil
        )
        XCTAssertEqual(measured.missingGlyphs, 0)
        XCTAssertGreaterThan(measured.width, 0)

        let root = """
        {"kind":"element","id":"root","tag":"main","style":[],"children":[
          {"kind":"text","id":"copy","parts":[{"kind":"literal","value":"\(text)"}]}
        ]}
        """
        let box = """
        {"id":"root","kind":"element","tag":"main","x":0,"y":0,"width":240,"height":80,
         "textLines":[{"line":0,"text":"\(text)","nodeId":"copy","x":4,"y":30,"width":160,"height":20,"baseline":24,
           "style":{"font":{"family":"\(family)","size":14,"weight":500,"italic":false,"letterSpacing":0},"lineHeight":20,"whiteSpace":"normal"}}],
         "children":[]}
        """
        let view = SharedLayoutView(
            model: try model(root),
            tree: try tree(box),
            environment: RenderEnvironment(viewportWidth: 240, viewportHeight: 80, colorScheme: "light")
        )
        view.frame = NSRect(x: 0, y: 0, width: 240, height: 80)
        let representation = try XCTUnwrap(view.bitmapImageRepForCachingDisplay(in: view.bounds))
        view.cacheDisplay(in: view.bounds, to: representation)
        XCTAssertEqual(view.paintedMissingGlyphCount, 0)
        var darkPixels = 0
        for y in 0..<representation.pixelsHigh {
            for x in 0..<representation.pixelsWide {
                guard let color = representation.colorAt(x: x, y: y)?.usingColorSpace(.sRGB) else { continue }
                if color.redComponent + color.greenComponent + color.blueComponent < 1.5 { darkPixels += 1 }
            }
        }
        XCTAssertGreaterThan(darkPixels, 100)
    }

    func testSharedLayoutPaintsPerCornerRadii() throws {
        func decl(_ property: String, _ value: Double) -> String {
            "{\"property\":\"\(property)\",\"value\":{\"kind\":\"length\",\"value\":\(value),\"unit\":\"px\"},\"from\":{\"syntax\":\"stylesheet\"}}"
        }
        let root = """
        {"kind":"element","id":"root","tag":"main","style":[],"children":[
          {"kind":"element","id":"radius-box","tag":"div","style":[
            {"property":"backgroundColor","value":{"kind":"color","value":"#ff0000"},"from":{"syntax":"stylesheet"}},
            \(decl("borderTopLeftRadius", 0)),
            \(decl("borderTopRightRadius", 8)),
            \(decl("borderBottomRightRadius", 16)),
            \(decl("borderBottomLeftRadius", 24))
          ],"children":[]}
        ]}
        """
        let box = """
        {"id":"root","kind":"element","tag":"main","x":0,"y":0,"width":240,"height":80,"children":[
          {"id":"radius-box","kind":"element","tag":"div","x":0,"y":0,"width":100,"height":60,"children":[]}
        ]}
        """
        let view = SharedLayoutView(
            model: try model(root),
            tree: try tree(box),
            environment: RenderEnvironment(viewportWidth: 240, viewportHeight: 80)
        )
        view.frame = NSRect(x: 0, y: 0, width: 240, height: 80)
        let representation = try XCTUnwrap(view.bitmapImageRepForCachingDisplay(in: view.bounds))
        view.cacheDisplay(in: view.bounds, to: representation)
        let scale = max(1, representation.pixelsHigh / 80)
        func red(_ x: Int, _ y: Int) -> Bool {
            let bitmapX = x * scale
            let bitmapY = y * scale
            guard let color = representation.colorAt(x: bitmapX, y: bitmapY)?.usingColorSpace(.sRGB) else { return false }
            return color.redComponent > 0.8 && color.greenComponent < 0.2 && color.blueComponent < 0.2
        }
        XCTAssertTrue(red(2, 2), "square top-left corner")
        XCTAssertFalse(red(99, 1), "rounded top-right corner")
        XCTAssertFalse(red(99, 58), "rounded bottom-right corner")
        XCTAssertFalse(red(2, 58), "rounded bottom-left corner")
        XCTAssertTrue(red(30, 58), "bottom edge inside bottom-left radius")
    }

    func testSharedLayoutNativeSelectUsesSelectedOptionText() throws {
        let root = """
        {"kind":"element","id":"language","tag":"select","style":[
          {"property":"appearance","value":{"kind":"keyword","value":"auto"},"from":{"syntax":"userAgent"}}
        ],"props":{},"children":[
          {"kind":"element","id":"first","tag":"option","style":[],"props":{"value":{"kind":"literal","value":"en"}},"children":[
            {"kind":"text","id":"first-text","parts":[{"kind":"literal","value":"English"}]}
          ]},
          {"kind":"element","id":"chosen","tag":"option","style":[],"props":{"value":{"kind":"literal","value":"ko"},"selected":{"kind":"literal","value":true}},"children":[
            {"kind":"text","id":"chosen-text","parts":[{"kind":"literal","value":"한국어"}]}
          ]}
        ]}
        """
        let box = """
        {"id":"language","kind":"element","tag":"select","x":0,"y":0,"width":120,"height":24,"children":[]}
        """
        let view = SharedLayoutView(
            model: try model(root),
            tree: try tree(box),
            environment: RenderEnvironment(viewportWidth: 240, viewportHeight: 80)
        )
        let popup = try XCTUnwrap(view.subviews.compactMap { $0 as? NSPopUpButton }.first)
        XCTAssertEqual(popup.title, "한국어")
    }

    func testControlAppearancePolicySeparatesNativeChromeFromCssBoxes() throws {
        func controlTree(id: String, style: String) throws -> SharedLayoutView {
            let root = """
            {"kind":"element","id":"\(id)","tag":"button","style":\(style),"children":[
              {"kind":"text","id":"\(id)-text","parts":[{"kind":"literal","value":"label"}]}
            ]}
            """
            let box = """
            {"id":"\(id)","kind":"element","tag":"button","x":0,"y":0,"width":120,"height":32,
             "textLines":[{"line":0,"text":"label","nodeId":"\(id)-text","x":8,"y":8,"width":40,"height":16,"baseline":13,
               "style":{"font":{"family":"sans-serif","size":13,"weight":400,"italic":false,"letterSpacing":0},"lineHeight":16,"whiteSpace":"normal"}}],
             "children":[]}
            """
            return SharedLayoutView(
                model: try model(root),
                tree: try tree(box),
                environment: RenderEnvironment(viewportWidth: 240, viewportHeight: 80)
            )
        }
        let native = try controlTree(id: "native", style: """
        [{"property":"appearance","value":{"kind":"keyword","value":"auto"},"from":{"syntax":"userAgent"}},
         {"property":"background","value":{"kind":"color","value":"#eeeeee"},"from":{"syntax":"userAgent"}}]
        """)
        XCTAssertEqual(native.subviews.count, 1)
        let styled = try controlTree(id: "styled", style: """
        [{"property":"appearance","value":{"kind":"keyword","value":"auto"},"from":{"syntax":"userAgent"}},
         {"property":"borderWidth","value":{"kind":"length","value":1,"unit":"px"},"from":{"syntax":"stylesheet"}}]
        """)
        XCTAssertEqual(styled.subviews.count, 0)
    }
}
