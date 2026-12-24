// A view of the application that moves beside the caret of a drop (`UITextCursorDropPositionAnimator`).
import UIKit

private final class Link: NSObject {
  private var link: CADisplayLink?
  private let body: (Double) -> Void
  init(_ body: @escaping (Double) -> Void) {
    self.body = body
    super.init()
    link = CADisplayLink(target: self, selector: #selector(tick))
    link!.add(to: .main, forMode: .common)
  }
  @objc private func tick() { body(link!.targetTimestamp) }
  func end() { link!.invalidate() }
}

/// The share of its way that the view has gone after each frame.
func carets(_ given: Facts) throws -> Facts {
  let window = stage()
  let field = UITextField(frame: CGRect(x: 0, y: 0, width: 300, height: 40))
  field.text = "some words to drop into"
  let (cursor, view) = (UIStandardTextCursorView(), UIView(frame: CGRect(x: -5, y: 100, width: 10, height: 10)))
  [field, view].forEach(window.addSubview)
  field.addSubview(cursor)
  window.layoutIfNeeded()
  let animator = UITextCursorDropPositionAnimator(textCursorView: cursor, textInput: field)!
  let place = { (letter: Int, isAnimated: Bool) in animator.placeCursor(at: field.position(from: field.beginningOfDocument, offset: letter)!, animated: isAnimated) }
  place(given["from"] as! Int, false)
  wait(0.3)
  var rows: [[Double]] = []
  let start = CACurrentMediaTime()
  let link = Link { now in rows.append([rounded((now - start) * 1000), rounded(Double(view.layer.presentation()!.position.x) / 1000)]) }
  animator.animate(alongsideChanges: { view.center.x = 1000 }, completion: nil)
  place(given["to"] as! Int, given["animated"] as! Bool)
  wait(0.6)
  link.end()
  return ["name": given["name"]!, "at": rows]
}
