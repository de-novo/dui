import XCTest

final class TapTests: XCTestCase {
    func testDispatch() throws {
        continueAfterFailure = true
        let app = XCUIApplication()
        app.launch()
        let ids = [
            "swiftui-enabled",
            "swiftui-disabled",
            "uikit-default-enabled",
            "uikit-default-disabled",
            "uikit-config-enabled",
            "uikit-config-disabled",
        ]
        var rows: [[String: Any]] = []
        for id in ids { rows.append(tap(app, id)) }
        let payload: [String: Any] = [
            "method": "XCUITest",
            "event": "tap",
            "bundleIdentifier": "sh.dui.ios-control-causes",
            "note": "element.tap when hittable. coordinate tap when the element exists and is not hittable. This is not sendActions.",
            "rows": rows,
        ]
        let data = try JSONSerialization.data(withJSONObject: payload, options: [.prettyPrinted, .sortedKeys])
        let url = URL(fileURLWithPath: "/tmp/ios-control-causes-uitest.json")
        try data.write(to: url)
        let line = String(data: data, encoding: .utf8)!.replacingOccurrences(of: "\n", with: " ")
        print("CAUSE_JSON \(line)")
        XCTAssertTrue(FileManager.default.fileExists(atPath: url.path))
        XCTAssertTrue(rows.contains { ($0["exists"] as? Bool) == true }, "no control was visible to XCUITest")
    }

    private func tap(_ app: XCUIApplication, _ id: String) -> [String: Any] {
        let button = app.buttons[id]
        let any = app.descendants(matching: .any)[id]
        let element: XCUIElement
        let query: String
        if button.waitForExistence(timeout: 3) {
            element = button
            query = "button"
        } else if any.waitForExistence(timeout: 2) {
            element = any
            query = "any"
        } else {
            return ["id": id, "exists": false, "query": "missing", "method": "not-found", "before": NSNull(), "after": NSNull()]
        }
        let count = countElement(app, id)
        let before = count.exists ? count.label : ""
        var method = "not-tapped"
        if element.isHittable {
            element.tap()
            method = "element-tap"
        } else {
            element.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap()
            method = "coordinate-tap"
        }
        let deadline = Date().addingTimeInterval(element.isEnabled ? 2 : 0.4)
        var after = count.exists ? count.label : ""
        while after == before && Date() < deadline {
            RunLoop.current.run(until: Date().addingTimeInterval(0.1))
            after = count.exists ? count.label : after
        }
        return [
            "id": id,
            "exists": true,
            "query": query,
            "hittable": element.isHittable,
            "enabled": element.isEnabled,
            "method": method,
            "before": before,
            "after": after,
            "fired": before != after,
        ]
    }

    private func countElement(_ app: XCUIApplication, _ id: String) -> XCUIElement {
        let identified = app.staticTexts[id + "-count"]
        if identified.exists { return identified }
        return app.descendants(matching: .staticText)[id + "-count"]
    }
}
