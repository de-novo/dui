// Runs the shaders of a SwiftUI app on a picture and writes the picture they give. It loads
// no code of the app but the shader library, shows no window and reads no other file.
//
//   shader-host RUN.json LIBRARY.metallib OUT.png     (shader-run.mjs calls it)
//
// SwiftUI runs a shader on each thing the content paints and puts the results over each other,
// so the content is one picture for each of them. A view that is composited first
// (`compositingGroup`, `drawingGroup`) is one picture.
//
// Exit codes: 0 done, 2 the run is refused with a reason on standard error, 3 too much memory.
import AppKit
import Metal
import SwiftUI

struct Argument: Decodable {
  let kind: String
  let values: [Double]?
  let color: String?
  let colors: [String]?
  let path: String?
}

struct Program: Decodable {
  let effect: String
  let function: String
  let arguments: [Argument]?
  let maxSampleOffset: [Double]?
  let dithersColor: Bool?
}

struct Run: Decodable {
  let programs: [Program]
  let content: [String]
  let width, height, scale: Double
  let memoryLimit: UInt64
}

struct Refusal: Error { let reason: String }

func refuse(_ reason: String) -> Never {
  FileHandle.standardError.write(Data(reason.utf8))
  exit(2)
}

/// Ends the process when it holds more memory than the run may use.
func watchMemory(_ limit: UInt64) {
  Thread.detachNewThread {
    while true {
      var info = task_vm_info_data_t()
      var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<natural_t>.size)
      let result = withUnsafeMutablePointer(to: &info) {
        $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
          task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count)
        }
      }
      if result == KERN_SUCCESS && info.phys_footprint > limit { exit(3) }
      usleep(20_000)
    }
  }
}

func color(_ text: String) throws -> Color {
  guard text.count == 9, let value = UInt32(text.dropFirst(), radix: 16) else {
    throw Refusal(reason: "the color \(text) is not #rrggbbaa")
  }
  let part = { (shift: UInt32) in Double((value >> shift) & 255) / 255 }
  return Color(.sRGB, red: part(24), green: part(16), blue: part(8), opacity: part(0))
}

func picture(_ path: String) throws -> CGImage {
  guard let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
    let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
  else { throw Refusal(reason: "a picture given to the shader could not be read") }
  return image
}

func argument(_ given: Argument) throws -> Shader.Argument {
  let v = given.values ?? []
  switch (given.kind, v.count) {
  case ("float", 1): return .float(v[0])
  case ("float", 2): return .float2(v[0], v[1])
  case ("float", 3): return .float3(v[0], v[1], v[2])
  case ("float", 4): return .float4(v[0], v[1], v[2], v[3])
  case ("floatArray", _): return .floatArray(v.map(Float.init))
  case ("color", _): return .color(try color(given.color ?? ""))
  case ("colorArray", _): return .colorArray(try (given.colors ?? []).map(color))
  case ("boundingRect", _): return .boundingRect
  case ("image", _): return .image(Image(decorative: try picture(given.path ?? ""), scale: 1))
  case ("data", _): return .data(try Data(contentsOf: URL(fileURLWithPath: given.path ?? "")))
  default: throw Refusal(reason: "the shader argument \(given.kind) is not known")
  }
}

@MainActor func effect(_ program: Program, _ shader: Shader, on view: AnyView) throws -> AnyView {
  let offset = program.maxSampleOffset ?? [0, 0]
  let reach = CGSize(width: offset[0], height: offset[1])
  switch program.effect {
  case "color": return AnyView(view.colorEffect(shader))
  case "distortion": return AnyView(view.distortionEffect(shader, maxSampleOffset: reach))
  case "layer": return AnyView(view.layerEffect(shader, maxSampleOffset: reach))
  case "paint": return AnyView(Rectangle().fill(shader))
  default: throw Refusal(reason: "the shader effect \(program.effect) is not known")
  }
}

func usage(_ effect: String) -> Shader.UsageType {
  switch effect {
  case "color": .colorEffect
  case "distortion": .distortionEffect
  case "layer": .layerEffect
  default: .shapeStyle
  }
}

