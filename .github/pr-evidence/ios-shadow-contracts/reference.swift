// Geometry control only. macOS Core Animation, without an app, window or device.
import Foundation
import ImageIO
import Metal
import QuartzCore

typealias Record = [String: Any]

func point(_ value: Any?) -> CGFloat {
    let n = value as! Record
    precondition(n["unit"] as? String == "dp")
    return CGFloat(n["value"] as! Double)
}

func load(_ row: Record) -> CALayer {
    let layer = CALayer()
    for input in row["inputs"] as! [Record] {
        let v = input["value"]
        let args = v as? Record ?? [:]
        switch input["path"] as! String {
        case "QuartzCore.CALayer.frame":
            layer.frame = CGRect(x: point(args["x"]), y: point(args["y"]),
                                 width: point(args["width"]), height: point(args["height"]))
        case "QuartzCore.CALayer.backgroundColor":
            let rgba = (v as! [Double]).map { CGFloat($0 / 255.0) }
            layer.backgroundColor = CGColor(colorSpace: space, components: rgba)!
        case "QuartzCore.CALayer.shadowOpacity": layer.shadowOpacity = (v as! NSNumber).floatValue
        case "QuartzCore.CALayer.shadowRadius": layer.shadowRadius = CGFloat(v as! Double)
        case "QuartzCore.CALayer.shadowOffset":
            layer.shadowOffset = CGSize(width: point(args["width"]), height: point(args["height"]))
        case "QuartzCore.CALayer.shadowPath":
            if v is NSNull {
                layer.shadowPath = nil
                continue
            }
            let w = Int(layer.bounds.width), h = Int(layer.bounds.height)
            precondition(args["data"] as? String == "M0 0H\(w+12)L\(w/2) \(h+4)Z")
            let path = CGMutablePath()
            path.move(to: .zero)
            path.addLine(to: CGPoint(x: w+12, y: 0))
            path.addLine(to: CGPoint(x: w/2, y: h+4))
            path.closeSubpath()
            layer.shadowPath = path
        default: fatalError("unexpected reference input")
        }
    }
    return layer
}

let space = CGColorSpace(name: CGColorSpace.sRGB)!
let file = URL(fileURLWithPath: CommandLine.arguments[1])
let rows = try JSONSerialization.jsonObject(with: Data(contentsOf: file)) as! [Record]
let device = MTLCreateSystemDefaultDevice()!
let queue = device.makeCommandQueue()!
CATransaction.begin()
CATransaction.setDisableActions(true)
let page = load(rows[0])
let width = Int(page.bounds.width), height = Int(page.bounds.height)
var layers: [String: CALayer] = [:]
for row in rows {
    let id = row["id"] as! String
    guard id.hasPrefix("CALayer") else { continue }
    let layer = load(row)
    let parent = id.contains("child") ? layers["CALayer6"]! : page
    parent.addSublayer(layer)
    layers[id] = layer
}
precondition(layers.count == 9 && layers["CALayer4"]!.shadowPath == nil)
precondition(layers["CALayer0"]!.shadowOffset == CGSize(width: 0, height: -3))
precondition(layers["CALayer0"]!.shadowRadius == 3)
let desc = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: width,
                                                    height: height, mipmapped: false)
desc.usage = [.renderTarget, .shaderRead]
desc.storageMode = .shared
let target = device.makeTexture(descriptor: desc)!
let renderer = CARenderer(mtlTexture: target, options: [
    kCARendererColorSpace: space, kCARendererMetalCommandQueue: queue])
renderer.layer = page
renderer.bounds = page.bounds
CATransaction.commit()
CATransaction.flush()
renderer.beginFrame(atTime: CACurrentMediaTime(), timeStamp: nil)
renderer.addUpdate(page.bounds)
renderer.render()
renderer.endFrame()
let fence = queue.makeCommandBuffer()!
fence.commit()
fence.waitUntilCompleted()
precondition(fence.status == .completed)
var bytes = [UInt8](repeating: 0, count: width * height * 4)
target.getBytes(&bytes, bytesPerRow: width * 4, from: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0)
let data = Data(bytes)
let output = URL(fileURLWithPath: CommandLine.arguments[2])
try data.write(to: output.appendingPathExtension("rgba"))
let image = CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32,
                    bytesPerRow: width * 4, space: space,
                    bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
                    provider: CGDataProvider(data: data as CFData)!, decode: nil,
                    shouldInterpolate: false, intent: .defaultIntent)!
let png = CGImageDestinationCreateWithURL(output as CFURL, "public.png" as CFString, 1, nil)!
CGImageDestinationAddImage(png, image, nil)
precondition(CGImageDestinationFinalize(png))
