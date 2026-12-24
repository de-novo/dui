// How a popover opens and closes. The window server moves its window, so the host asks the server
// for the frame and the opacity of that window. A popover needs a window that is shown: this one
// stands far outside every screen, and the host stops before a popover would stand on one.
import AppKit

/// Far enough from the screens that nothing of the popover comes near them.
private let away = 30_000.0
private let screens = NSScreen.screens.map { $0.frame.insetBy(dx: -100, dy: -100) }

private func keepOff(_ window: NSWindow) {
  guard screens.contains(where: { $0.intersects(window.frame) }) else { return }
  window.alphaValue = 0
  FileHandle.standardError.write(Data("a popover would stand on a screen: \(window.frame)\n".utf8))
  exit(1)
}

/// Where the window stands for a popover whose arrow is on one side: there is room only towards
/// the screens. The arrow is in the middle of that side, as the popover is not pushed aside.
private func place(_ side: String, _ size: CGSize, _ view: CGSize) -> (CGPoint, NSRectEdge) {
  let across = CGPoint(x: (size.width - view.width) / 2, y: (size.height - view.height) / 2)
  switch side {
  case "top": return (CGPoint(x: across.x, y: away), .minY)
  case "bottom": return (CGPoint(x: across.x, y: -away), .maxY)
  case "left": return (CGPoint(x: -away, y: across.y), .maxX)
  default: return (CGPoint(x: away, y: across.y), .minX)
  }
}

private final class Watch: NSObject, NSPopoverDelegate {
  private(set) var isDone = false
  private var frames: NSKeyValueObservation?

  func popoverWillShow(_ notification: Notification) {
    guard let window = window(of: notification) else { return }
    keepOff(window)
    frames = window.observe(\.frame) { window, _ in keepOff(window) }
  }
  func popoverDidShow(_: Notification) { isDone = true }
  func popoverDidClose(_: Notification) { isDone = true }
  func begin() { isDone = false }

  func window(of notification: Notification) -> NSWindow? {
    (notification.object as? NSPopover)?.contentViewController?.view.window
  }
}

/// The frame and the opacity that the server gives a window, y down.
private func shown(_ number: Int) -> (CGRect, Double)? {
  let list = CGWindowListCopyWindowInfo([.optionIncludingWindow], CGWindowID(number)) as? [Facts]
  guard let facts = list?.first, let bounds = facts[kCGWindowBounds as String] as? [String: Double] else { return nil }
  let frame = CGRect(x: bounds["X"] ?? 0, y: bounds["Y"] ?? 0, width: bounds["Width"] ?? 0, height: bounds["Height"] ?? 0)
  return (frame, facts[kCGWindowAlpha as String] as? Double ?? 0)
}

/// Each picture of the server while `watch` waits: the time, the opacity and the frame.
private func pictures(_ number: () -> Int?, until watch: Watch) -> [(Double, Double, CGRect)] {
  var found: [(Double, Double, CGRect)] = []
  let start = CACurrentMediaTime()
  while !watch.isDone, CACurrentMediaTime() - start < 5 {
    RunLoop.main.run(mode: .default, before: Date(timeIntervalSinceNow: 0.001))
    guard let number = number(), let (frame, opacity) = shown(number), !frame.isEmpty else { continue }
    if let last = found.last, last.1 == opacity, last.2 == frame { continue }
    found.append(((CACurrentMediaTime() - start) * 1000, opacity, frame))
  }
  return found
}

/// The pictures of a popover that opens and closes, with their frames from the corner of the
/// open one.
func popovers(_ given: Facts) throws -> Facts {
  let size = (given["size"] as! [Double]).withUnsafeBufferPointer { CGSize(width: $0[0], height: $0[1]) }
  let frame = (given["frame"] as! [Double]).withUnsafeBufferPointer { CGSize(width: $0[0], height: $0[1]) }
  let view = CGSize(width: 20, height: 20)
  let (point, edge) = place(given["side"] as! String, frame, view)
  let window = NSWindow(contentRect: CGRect(origin: point, size: view), styleMask: [.borderless], backing: .buffered, defer: false)
  window.isReleasedWhenClosed = false
  let (popover, controller, watch) = (NSPopover(), NSViewController(), Watch())
  controller.view = NSView(frame: CGRect(origin: .zero, size: size))
  (popover.contentViewController, popover.contentSize, popover.delegate) = (controller, size, watch)
  window.orderFrontRegardless()
  keepOff(window)
  popover.show(relativeTo: CGRect(origin: .zero, size: view), of: window.contentView!, preferredEdge: edge)
  let enter = pictures({ controller.view.window?.windowNumber }, until: watch)
  guard let number = controller.view.window?.windowNumber, let (open, _) = shown(number) else { throw HostError("the popover did not open") }
  guard open.size == frame else { throw HostError("the open popover is \(open.size)") }
  watch.begin()
  popover.close()
  let exit = pictures({ number }, until: watch)
  window.orderOut(nil)
  let written = { (all: [(Double, Double, CGRect)]) in
    all.map { time, opacity, frame in [rounded(time, 10), rounded(opacity, 1e6), frame.minX - open.minX, frame.minY - open.minY, frame.width, frame.height] }
  }
  return given.merging(["at": ["enter": written(enter), "exit": written(exit)]]) { $1 }
}
