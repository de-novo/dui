// Menus and popovers exist only while AppKit shows them. The host makes every window transparent
// from its making before it opens one, reads it, and closes it, so nothing is seen on the screen.
import AppKit

/// Makes every window that AppKit has made but not shown yet transparent, and deaf to the mouse.
private func hideNew() {
  for window in app.windows where !window.isVisible {
    window.alphaValue = 0
    window.ignoresMouseEvents = true
  }
}

func stop(_ reason: String) -> Never {
  FileHandle.standardError.write("\(reason)\n".data(using: .utf8)!)
  exit(1)
}

/// Reads a window at once, because AppKit empties it when it closes it. It stops the host if the
/// window can be seen.
func unseen(_ window: NSWindow, in scene: Scene) -> Staged {
  guard window.alphaValue == 0, let frame = window.contentView?.superview else { stop("a \(type(of: window)) opened that the host has not hidden") }
  frame.layoutSubtreeIfNeeded()
  window.displayIfNeeded()
  CATransaction.flush()
  var staged = Staged(window: window, frame: frame, layers: frame.subviews)
  let parts = laidOut(frame).merging(["corners": frame.subviews.compactMap(\.layer).flatMap(corners)]) { $1 }
  let pictures = Dictionary(uniqueKeysWithValues: scales.compactMap { scale in
    (try? layerPicture(staged, scene: scene, scale: scale)).map { (scale, $0) }
  })
  staged.taken = Taken(parts: parts, pictures: pictures)
  return staged
}

extension NSWindow {
  @objc fileprivate func unseenOrder(_ mode: OrderingMode, relativeTo other: Int) {
    alphaValue = 0
    ignoresMouseEvents = true
    unseenOrder(mode, relativeTo: other)
  }

  @objc fileprivate func unseenAlpha(_: CGFloat) { unseenAlpha(0) }

  /// SwiftUI orders its windows in by a way of its own, so they are transparent from their making.
  @objc fileprivate func unseenWindow(contentRect: NSRect, styleMask: StyleMask, backing: BackingStoreType, defer flag: Bool) -> NSWindow {
    let window = unseenWindow(contentRect: contentRect, styleMask: styleMask, backing: backing, defer: flag)
    window.alphaValue = 0
    return window
  }
}

/// From now on every window stays transparent, also one that AppKit makes and orders in at once.
func keepWindowsUnseen() { _ = allUnseen }
private let allUnseen: Void = {
  let pairs = [
    (#selector(setter: NSWindow.alphaValue), #selector(NSWindow.unseenAlpha(_:))),
    (#selector(NSWindow.order(_:relativeTo:)), #selector(NSWindow.unseenOrder(_:relativeTo:))),
    (#selector(NSWindow.init(contentRect:styleMask:backing:defer:)), #selector(NSWindow.unseenWindow(contentRect:styleMask:backing:defer:))),
  ]
  for (own, ours) in pairs {
    guard let own = class_getInstanceMethod(NSWindow.self, own), let ours = class_getInstanceMethod(NSWindow.self, ours) else { stop("NSWindow has no \(own)") }
    method_exchangeImplementations(own, ours)
  }
}()

/// Ends the host when a menu stays open, which would take the clicks of whoever uses the machine.
private func limited<T>(_ body: () -> T) -> T {
  let limit = DispatchWorkItem { stop("a menu stayed open for two seconds") }
  DispatchQueue.global().asyncAfter(deadline: .now() + 2, execute: limit)
  defer { limit.cancel() }
  return body()
}

/// One host at a time opens menus: macOS closes a menu when another process opens one.
private func alone<T>(_ body: () -> T) -> T {
  let file = open(NSTemporaryDirectory() + "appkit-host-menus.lock", O_CREAT | O_RDWR, 0o600)
  flock(file, LOCK_EX)
  defer { close(file) }
  return body()
}

/// The corner radii that the layers of the glass answer.
private func corners(_ layer: CALayer) -> [Facts] {
  let own: [Facts] = layer.cornerRadius > 0 ? [["radius": number(layer.cornerRadius), "curve": layer.cornerCurve.rawValue, "width": number(layer.bounds.width), "height": number(layer.bounds.height)]] : []
  return own + (layer.sublayers ?? []).flatMap(corners)
}

private final class MenuWatch: NSObject, NSMenuDelegate {
  func menuWillOpen(_ menu: NSMenu) { hideNew() }
}

/// Opens a menu for a moment. `highlight` is how often the arrow key goes down in it. A menu that
/// another process closed too early is opened again.
func openMenu(_ menu: NSMenu, in scene: Scene, highlight: Int) -> Staged {
  keepWindowsUnseen()
  let open = alone {
    (0..<5).lazy.compactMap { _ in limited { opened(menu, in: scene, highlight: highlight) } }.first
  }
  if let open { return open }
  stop("something closed the menu before the host could read it")
}

private func opened(_ menu: NSMenu, in scene: Scene, highlight: Int) -> Staged? {
  let watch = MenuWatch()
  menu.delegate = watch
  menu.appearance = scene.appearance
  menu.autoenablesItems = false
  var open: Staged?
  for _ in 0..<highlight {
    let arrow = "\u{F701}"
    let down = NSEvent.keyEvent(
      with: .keyDown, location: .zero, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: 0, context: nil,
      characters: arrow, charactersIgnoringModifiers: arrow, isARepeat: false, keyCode: 125)
    if let down { app.postEvent(down, atStart: false) }
  }
  let read = Timer(timeInterval: highlight > 0 ? 0.2 : 0.05, repeats: false) { _ in
    guard let window = app.windows.first(where: \.isVisible) else { return }
    if highlight == 0 || menu.highlightedItem != nil { open = unseen(window, in: scene) }
    menu.cancelTrackingWithoutAnimation()
  }
  RunLoop.current.add(read, forMode: .eventTracking)
  menu.popUp(positioning: nil, at: .zero, in: nil)
  read.invalidate()
  return withExtendedLifetime(watch) { open }
}

private final class PopoverWatch: NSObject, NSPopoverDelegate {
  func popoverWillShow(_ notification: Notification) { hideNew() }
}

/// Shows a popover for a moment beside a view of a window that is transparent and far outside.
func openPopover(_ content: NSView, edge: NSRectEdge, isFull: Bool = false, in scene: Scene) -> Staged {
  keepWindowsUnseen()
  let owner = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 400, height: 400), styleMask: [.borderless], backing: .buffered, defer: false)
  owner.isReleasedWhenClosed = false
  owner.alphaValue = 0
  owner.ignoresMouseEvents = true
  owner.orderBack(nil)
  let watch = PopoverWatch()
  let popover = NSPopover()
  popover.delegate = watch
  popover.animates = false
  popover.hasFullSizeContent = isFull
  popover.appearance = scene.appearance
  let controller = NSViewController()
  controller.view = content
  popover.contentViewController = controller
  popover.contentSize = content.frame.size
  popover.show(relativeTo: NSRect(x: 190, y: 190, width: 20, height: 20), of: owner.contentView!, preferredEdge: edge)
  guard let window = content.window else { stop("the popover did not open") }
  // The glass behind it takes its shape once the run loop turns.
  RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.1))
  let open = unseen(window, in: scene)
  popover.close()
  owner.close()
  return withExtendedLifetime(watch) { open }
}
