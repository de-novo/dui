// Every way in which scripts/platforms/shader-calls.mjs knows a SwiftUI shader. `calls.json` is
// the typed tree of this file as the Swift compiler writes it (shader-proof.mjs --write).
import SwiftUI

let depth: Float = 3

struct Looks: View {
  @State var phase = 0.5
  let points: [Float] = [1, -2.5, 3]
  static let gap: CGFloat = 4
  var url: URL
  var data: Data
  var glow: Shader { ShaderLibrary.glow(.float(depth), .float2(8, Self.gap)) }

  var body: some View {
    var ramp = ShaderLibrary.ramp(.boundingRect)
    ramp.dithersColor = true
    let dots = ShaderLibrary.bundle(.main).stamp(.boundingRect, .image(Image("dots")))
    return VStack {
      Text("a").colorEffect(ramp)
      Text("b").foregroundStyle(dots)
      Text("c")
        .colorEffect(glow)
        .distortionEffect(
          ShaderLibrary.default.wave(.float(phase), .float2(CGPoint(x: 6, y: 14))),
          maxSampleOffset: CGSize(width: 6, height: 0))
        .layerEffect(ShaderLibrary.blur(), maxSampleOffset: .zero, isEnabled: false)
      Circle().fill(
        Shader(
          function: ShaderFunction(library: ShaderLibrary(url: url), name: "all"),
          arguments: [
            .floatArray(points), .float2(CGSize(width: 3, height: 5)), .float2(CGVector(dx: 5, dy: 6)),
            .float3(1, 2, 3), .float4(1, 2, 3, 4), .colorArray([.red, Color(white: 0.5)]),
            .color(.red.opacity(0.5)),
          ]))
      Text("d").colorEffect(
        Shader(function: ShaderFunction(library: ShaderLibrary(data: data), name: "raw"), arguments: [.data(data)]))
      Text("e").visualEffect { content, proxy in
        content.colorEffect(ShaderLibrary.wide(.float(proxy.size.width)))
      }
      Canvas { context, _ in
        context.addFilter(.colorShader(ShaderLibrary.ramp(.boundingRect)))
        context.addFilter(.distortionShader(ShaderLibrary.wave(.float(0.25)), maxSampleOffset: CGSize(width: 6, height: 0)))
        context.addFilter(.layerShader(ShaderLibrary.blur(), maxSampleOffset: .zero))
        context.fill(Path(), with: .shader(ShaderLibrary.checks(.float(7)), bounds: CGRect(x: 1, y: 2, width: 3, height: 4)))
        context.stroke(Path(), with: .shader(ShaderLibrary.checks(.float(7))))
      }
    }
    .task { try? await ramp.compile(as: .shapeStyle) }
  }

  func changing(_ given: Shader, _ on: Bool) -> some View {
    var shader = ShaderLibrary.first()
    if on { shader = ShaderLibrary.second() }
    return VStack {
      Text("f").colorEffect(shader)
      Text("g").colorEffect(given)
      own(ShaderLibrary.third())
    }
  }

  func own(_ shader: Shader) -> some View { Text("h") }
}
