// Draws a picture smaller with Core Graphics, for fixtures/native-core-image/shrunk-*.png, which
// the painter's pictures are compared with. It shows no window.
//
//   swift scripts/platforms/picture-shrink-proof.swift PICTURE FOLDER
import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

let arguments = CommandLine.arguments
guard arguments.count == 3,
  let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: arguments[1]) as CFURL, nil),
  let picture = CGImageSourceCreateImageAtIndex(source, 0, nil)
else { fatalError("a picture and a folder") }

/// Whole sizes, one that shrinks in one direction only, and one that ends between two pixels.
for (width, height) in [(33.0, 24.0), (22, 16), (13, 9), (5, 4), (20, 64), (30.5, 20.25)] {
  let space = CGColorSpace(name: CGColorSpace.sRGB)!
  let context = CGContext(
    data: nil, width: Int(width.rounded(.up)), height: Int(height.rounded(.up)), bitsPerComponent: 8,
    bytesPerRow: 0, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  // The place of the picture counts from the top.
  context.draw(picture, in: CGRect(x: 0, y: Double(context.height) - height, width: width, height: height))
  let file = URL(fileURLWithPath: "\(arguments[2])/shrunk-\(width)x\(height).png")
  let destination = CGImageDestinationCreateWithURL(file as CFURL, UTType.png.identifier as CFString, 1, nil)!
  CGImageDestinationAddImage(destination, context.makeImage()!, nil)
  guard CGImageDestinationFinalize(destination) else { fatalError("\(file.path) was not written") }
}
