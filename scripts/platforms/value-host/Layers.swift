// Sets the inputs of Core Animation layers.
import UIKit

private func on<Layer: CALayer>(_ type: Layer.Type, _ set: @escaping (Layer, Given) throws -> Void) -> Setter {
  { object, value in
    guard let layer = object as? Layer else { throw HostError("\(object) is no \(type)") }
    try set(layer, Given(value))
  }
}

private let edges: [String: CAEdgeAntialiasingMask] = [
  "layerLeftEdge": .layerLeftEdge, "layerRightEdge": .layerRightEdge,
  "layerTopEdge": .layerTopEdge, "layerBottomEdge": .layerBottomEdge,
]
private let filters: [String: CALayerContentsFilter] = ["linear": .linear, "nearest": .nearest, "trilinear": .trilinear]

func filter(_ name: String) throws -> CALayerContentsFilter {
  guard let filter = filters[name] else { throw HostError("no filter \(name)") }
  return filter
}

let layerSetters: [String: Setter] = [
  "QuartzCore.CALayer.frame": on(CALayer.self) { $0.frame = try $1.rect() },
  "QuartzCore.CALayer.backgroundColor": on(CALayer.self) { $0.backgroundColor = try $1.color().cgColor },
  "QuartzCore.CALayer.shadowColor": on(CALayer.self) { $0.shadowColor = try $1.color().cgColor },
  "QuartzCore.CALayer.shadowOpacity": on(CALayer.self) { $0.shadowOpacity = Float(try $1.number()) },
  "QuartzCore.CALayer.shadowRadius": on(CALayer.self) { $0.shadowRadius = try $1.number() },
  "QuartzCore.CALayer.shadowOffset": on(CALayer.self) { $0.shadowOffset = try $1.size() },
  "QuartzCore.CALayer.shadowPath": on(CALayer.self) { $0.shadowPath = try $1.path().cgPath },
  "QuartzCore.CALayer.allowsEdgeAntialiasing": on(CALayer.self) { $0.allowsEdgeAntialiasing = try $1.number() != 0 },
  "QuartzCore.CALayer.edgeAntialiasingMask": on(CALayer.self) { layer, sides in
    layer.edgeAntialiasingMask = try sides.list().reduce(into: []) { mask, side in
      guard let edge = edges[try Given(side).text()] else { throw HostError("no edge \(side)") }
      mask.insert(edge)
    }
  },
  "QuartzCore.CALayer.minificationFilter": on(CALayer.self) { $0.minificationFilter = try filter(try $1.text()) },
  "QuartzCore.CALayer.minificationFilterBias": on(CALayer.self) { $0.minificationFilterBias = Float(try $1.number()) },
  "QuartzCore.CAReplicatorLayer.instanceCount": on(CAReplicatorLayer.self) { $0.instanceCount = Int(try $1.number()) },
  "QuartzCore.CAReplicatorLayer.instanceTransform": on(CAReplicatorLayer.self) { $0.instanceTransform = try $1.transform() },
  "QuartzCore.CAReplicatorLayer.instanceColor": on(CAReplicatorLayer.self) { $0.instanceColor = try $1.color().cgColor },
  "QuartzCore.CAReplicatorLayer.instanceRedOffset": on(CAReplicatorLayer.self) { $0.instanceRedOffset = Float(try $1.number()) },
  "QuartzCore.CAReplicatorLayer.instanceGreenOffset": on(CAReplicatorLayer.self) { $0.instanceGreenOffset = Float(try $1.number()) },
  "QuartzCore.CAReplicatorLayer.instanceBlueOffset": on(CAReplicatorLayer.self) { $0.instanceBlueOffset = Float(try $1.number()) },
  "QuartzCore.CAReplicatorLayer.instanceAlphaOffset": on(CAReplicatorLayer.self) { $0.instanceAlphaOffset = Float(try $1.number()) },
]
