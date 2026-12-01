import AppKit
import XCTest
import SwiftUI
@testable import DuiMacModel
@testable import DuiSwiftUIRenderer

@MainActor
final class SwiftUIRendererTests: XCTestCase {
    private let emptyModelJSON = """
    {"schemaVersion":1,"files":[],"components":[],"tokens":[],"documentStyle":null}
    """

    private func model(_ json: String? = nil) throws -> SourceModel {
        try JSONDecoder().decode(SourceModel.self, from: Data((json ?? emptyModelJSON).utf8))
    }

    private func resolver(width: Double = 390, height: Double = 844, scheme: String = "light", interaction: String? = nil) throws -> SwiftUIStyleResolver {
        SwiftUIStyleResolver(
            model: try model(),
            environment: RenderEnvironment(viewportWidth: width, viewportHeight: height, colorScheme: scheme, interaction: interaction)
        )
    }

    private func declarations(_ json: String) throws -> [StyleDeclaration] {
        try JSONDecoder().decode([StyleDeclaration].self, from: Data(json.utf8))
    }

    private func scalar(_ valueJSON: String, axis: SwiftUILengthAxis = .horizontal, fontSize: Double = 16) throws -> Double? {
        let value = try JSONDecoder().decode(StyleValue.self, from: Data(valueJSON.utf8))
        return try resolver().scalar(value, axis: axis, fontSize: fontSize, containerWidth: 200, containerHeight: 100)
    }

