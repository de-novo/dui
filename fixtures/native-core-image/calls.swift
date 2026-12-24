import AppKit
import CoreImage
import CoreImage.CIFilterBuiltins

/// The recipes of the pictures, in the ways an app writes them.
final class Pictures {
  let photo = CIImage(contentsOf: Bundle.main.url(forResource: "dots", withExtension: "png")!)!
  let strength: Float = 0.8
  var blur = 3.0

  func typed() -> NSCIImageRep {
    let filter = CIFilter.sepiaTone()
    filter.inputImage = photo
    filter.intensity = strength
    return NSCIImageRep(ciImage: filter.outputImage!)
  }

  func named() -> NSCIImageRep? {
    guard let filter = CIFilter(name: "CIPixellate") else { return nil }
    filter.setValue(photo, forKey: kCIInputImageKey)
    filter.setValue(6, forKey: "inputScale")
    filter.setValue(CIVector(x: 10, y: 4), forKey: kCIInputCenterKey)
    guard let output = filter.outputImage else { return nil }
    return NSCIImageRep(ciImage: output)
  }

  func parameters() -> NSCIImageRep? {
    let filter = CIFilter(name: "CIVignette", parameters: [kCIInputImageKey: photo, "inputIntensity": 1.5])
    if let output = filter?.outputImage {
      return NSCIImageRep(ciImage: output)
    }
    return nil
  }

  func code() -> NSCIImageRep {
    let filter = CIFilter.qrCodeGenerator()
    filter.message = Data("dui".utf8)
    filter.correctionLevel = "Q"
    let large = filter.outputImage!.transformed(by: CGAffineTransform(scaleX: 4, y: 4))
    return NSCIImageRep(ciImage: large)
  }

  func steps() -> NSCIImageRep {
    let soft = photo.clampedToExtent().applyingGaussianBlur(sigma: 2).cropped(to: photo.extent)
    let tint = CIImage(color: CIColor(red: 1, green: 0.5, blue: 0, alpha: 0.4)).cropped(to: CGRect(x: 8, y: 6, width: 20, height: 12))
    return NSCIImageRep(ciImage: tint.composited(over: soft))
  }

  func applied() -> NSCIImageRep {
    NSCIImageRep(ciImage: photo.applyingFilter("CIColorControls", parameters: [kCIInputSaturationKey: 0.2, "inputBrightness": 0.1]).applyingFilter("CIColorInvert"))
  }

  func moved() -> NSCIImageRep {
    let turn = CGAffineTransform(rotationAngle: 0.3).scaledBy(x: 1.5, y: 1.25).concatenating(CGAffineTransform(translationX: 3, y: -4))
    let edge = photo.clamped(to: CGRect(x: 4, y: 4, width: 30, height: 20)).samplingNearest()
    return NSCIImageRep(ciImage: edge.transformed(by: turn).cropped(to: CGRect(x: 0.5, y: 0, width: 50.2, height: 40)))
  }

  func masked() -> NSCIImageRep? {
    guard let filter = CIFilter(name: "CIBlendWithMask"), let stripes = CIFilter(name: "CIStripesGenerator") else { return nil }
    stripes.setValue(CIColor.white, forKey: "inputColor0")
    stripes.setValue(CIColor.black, forKey: "inputColor1")
    stripes.setValue(NSNumber(value: 5.0), forKey: "inputWidth")
    filter.setValue(photo, forKey: kCIInputImageKey)
    filter.setValue(stripes.outputImage, forKey: kCIInputMaskImageKey)
    guard let image = filter.outputImage else { return nil }
    return NSCIImageRep(ciImage: image)
  }

  func bars() -> NSCIImageRep? {
    let filter = CIFilter(name: "CICode128BarcodeGenerator")
    filter?.setValue("dui 0.2".data(using: .utf8), forKey: "inputMessage")
    guard let image = filter?.outputImage else { return nil }
    return NSCIImageRep(ciImage: image)
  }

  func plain() -> NSCIImageRep { NSCIImageRep(ciImage: photo) }

  func state() -> NSCIImageRep {
    NSCIImageRep(ciImage: photo.applyingGaussianBlur(sigma: blur))
  }

  func passedOn() -> NSCIImageRep {
    let filter = CIFilter.sepiaTone()
    filter.inputImage = photo
    adjust(filter)
    return NSCIImageRep(ciImage: filter.outputImage!)
  }

  func adjust(_ filter: CIFilter) { filter.setValue(blur, forKey: "inputIntensity") }
}
