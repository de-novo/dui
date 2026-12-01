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
}
