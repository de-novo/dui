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

    func testDecorationUnderlineValuesInheritButStrokeDetailsDoNot() throws {
        var parent = SwiftUIResolvedStyle()
        parent.values["textUnderlineOffset"] = .length(Length(value: 2, unit: "px"))
        parent.values["textUnderlinePosition"] = .keyword("under right")
        parent.values["textDecorationSkipInk"] = .keyword("all")
        parent.values["textDecorationStyle"] = .keyword("wavy")
        parent.values["textDecorationThickness"] = .length(Length(value: 2, unit: "px"))
        let style = try resolver().resolvedStyle(declarations: [], parent: parent)
        XCTAssertEqual(style.keyword("textUnderlinePosition", default: ""), "under right")
        XCTAssertEqual(style.keyword("textDecorationSkipInk", default: ""), "all")
        XCTAssertNotNil(style.values["textUnderlineOffset"])
        XCTAssertNil(style.values["textDecorationStyle"])
        XCTAssertNil(style.values["textDecorationThickness"])
    }

    func testDecorationDetailsReportOnlyWhenRelevantToActiveLines() throws {
        func annotated(line: String) -> Set<String> {
            var style = SwiftUIResolvedStyle()
            style.values["textDecorationLine"] = .keyword(line)
            style.values["textDecorationColor"] = .color("#ff0000")
            style.values["textDecorationStyle"] = .keyword("wavy")
            style.values["textDecorationThickness"] = .length(Length(value: 2, unit: "px"))
            style.values["textUnderlineOffset"] = .length(Length(value: 1, unit: "px"))
            style.values["textUnderlinePosition"] = .keyword("under right")
            style.values["textDecorationSkipInk"] = .keyword("all")
            return Set(swiftUIAnnotateDecorationDetailsUnsupported(style: style).issues.map(\.property))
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

    private func componentModel(_ rootJSON: String, documentStyle: String = "null") throws -> SourceModel {
        try model("""
        {"schemaVersion":1,"files":[],"components":[{"id":"root","name":"Root","root":\(rootJSON)}],"tokens":[],"documentStyle":\(documentStyle)}
        """)
    }

    private func renderedFrames(rootJSON: String, width: Double = 390, height: Double = 844, labels: Bool = true, documentStyle: String = "null") throws -> [String: DuiFrameBox] {
        let decoded = try componentModel(rootJSON, documentStyle: documentStyle)
        let store = DuiFrameStore()
        let content = SwiftUINativeModelView(
            model: decoded,
            environment: RenderEnvironment(viewportWidth: width, viewportHeight: height),
            unresolvedLabels: labels,
            frameStore: store
        )
        let hosting = NSHostingView(rootView: content)
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: width, height: height), styleMask: [.borderless], backing: .buffered, defer: false)
        window.contentView = hosting
        window.orderBack(nil)
        hosting.layoutSubtreeIfNeeded()
        RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.12))
        window.orderOut(nil)
        return Dictionary(uniqueKeysWithValues: store.snapshot().map { ($0.id, $0) })
    }

    func testContentDrivenRowDoesNotConsumeRemainingColumnHeight() throws {
        let root = """
        {"kind":"element","id":"root","tag":"div","style":[
          {"property":"display","value":{"kind":"keyword","value":"flex"}},
          {"property":"direction","value":{"kind":"keyword","value":"column"}},
          {"property":"width","value":{"kind":"keyword","value":"fill"}},
          {"property":"height","value":{"kind":"keyword","value":"fill"}}
        ],"children":[
          {"kind":"element","id":"first","tag":"div","style":[{"property":"height","value":{"kind":"length","value":30,"unit":"px"}}],"children":[]},
          {"kind":"element","id":"row","tag":"div","style":[
            {"property":"display","value":{"kind":"keyword","value":"flex"}},
            {"property":"direction","value":{"kind":"keyword","value":"row"}},
            {"property":"alignItems","value":{"kind":"keyword","value":"stretch"}}
          ],"children":[
            {"kind":"element","id":"control","tag":"div","style":[{"property":"height","value":{"kind":"length","value":20,"unit":"px"}},{"property":"width","value":{"kind":"length","value":40,"unit":"px"}}],"children":[]}
          ]}
        ]}
        """
        let frames = try renderedFrames(rootJSON: root)
        XCTAssertEqual(try XCTUnwrap(frames["first"]).height, 30, accuracy: 1)
        XCTAssertEqual(try XCTUnwrap(frames["row"]).height, 20, accuracy: 1)
        XCTAssertEqual(try XCTUnwrap(frames["control"]).height, 20, accuracy: 1)
    }

    func testClosedSelectUsesSelectedOptionTextAndWebControlGeometry() throws {
        let root = """
        {"kind":"element","id":"root","tag":"div","style":[{"property":"width","value":{"kind":"keyword","value":"fill"}}],"children":[
          {"kind":"element","id":"select","tag":"select","style":[
            {"property":"height","value":{"kind":"length","value":2.25,"unit":"rem"}},
            {"property":"paddingStart","value":{"kind":"length","value":2,"unit":"rem"}},
            {"property":"paddingEnd","value":{"kind":"length","value":2,"unit":"rem"}},
            {"property":"borderWidth","value":{"kind":"length","value":1,"unit":"px"}},
            {"property":"fontSize","value":{"kind":"length","value":14,"unit":"px"}},
            {"property":"lineHeight","value":{"kind":"length","value":20,"unit":"px"}}
          ],"children":[
            {"kind":"element","id":"option-ko","tag":"option","props":{"value":{"kind":"literal","value":"ko"}},"children":[{"kind":"text","id":"ko-text","parts":[{"kind":"literal","value":"한국어"}]}]},
            {"kind":"element","id":"option-en","tag":"option","props":{"value":{"kind":"literal","value":"en"}},"children":[{"kind":"text","id":"en-text","parts":[{"kind":"literal","value":"영어"}]}]}
          ]}
        ]}
        """
        let document = #"{"rootFontSize":{"value":13,"unit":"px"},"root":{"style":[]},"body":{"style":[]}}"#
        let decoded = try componentModel(root, documentStyle: document)
        let view = SwiftUINativeModelView(model: decoded, viewportWidth: 390, viewportHeight: 844)
        guard case .element(let rootElement) = decoded.components[0].root,
              case .element(let select) = rootElement.children[0] else {
            return XCTFail("fixture shape")
        }
        XCTAssertEqual(view.selectedSelectText(props: select.props, children: select.children), "한국어")
        let selectStyle = view.styleForElement(select, parent: view.documentParent)
        XCTAssertGreaterThan(view.selectIntrinsicContentWidth(children: select.children, style: selectStyle, parentFontSize: 13), 90)
        let frames = try renderedFrames(rootJSON: root, documentStyle: document)
        let frame = try XCTUnwrap(frames["select"])
        XCTAssertEqual(frame.height, 29.25, accuracy: 1)
        XCTAssertEqual(frame.width, 107, accuracy: 10)
        XCTAssertEqual(try XCTUnwrap(frames["option-ko"]).width, 0, accuracy: 0.1)
    }

    func testPureInlineTextAndLinkRunsConcatenateIntoOneLineBox() throws {
        let root = """
        {"kind":"element","id":"root","tag":"div","style":[{"property":"width","value":{"kind":"keyword","value":"fill"}}],"children":[
          {"kind":"element","id":"terms","tag":"p","style":[
            {"property":"textAlign","value":{"kind":"keyword","value":"center"}},
            {"property":"fontSize","value":{"kind":"length","value":14,"unit":"px"}},
            {"property":"lineHeight","value":{"kind":"number","value":1.4285714285714286}}
          ],"children":[
            {"kind":"element","id":"terms-link","tag":"a","role":"link","children":[{"kind":"text","id":"terms-text","parts":[{"kind":"literal","value":"이용약관"}]}]},
            {"kind":"element","id":"separator","tag":"span","children":[{"kind":"text","id":"separator-text","parts":[{"kind":"literal","value":" · "}]}]},
            {"kind":"element","id":"privacy-link","tag":"a","role":"link","children":[{"kind":"text","id":"privacy-text","parts":[{"kind":"literal","value":"개인정보처리방침"}]}]}
          ]}
        ]}
        """
        let decoded = try componentModel(root)
        let view = SwiftUINativeModelView(model: decoded, viewportWidth: 390, viewportHeight: 844)
        guard case .element(let rootElement) = decoded.components[0].root,
              case .element(let terms) = rootElement.children[0] else {
            return XCTFail("fixture shape")
        }
        XCTAssertNotNil(view.inlineConcatenation(terms.children, parent: SwiftUIResolvedStyle(), parentFontSize: 16))
        let frame = try XCTUnwrap(renderedFrames(rootJSON: root)["terms"])
        XCTAssertEqual(frame.height, 20, accuracy: 1.5)
        XCTAssertLessThan(frame.height, 30)
    }

    func testInputResolvedBackgroundIsThePaintedBoxFill() throws {
        let root = """
        {"kind":"element","id":"root","tag":"div","children":[
          {"kind":"element","id":"email","tag":"input","style":[
            {"property":"background","value":{"kind":"color","value":"#f0f0f1"}},
            {"property":"borderWidth","value":{"kind":"length","value":1,"unit":"px"}}
          ],"children":[]}
        ]}
        """
        let decoded = try componentModel(root)
        let view = SwiftUINativeModelView(model: decoded, viewportWidth: 390, viewportHeight: 844)
        guard case .element(let rootElement) = decoded.components[0].root,
              case .element(let input) = rootElement.children[0] else {
            return XCTFail("fixture shape")
        }
        let style = view.styleForElement(input, parent: view.documentParent)
        let visual = view.boxVisual(style, fontSize: 16)
        XCTAssertEqual(visual.fill?.red ?? 0, 240 / 255, accuracy: 0.01)
        XCTAssertEqual(visual.fill?.green ?? 0, 240 / 255, accuracy: 0.01)
        XCTAssertEqual(visual.fill?.blue ?? 0, 241 / 255, accuracy: 0.01)
    }

    func testUnresolvedBadgeOverlayDoesNotChangeSwiftUIElementGeometry() throws {
        let root = """
        {"kind":"element","id":"root","tag":"div","style":[{"property":"width","value":{"kind":"keyword","value":"fill"}}],"children":[
          {"kind":"element","id":"target","tag":"div","style":[
            {"property":"width","value":{"kind":"length","value":120,"unit":"px"}},
            {"property":"height","value":{"kind":"length","value":40,"unit":"px"}},
            {"property":"background","value":{"kind":"unresolved","text":"var(--missing)","reason":"test"}}
          ],"children":[]}
        ]}
        """
        let on = try XCTUnwrap(renderedFrames(rootJSON: root, labels: true)["target"])
        let off = try XCTUnwrap(renderedFrames(rootJSON: root, labels: false)["target"])
        XCTAssertEqual(on.x, off.x, accuracy: 0.01)
        XCTAssertEqual(on.y, off.y, accuracy: 0.01)
        XCTAssertEqual(on.width, off.width, accuracy: 0.01)
        XCTAssertEqual(on.height, off.height, accuracy: 0.01)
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

    func testPlaceholderSubjectAndFillLayersDecode() throws {
        let source = try model(#"{"schemaVersion":1,"files":[],"components":[{"id":"c","name":"C","root":{"kind":"placeholder","id":"p","reason":"operand.items is not statically enumerable","subject":"items","location":{"file":"x.tsx","line":1,"column":1,"start":0,"end":1}}}],"tokens":[],"documentStyle":null}"#)
        guard case .placeholder(let placeholder) = source.components[0].root else {
            return XCTFail("expected placeholder")
        }
        XCTAssertEqual(placeholder.subject, "items")
        XCTAssertEqual(placeholder.location?.file, "x.tsx")

        let value = try JSONDecoder().decode(StyleValue.self, from: Data(##"{"kind":"fillLayers","layers":[{"paint":{"kind":"solid","color":"#112233"}},{"paint":{"kind":"linearGradient","angle":90,"stops":[{"color":"#000000"},{"color":"#ffffff"}]}}]}"##.utf8))
        guard case .fillLayers(let layers) = value else { return XCTFail("expected fill layers") }
        XCTAssertEqual(layers.count, 2)
    }

}
