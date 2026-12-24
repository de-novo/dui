// The finger and the keys for the app: drags past the edge, pinches past the largest zoom, and
// the tab key while the app shows what can have the focus.
import XCTest

final class Touch: XCTestCase {
  @MainActor func testAll() {
    let app = XCUIApplication()
    app.launch()
    // Asking the app what it shows takes time from the frames that it measures.
    sleep(20)
    let (keys, ready) = (app.staticTexts["keys"], app.staticTexts["ready"])
    XCTAssert(keys.waitForExistence(timeout: 90))
    if UIDevice.current.userInterfaceIdiom == .pad {
      for key in [XCUIKeyboardKey.tab, .downArrow, .downArrow, .upArrow] { app.typeKey(key, modifierFlags: []) }
    }
    XCTAssert(ready.waitForExistence(timeout: 30))
    let (view, next) = (app.scrollViews["scroll"], app.buttons["next"])
    let at = { (x: Double, y: Double) in view.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: x, dy: y)) }
    let drag = { (from: (Double, Double), to: (Double, Double), speed: Double, hold: Double) in
      at(from.0, from.1).press(forDuration: 0.05, thenDragTo: at(to.0, to.1), withVelocity: XCUIGestureVelocity(rawValue: speed), thenHoldForDuration: hold)
      sleep(2)
      next.tap()
    }
    for (far, speed) in [(40.0, 60.0), (140, 60), (220, 60), (80, 200), (220, 200), (140, 800), (330, 400)] { drag((150, 40), (150, 40 + far), speed, 0.5) }
    drag((20, 200), (280, 200), 200, 0.5)
    drag((150, 20), (150, 160), 200, 0.5)
    drag((150, 40), (150, 260), 200, 0.5)
    for speed in [800.0, 1600, 3200] { drag((150, 60), (150, 260), speed, 0) }
    for (scale, speed) in [(4.0, 3.0), (0.4, -1.0)] {
      view.pinch(withScale: scale, velocity: speed)
      sleep(2)
      next.tap()
    }
    sleep(1)
    app.launchArguments = ["again", "-AppleTextDirection", "YES", "-NSForceRightToLeftWritingDirection", "YES"]
    app.launch()
    XCTAssert(ready.waitForExistence(timeout: 60))
  }
}
