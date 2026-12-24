// Views of UIKit that move by themselves: the cursor of a text, the progress of a page control
// and the pictures of an image view.
import UIKit

private final class NoDelegate: NSObject, UITextSelectionDisplayInteractionDelegate {}

/// Stops the clock of the window and looks at every time.
private func looked(_ window: UIWindow, _ layer: CALayer, _ times: [Double], _ look: (CALayer) -> Facts) throws -> [[Any]] {
  guard let key = layer.animationKeys()?.first, let start = layer.animation(forKey: key)?.beginTime else { throw HostError("nothing moves") }
  window.layer.speed = 0
  return times.map { time in
    window.layer.timeOffset = start + time / 1000
    CATransaction.flush()
    return [time, look(layer.presentation() ?? layer)]
  }
}

private func cursor(_ window: UIWindow, _ times: [Double]) throws -> [[Any]] {
  let text = UITextView(frame: CGRect(x: 0, y: 0, width: 200, height: 40))
  window.addSubview(text)
  let delegate = NoDelegate()
  let interaction = UITextSelectionDisplayInteraction(textInput: text, delegate: delegate)
  window.rootViewController!.view.addInteraction(interaction)
  interaction.isActivated = true
  let cursor = interaction.cursorView
  cursor.isBlinking = true
  cursor.resetBlinkAnimation()
  wait(0.05)
  return try looked(window, cursor.layer.sublayers![0], times) { ["opacity": rounded(Double($0.opacity))] }
}

private func pageProgress(_ window: UIWindow, _ times: [Double]) -> [[Any]] {
  let control = UIPageControl(frame: CGRect(x: 0, y: 0, width: 300, height: 30))
  control.numberOfPages = 3
  let progress = UIPageControlProgress()
  control.progress = progress
  window.addSubview(control)
  wait(0.1)
  // The indicator of the current page holds the track and, over it, the part that grows.
  let track = control.layer.sublayers![0].sublayers![1].sublayers![0].sublayers![0]
  return times.map { time in
    progress.currentProgress = Float(time / 1000)
    control.layoutIfNeeded()
    return [time, ["width": rounded(Double(track.sublayers![1].frame.width), 100), "track": Double(track.frame.width)]]
  }
}

private func pictures(_ window: UIWindow, _ times: [Double], _ spec: Facts) throws -> [[Any]] {
  let given = spec["arguments"] as! Facts
  let view = UIImageView(frame: CGRect(x: 0, y: 0, width: 10, height: 10))
  let images = (0..<3).map { _ in UIGraphicsImageRenderer(size: CGSize(width: 1, height: 1)).image { _ in } }
  window.addSubview(view)
  if spec["type"] as? String == "UIImage.animatedImage" {
    // A picture that moves by itself plays as soon as the view has it.
    view.image = UIImage.animatedImage(with: images, duration: given["duration"] as? Double ?? 0)
  } else {
    view.animationImages = images
    if let duration = given["animationDuration"] as? Double { view.animationDuration = duration }
    view.startAnimating()
  }
  wait(0.05)
  return try looked(window, view.layer, times) { layer in
    ["picture": images.firstIndex { layer.contents.map { $0 as AnyObject } === $0.cgImage } ?? -1]
  }
}

func widgets(_ given: Facts) throws -> Facts {
  let window = stage()
  let times = given["times"] as! [Double]
  let fact = (given["facts"] as! [Facts])[0]
  let rows =
    switch fact["type"] as? String {
    case "UITextCursorView": try cursor(window, times)
    case "UIPageControlTimerProgress": pageProgress(window, times)
    default: try pictures(window, times, fact["spec"] as! Facts)
    }
  return ["name": given["name"]!, "at": rows]
}
