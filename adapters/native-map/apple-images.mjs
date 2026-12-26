// The facts of an image of Apple that need more of the image than their own value.
//
// The cap insets of an image are the parts at its sides that keep their size while the rest
// stretches or repeats (`UIImage.resizableImage(withCapInsets:)`, `NSImage.capInsets`, SwiftUI
// `Image.resizable(capInsets:)`). Measured with a numbered image on Mac Catalyst and macOS
// 26.5: UIKit and SwiftUI start their tiles at the left and the top, AppKit at the left and the
// bottom. The insets are in points of the image, so its size in points gives their share.
import { view } from "./appearance.mjs";

export const appleImageRules = {
  capInsets: view("capInsets"),
  flippedImage: view("flippedImage"),
  alignmentRect: view("alignmentRect"),
};
