// Runs the filters of an app's Core Image recipe and writes the picture that AppKit draws for an
// `NSCIImageRep` of the last one. It loads no code of the app, shows no window and reads no other
// file than the pictures of the recipe.
//
//   core-image-host RUN.json OUT.png     (core-image-run.mjs calls it)
//
// AppKit draws a representation at one pixel for each unit of the recipe and scales that picture
// like any other. The picture has the size of the image's extent, rounded out. It starts where the
// extent starts, but an `NSImage` drawn with `draw(in:)` takes it from the origin of the recipe's
// space (`fromOrigin`), wherever the extent is (measured, core-image-proof.mjs).
import AppKit
import CoreImage

final class Input: Decodable {
  let kind: String
  let values: [Double]?
  let text: String?
  let path: String?
  let program: Int?
  let of: Input?
}

struct Program: Decodable {
  let function: String
  let inputs: [String: Input]
}

struct Run: Decodable {
  let programs: [Program]
  let fromOrigin: Bool
  let memoryLimit: UInt64
}

/// The pixels of a picture that the host still draws.
let mostPixels = 1 << 26

struct Recipe {
  var results: [CIImage] = []

  func image(_ input: Input) throws -> CIImage {
    switch input.kind {
    case "result":
      guard let at = input.program, results.indices.contains(at) else {
        throw Refusal(reason: "a filter reads the result of one that has not run")
      }
      return results[at]
    case "image":
      guard let image = CIImage(contentsOf: URL(fileURLWithPath: input.path ?? "")) else {
        throw Refusal(reason: "a picture given to the filter could not be read")
      }
      return image
    default: throw Refusal(reason: "the input \(input.kind) is not a picture")
    }
  }

  func numbers(_ input: Input) throws -> [CGFloat] {
    if input.kind == "extent", let of = input.of {
      let extent = try image(of).extent
      return [extent.minX, extent.minY, extent.width, extent.height]
    }
    guard let values = input.values else { throw Refusal(reason: "the input \(input.kind) is not a number") }
    return values.map { CGFloat($0) }
  }

  /// The object that Core Image takes for an input of the class it declares.
  func object(_ input: Input, as kind: String) throws -> Any {
    switch kind {
    case "CIImage": return try image(input)
    case "NSString":
      if let text = input.text { return text }
    case "NSData":
      if let path = input.path { return try Data(contentsOf: URL(fileURLWithPath: path)) }
    case "NSNumber":
      let all = try numbers(input)
      if all.count == 1 { return NSNumber(value: Double(all[0])) }
    case "CIVector":
      let all = try numbers(input)
      return CIVector(values: all, count: all.count)
    case "CIColor":
      let all = try numbers(input)
      if all.count == 4 { return CIColor(red: all[0], green: all[1], blue: all[2], alpha: all[3]) }
    case "NSAffineTransform":
      let m = try numbers(input)
      if m.count == 6 {
        let transform = NSAffineTransform()
        transform.transformStruct = .init(m11: m[0], m12: m[1], m21: m[2], m22: m[3], tX: m[4], tY: m[5])
        return transform
      }
    default: break
    }
    throw Refusal(reason: "a filter cannot take the input \(input.kind) as \(kind)")
  }

  mutating func run(_ program: Program) throws {
    guard let filter = CIFilter(name: program.function) else {
      throw Refusal(reason: "the system has no filter \(program.function)")
    }
    for (key, input) in program.inputs {
      guard let about = filter.attributes[key] as? [String: Any], let kind = about[kCIAttributeClass] as? String else {
        throw Refusal(reason: "the filter \(program.function) has no input \(key)")
      }
      filter.setValue(try object(input, as: kind), forKey: key)
    }
    guard let output = filter.outputImage else {
      throw Refusal(reason: "the filter \(program.function) gives no picture for its inputs")
    }
    results.append(output)
  }
}

func render(_ run: Run) throws -> CGContext {
  var recipe = Recipe()
  for program in run.programs { try recipe.run(program) }
  guard let image = recipe.results.last, !image.extent.isEmpty else {
    throw Refusal(reason: "the picture of the filters is empty")
  }
  guard !image.extent.isInfinite else { throw Refusal(reason: "the picture of the filters has no end") }
  let extent = image.extent.integral
  let size = extent.size
  guard size.width * size.height <= CGFloat(mostPixels) else { throw Refusal(reason: "the picture is too large") }
  let area = CGRect(origin: .zero, size: size)
  guard let space = CGColorSpace(name: CGColorSpace.sRGB),
    let context = CGContext(
      data: nil, width: Int(size.width), height: Int(size.height), bitsPerComponent: 8, bytesPerRow: 0,
      space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue),
    let picture = CIContext().createCGImage(image, from: run.fromOrigin ? area : extent, format: .RGBA8, colorSpace: space)
  else { throw Refusal(reason: "Core Image drew no picture") }
  context.draw(picture, in: area)
  return context
}

@main struct Host {
  static func main() {
    let paths = CommandLine.arguments.dropFirst().map { $0 }
    guard paths.count == 2 else { refuse("core-image-host RUN.json OUT") }
    do {
      let run = try JSONDecoder().decode(Run.self, from: Data(contentsOf: URL(fileURLWithPath: paths[0])))
      watchMemory(run.memoryLimit)
      try write(render(run), to: paths[1])
    } catch let refusal as Refusal { refuse(refusal.reason) } catch { refuse("\(error)") }
  }
}