@MainActor func render(_ run: Run, library path: String) async throws -> CGContext {
  let url = URL(fileURLWithPath: path)
  let names = try MTLCreateSystemDefaultDevice()?.makeLibrary(URL: url).functionNames ?? []
  let library = ShaderLibrary(url: url)
  let content = try run.content.map(picture)
  var view = AnyView(
    ZStack {
      ForEach(content.indices, id: \.self) { Image(decorative: content[$0], scale: run.scale).resizable() }
    }
    .frame(width: run.width, height: run.height))
  var reach = CGSize.zero
  for program in run.programs {
    guard names.contains(program.function) else {
      throw Refusal(reason: "the shader library has no function \(program.function)")
    }
    var shader = Shader(
      function: ShaderFunction(library: library, name: program.function),
      arguments: try (program.arguments ?? []).map(argument))
    shader.dithersColor = program.dithersColor ?? false
    // SwiftUI draws the content without a shader that does not compile, so this has to say it.
    do { try await shader.compile(as: usage(program.effect)) } catch {
      throw Refusal(reason: "the shader \(program.function) does not compile: \(error)")
    }
    view = AnyView(try effect(program, shader, on: view).frame(width: run.width, height: run.height))
    let offset = program.maxSampleOffset ?? [0, 0]
    reach.width += offset[0].rounded(.up)
    reach.height += offset[1].rounded(.up)
  }
  let whole = view.padding(.horizontal, reach.width).padding(.vertical, reach.height)
  let context = try drawn(whole, run.scale)
  guard complete(context, over: try drawn(whole.background(Color.white), run.scale)) else {
    throw Refusal(reason: "the system stopped the shader before its picture was complete")
  }
  return context
}

/// The view as sRGB pixels.
@MainActor func drawn(_ view: some View, _ scale: Double) throws -> CGContext {
  let renderer = ImageRenderer(content: view)
  renderer.scale = scale
  guard let image = renderer.cgImage else { throw Refusal(reason: "SwiftUI drew no picture") }
  guard let space = CGColorSpace(name: CGColorSpace.sRGB),
    let context = CGContext(
      data: nil, width: image.width, height: image.height, bitsPerComponent: 8,
      bytesPerRow: image.width * 4, space: space,
      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
  else { throw Refusal(reason: "the picture is too large") }
  context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
  return context
}

/// Whether the picture is whole. The GPU gives up a shader that runs too long, and SwiftUI then
/// returns the parts that were done without a word. Drawn over white, each pixel is opaque and
/// is the one of the picture over white, unless its part is missing.
func complete(_ picture: CGContext, over white: CGContext) -> Bool {
  guard let a = picture.data, let b = white.data, picture.height == white.height,
    picture.bytesPerRow == white.bytesPerRow
  else { return false }
  let count = picture.bytesPerRow * picture.height
  let (one, other) = (a.assumingMemoryBound(to: UInt8.self), b.assumingMemoryBound(to: UInt8.self))
  return stride(from: 0, to: count, by: 4).allSatisfy { at in
    let clear = 255 - Int(one[at + 3])
    return other[at + 3] == 255
      && (0..<3).allSatisfy { abs(Int(one[at + $0]) + clear - Int(other[at + $0])) <= 3 }
  }
}

func write(_ picture: CGContext, to path: String) throws {
  guard let pixels = picture.makeImage(),
    let png = NSBitmapImageRep(cgImage: pixels).representation(using: .png, properties: [:])
  else { throw Refusal(reason: "the picture could not be written") }
  try png.write(to: URL(fileURLWithPath: path))
}

@main struct Host {
  @MainActor static func main() async {
    let paths = CommandLine.arguments.dropFirst().map { $0 }
    guard paths.count == 3 else { refuse("shader-host RUN.json LIBRARY OUT") }
    do {
      let run = try JSONDecoder().decode(Run.self, from: Data(contentsOf: URL(fileURLWithPath: paths[0])))
      watchMemory(run.memoryLimit)
      try write(await render(run, library: paths[1]), to: paths[2])
      exit(0)
    } catch let refusal as Refusal { refuse(refusal.reason) } catch { refuse("\(error)") }
  }
}