    func testPxDpAndSpLengths() throws {
        XCTAssertEqual(try scalar(#"{"kind":"length","value":12,"unit":"px"}"#), 12)
        XCTAssertEqual(try scalar(#"{"kind":"length","value":12,"unit":"pt"}"#), 12)
        XCTAssertEqual(try scalar(#"{"kind":"length","value":12,"unit":"dp"}"#), 12)
    }

    func testRemEmAndPercentLengths() throws {
        XCTAssertEqual(try scalar(#"{"kind":"length","value":2,"unit":"rem"}"#), 32)
        XCTAssertEqual(try scalar(#"{"kind":"length","value":2,"unit":"em"}"#, fontSize: 10), 20)
        XCTAssertEqual(try scalar(#"{"kind":"length","value":50,"unit":"percent"}"#, axis: .horizontal), 100)
        XCTAssertEqual(try scalar(#"{"kind":"length","value":50,"unit":"percent"}"#, axis: .vertical), 50)
        XCTAssertEqual(try scalar(#"{"kind":"length","value":50,"unit":"percent"}"#, axis: .font, fontSize: 20), 10)
    }

    func testViewportAndClampLengths() throws {
        XCTAssertEqual(try scalar(#"{"kind":"length","value":50,"unit":"vw"}"#), 195)
        XCTAssertEqual(try scalar(#"{"kind":"length","value":50,"unit":"dvh"}"#), 422)
        XCTAssertEqual(try scalar(#"{"kind":"length","value":100,"unit":"vmin"}"#), 390)
        XCTAssertEqual(try scalar(#"{"kind":"length","value":100,"unit":"vmax"}"#), 844)
        XCTAssertEqual(
            try scalar(#"{"kind":"clamp","min":{"value":10,"unit":"px"},"preferred":{"value":50,"unit":"percent"},"max":{"value":80,"unit":"px"}}"#),
            80
        )
    }

    func testOrderedLaterDeclarationWins() throws {
        let declarations = try declarations(#"[{"property":"width","value":{"kind":"length","value":10,"unit":"px"}},{"property":"width","value":{"kind":"length","value":20,"unit":"px"}}]"#)
        let style = try resolver().resolvedStyle(declarations: declarations, parent: SwiftUIResolvedStyle())
        XCTAssertEqual(try resolver().scalar(style.values["width"], axis: .horizontal, fontSize: 16, containerWidth: 200, containerHeight: 100), 20)
    }

    func testWidthConditionsUseLogicalViewport() throws {
        let declarations = try declarations("""
          [
          {"property":"display","value":{"kind":"keyword","value":"block"},"when":{"maxWidth":{"value":768,"unit":"px"}}},
          {"property":"display","value":{"kind":"keyword","value":"flex"},"when":{"minWidth":{"value":769,"unit":"px"}}}
        ]
        """)
        let style = try resolver(width: 390).resolvedStyle(declarations: declarations, parent: SwiftUIResolvedStyle())
        XCTAssertEqual(style.keyword("display", default: ""), "block")
    }

    func testColorSchemeConditions() throws {
        let declarations = try declarations("""
          [
          {"property":"color","value":{"kind":"color","value":"#111111"},"when":{"colorScheme":"light"}},
          {"property":"color","value":{"kind":"color","value":"#eeeeee"},"when":{"colorScheme":"dark"}}
        ]
        """)
        let style = try resolver(scheme: "dark").resolvedStyle(declarations: declarations, parent: SwiftUIResolvedStyle())
        XCTAssertEqual(style.color("color")?.red ?? 0, 238 / 255, accuracy: 0.001)
    }

    func testInteractionConditions() throws {
        let declarations = try declarations("""
          [
          {"property":"opacity","value":{"kind":"number","value":0.5},"when":{"interaction":"hover"}}
        ]
        """)
        let idle = try resolver().resolvedStyle(declarations: declarations, parent: SwiftUIResolvedStyle())
        let hover = try resolver(interaction: "hover").resolvedStyle(declarations: declarations, parent: SwiftUIResolvedStyle())
        XCTAssertFalse(idle.has("opacity"))
        XCTAssertEqual(hover.number("opacity", default: 1), 0.5)
    }

    func testExpressionConditions() throws {
        let declarations = try declarations("""
          [
          {"property":"display","value":{"kind":"keyword","value":"flex"},"when":{"expr":{"kind":"binary","operator":"===","left":{"kind":"literal","value":"picker"},"right":{"kind":"literal","value":"picker"}},"equals":true}}
        ]
        """)
        let style = try resolver().resolvedStyle(declarations: declarations, parent: SwiftUIResolvedStyle())
        XCTAssertEqual(style.keyword("display", default: ""), "flex")
    }

    func testUnresolvedRefinementIsNeverPainted() throws {
        let declarations = try declarations("""
          [
          {"property":"width","value":{"kind":"unresolved","text":"width:10px","reason":"test","refinement":{"kind":"length","value":10,"unit":"px"}}}
        ]
        """)
        let style = try resolver().resolvedStyle(declarations: declarations, parent: SwiftUIResolvedStyle())
        XCTAssertFalse(style.has("width"))
        XCTAssertEqual(style.issues.count, 1)
        XCTAssertEqual(style.issues[0].text, "width:10px")
    }

    func testTokenResolutionAndDarkMode() throws {
        let json = """
        {"schemaVersion":1,"files":[],"components":[],"documentStyle":null,"tokens":[
          {"id":"accent","value":{"kind":"color","value":"#111111"},"modes":{"dark":{"kind":"color","value":"#eeeeee"}}}
        ]}
        """
        let resolver = SwiftUIStyleResolver(model: try model(json), environment: RenderEnvironment(viewportWidth: 390, viewportHeight: 844, colorScheme: "dark"))
        let declarations = try declarations(#"[{"property":"color","value":{"kind":"token","token":"accent"}}]"#)
        let style = resolver.resolvedStyle(declarations: declarations, parent: SwiftUIResolvedStyle())
        XCTAssertEqual(style.color("color")?.red ?? 0, 238 / 255, accuracy: 0.001)
    }

    func testNestedTokenResolution() throws {
        let json = """
        {"schemaVersion":1,"files":[],"components":[],"documentStyle":null,"tokens":[
          {"id":"outer","value":{"kind":"token","token":"inner"}},
          {"id":"inner","value":{"kind":"length","value":7,"unit":"px"}}
        ]}
        """
        let resolver = SwiftUIStyleResolver(model: try model(json), environment: RenderEnvironment(viewportWidth: 390, viewportHeight: 844))
        let declarations = try declarations(#"[{"property":"width","value":{"kind":"token","token":"outer"}}]"#)
        let style = resolver.resolvedStyle(declarations: declarations, parent: SwiftUIResolvedStyle())
        XCTAssertEqual(resolver.scalar(style.values["width"], axis: .horizontal, fontSize: 16, containerWidth: 100, containerHeight: 100), 7)
    }

    func testInheritedTypographyAndInheritKeyword() throws {
        var parent = SwiftUIResolvedStyle()
        parent.values["fontSize"] = .length(Length(value: 20, unit: "px"))
        parent.values["fontWeight"] = .number(700)
        let declarations = try declarations(#"[{"property":"fontWeight","value":{"kind":"keyword","value":"inherit"}}]"#)
        let style = try resolver().resolvedStyle(declarations: declarations, parent: parent)
        XCTAssertEqual(style.number("fontWeight", default: 0), 700)
    }

    func testNumberLineHeightMultipliesFontSize() throws {
        let value = try JSONDecoder().decode(StyleValue.self, from: Data(#"{"kind":"number","value":1.5}"#.utf8))
        XCTAssertEqual(try resolver().lineHeight(value, fontSize: 20, containerWidth: 100, containerHeight: 100), 30)
    }

    func testDisplayClassesDecode() throws {
        let json = """
        {"schemaVersion":1,"files":[],"components":[],"documentStyle":{"displayClasses":{"*":[{"className":"flex","declaration":{"property":"display","value":{"kind":"keyword","value":"flex"}}}]},"root":{"style":[]},"body":{"style":[]}}}
        """
        let decoded = try model(json)
        XCTAssertEqual(decoded.documentStyle?.displayClasses["*"]?.first?.className, "flex")
    }

    func testKeywordValuesFillFitAutoAndBoxKeywordsDecode() throws {
        for keyword in ["fill", "fit", "auto", "border-box", "content-box"] {
            let json = "{\"kind\":\"keyword\",\"value\":\"\(keyword)\"}"
            let value = try JSONDecoder().decode(StyleValue.self, from: Data(json.utf8))
            guard case .keyword(let decoded) = value else { return XCTFail("not a keyword") }
            XCTAssertEqual(decoded, keyword)
        }
    }

    func testTransformAndTracksValueKindsDecode() throws {
        let tracks = try JSONDecoder().decode(StyleValue.self, from: Data(#"{"kind":"tracks","tracks":[{"fr":1}]}"#.utf8))
        guard case .tracks(let decodedTracks) = tracks else { return XCTFail("not tracks") }
        XCTAssertEqual(decodedTracks.count, 1)
        let transforms = try JSONDecoder().decode(StyleValue.self, from: Data(#"{"kind":"transforms","operations":[{"translate":{"x":{"value":1,"unit":"px"},"y":{"value":2,"unit":"px"}}}]}"#.utf8))
        guard case .transforms(let operations) = transforms else { return XCTFail("not transforms") }
        XCTAssertEqual(operations.count, 1)
    }

    func testUnresolvedBadgeOverlayDoesNotChangeFittingGeometry() throws {
        var style = SwiftUIResolvedStyle()
        style.issues.append(RenderIssue(property: "width", text: "width:var(--x)", reason: "test", unrenderable: false))
        func fitting<V: View>(_ view: V) -> CGSize {
            let host = NSHostingView(rootView: view)
            host.frame = NSRect(x: 0, y: 0, width: 500, height: 500)
            host.layoutSubtreeIfNeeded()
            return host.fittingSize
        }
        let base = Rectangle().fill(Color.red).frame(width: 100, height: 50)
        let on = fitting(AnyView(base).duiUnresolvedOverlay(style: style, enabled: true))
        let off = fitting(AnyView(base).duiUnresolvedOverlay(style: style, enabled: false))
        XCTAssertEqual(on.width, off.width, accuracy: 0.01)
        XCTAssertEqual(on.height, off.height, accuracy: 0.01)
        XCTAssertEqual(off.width, 100, accuracy: 0.01)
        XCTAssertEqual(off.height, 50, accuracy: 0.01)
    }

    private func frames(rootJSON: String, width: Double = 390, height: Double = 844, scheme: String = "dark") throws -> [String: DuiFrameBox] {
        let json = """
        {"schemaVersion":1,"files":[],"components":[{"id":"root","name":"Root","root":\(rootJSON)}],"tokens":[],"documentStyle":null}
        """
        let decoded = try model(json)
        let store = DuiFrameStore()
        let host = NSHostingView(rootView: SwiftUINativeModelView(
            model: decoded,
            environment: RenderEnvironment(viewportWidth: width, viewportHeight: height, colorScheme: scheme),
            frameStore: store
        ))
        host.frame = NSRect(x: 0, y: 0, width: width, height: height)
        host.layoutSubtreeIfNeeded()
        RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.05))
        return Dictionary(uniqueKeysWithValues: store.snapshot().map { ($0.id, $0) })
    }

    func testLongTextWrapsAt390WithinParentWidth() throws {
        let longText = String(repeating: "wrapping evidence ", count: 24)
        let root = """
        {"kind":"element","id":"root","tag":"div","style":[{"property":"width","value":{"kind":"keyword","value":"fill"}}],"children":[
          {"kind":"text","id":"long-text","parts":[{"kind":"literal","value":"\(longText)"}]}
        ]}
        """
        let frames = try frames(rootJSON: root, width: 390, height: 844)
        let text = try XCTUnwrap(frames["long-text"])
        XCTAssertLessThanOrEqual(text.width, 390)
        XCTAssertGreaterThan(text.height, 30)
    }

    func testContentBoxMaxWidthIncludesPaddingAndBorderBoxDoesNot() throws {
        func target(boxSizing: String?) throws -> DuiFrameBox {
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
        let contentBox = try target(boxSizing: nil)
        XCTAssertEqual(contentBox.width, 242, accuracy: 0.75)
        let borderBox = try target(boxSizing: "border-box")
        XCTAssertEqual(borderBox.width, 200, accuracy: 0.75)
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
        var parent = SwiftUIResolvedStyle()
        parent.values["color"] = .color("#ff0000")
        let unresolved = try declarations(#"[{"property":"color","value":{"kind":"unresolved","text":"var(--missing)","reason":"test"}}]"#)
        let resolved = try resolver().resolvedStyle(declarations: unresolved, parent: parent)
        XCTAssertEqual(resolved.color("color")?.red ?? 0, 1, accuracy: 0.001)
        let link = swiftUIApplyUserAgentDefaults(style: resolved, tag: "a", role: "link")
        XCTAssertEqual(link.color("color")?.blue ?? 0, 238 / 255, accuracy: 0.01)
        XCTAssertEqual(link.keyword("textDecorationLine", default: ""), "underline")

        let inherit = try declarations(#"[{"property":"color","value":{"kind":"keyword","value":"inherit"}}]"#)
        let explicit = try resolver().resolvedStyle(declarations: inherit, parent: parent)
        let explicitLink = swiftUIApplyUserAgentDefaults(style: explicit, tag: "a", role: "link")
        XCTAssertEqual(explicitLink.color("color")?.red ?? 0, 1, accuracy: 0.001)
    }

    func testExpandedRootFontSizeDrivesRemAndFallbackIsExplicit() throws {
        let json = """
        {"schemaVersion":1,"files":[],"components":[],"documentStyle":{"rootFontSize":{"value":13,"unit":"px"},"root":{"style":[]},"body":{"style":[]}}}
        """
        let decoded = try model(json)
        XCTAssertEqual(decoded.documentStyle?.rootFontSize?.value, 13)
        let view = SwiftUINativeModelView(model: decoded, viewportWidth: 390, viewportHeight: 844)
        XCTAssertEqual(view.resolver.rootFontSize, 13)
        XCTAssertTrue(view.rootFontSizeProven)

        var fallbackJSON = try JSONSerialization.jsonObject(with: Data(json.utf8)) as! [String: Any]
        var document = fallbackJSON["documentStyle"] as! [String: Any]
        document.removeValue(forKey: "rootFontSize")
        fallbackJSON["documentStyle"] = document
        let fallbackData = try JSONSerialization.data(withJSONObject: fallbackJSON)
        let fallback = try JSONDecoder().decode(SourceModel.self, from: fallbackData)
        let fallbackView = SwiftUINativeModelView(model: fallback, viewportWidth: 390, viewportHeight: 844)
        XCTAssertEqual(fallbackView.resolver.rootFontSize, 16)
        XCTAssertFalse(fallbackView.rootFontSizeProven)
    }

}
