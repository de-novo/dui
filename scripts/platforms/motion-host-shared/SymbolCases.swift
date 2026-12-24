// The effect that a fact names, as the call of UIKit or AppKit that starts it.
import SwiftUI
import Symbols

private typealias Lasting = IndefiniteSymbolEffect & SymbolEffect

private func made<Effect>(_ effect: Effect, _ words: [String], _ next: [String: (Effect) -> Effect]) -> Effect {
  words.reduce(effect) { next[$1]!($0) }
}

/// An effect as one that lasts and, where it also runs once for each new value, as such a one.
private struct Made {
  let lasting: any Lasting
  var counted: (any DiscreteSymbolEffect & SymbolEffect)?
}

private func both<Effect: Lasting & DiscreteSymbolEffect>(_ effect: Effect) -> Made { Made(lasting: effect, counted: effect) }

private func effect(_ type: String, _ words: [String], angle: Double?) throws -> Made {
  switch type {
  case "bounce": return both(made(BounceSymbolEffect.bounce, words, ["up": \.up, "down": \.down, "byLayer": \.byLayer, "wholeSymbol": \.wholeSymbol]))
  case "scale": return Made(lasting: made(ScaleSymbolEffect.scale, words, ["up": \.up, "down": \.down, "byLayer": \.byLayer, "wholeSymbol": \.wholeSymbol]))
  case "appear": return Made(lasting: made(AppearSymbolEffect.appear, words, ["up": \.up, "down": \.down, "byLayer": \.byLayer, "wholeSymbol": \.wholeSymbol]))
  case "disappear": return Made(lasting: made(DisappearSymbolEffect.disappear, words, ["up": \.up, "down": \.down, "byLayer": \.byLayer, "wholeSymbol": \.wholeSymbol]))
  case "pulse": return both(made(PulseSymbolEffect.pulse, words, ["byLayer": \.byLayer, "wholeSymbol": \.wholeSymbol]))
  case "breathe": return both(made(BreatheSymbolEffect.breathe, words, ["pulse": \.pulse, "plain": \.plain, "byLayer": \.byLayer, "wholeSymbol": \.wholeSymbol]))
  case "rotate":
    return both(made(RotateSymbolEffect.rotate, words, ["clockwise": \.clockwise, "counterClockwise": \.counterClockwise, "byLayer": \.byLayer, "wholeSymbol": \.wholeSymbol]))
  case "wiggle":
    return both(made(
      WiggleSymbolEffect.wiggle, words,
      [
        "clockwise": \.clockwise, "counterClockwise": \.counterClockwise, "left": \.left, "right": \.right, "up": \.up, "down": \.down,
        "forward": \.forward, "backward": \.backward, "byLayer": \.byLayer, "wholeSymbol": \.wholeSymbol, "custom": { $0.custom(angle: angle!) },
      ]))
  case "variableColor":
    return both(made(
      VariableColorSymbolEffect.variableColor, words,
      [
        "cumulative": \.cumulative, "iterative": \.iterative, "reversing": \.reversing, "nonReversing": \.nonReversing,
        "hideInactiveLayers": \.hideInactiveLayers, "dimInactiveLayers": \.dimInactiveLayers,
      ]))
  default: throw HostError("no such effect: \(type)")
  }
}

private func effectOptions(_ given: Facts) -> SymbolEffectOptions {
  var options = SymbolEffectOptions.default
  let delay = given["delay"] as? Double
  switch given["repeat"] {
  case let count as Int: options = options.repeat(.periodic(count, delay: delay))
  case "none" as String: options = options.nonRepeating
  case "continuous" as String: options = options.repeat(.continuous)
  case "periodic" as String: options = options.repeat(.periodic(nil, delay: delay))
  default: break
  }
  return (given["speed"] as? Double).map(options.speed) ?? options
}

private func add(_ effect: some Lasting, _ options: SymbolEffectOptions, _ view: PlatformImageView) {
  view.addSymbolEffect(effect, options: options)
}

private func remove(_ effect: some Lasting, _ view: PlatformImageView) {
  view.removeSymbolEffect(ofType: effect)
}

struct SymbolCase {
  private let type: String
  private let words: [String]
  private let fact: Facts

  init(_ fact: Facts) {
    let call = fact["effect"] as? Facts
    let name = (call?["type"] ?? fact["effect"]) as! String
    var words = name.split(separator: ".").map(String.init)
    type = words.removeFirst()
    self.words = words
    self.fact = fact
  }

  /// The new symbol of a replacement is the one to look at.
  var isEntering: Bool { type == "replace" && fact["phase"] as? String == "enter" }

  /// What the symbol shows before the effect starts.
  var before: ((PlatformImageView) -> Void)? {
    if type == "appear" { return { $0.addSymbolEffect(.disappear) } }
    guard fact["removed"] != nil, let lasting = try? effect(type, words, angle: nil).lasting else { return nil }
    return { add(lasting, .default, $0) }
  }

  private var options: SymbolEffectOptions { effectOptions(fact["options"] as? Facts ?? [:]) }
  private var angle: Double? { (fact["effect"] as? Facts).flatMap { $0["arguments"] as? Facts }?["angle"] as? Double }

  /// The symbol as a view of SwiftUI, whose effect starts as `state` becomes active or counts on.
  @MainActor
  func view(_ name: String, _ points: Double, _ state: SymbolState, counts: Bool) throws -> AnyView {
    let effect = try effect(type, words, angle: angle)
    guard counts else { return symbolView(name, points, effect.lasting, options, state) }
    guard let counted = effect.counted else { throw HostError("\(type) does not start by a value") }
    return symbolView(name, points, counting: counted, options, state)
  }

  func start(_ view: PlatformImageView, new image: PlatformImage) throws {
    if type == "replace" {
      let effect = made(
        ReplaceSymbolEffect.replace, words,
        ["downUp": \.downUp, "upUp": \.upUp, "offUp": \.offUp, "byLayer": \.byLayer, "wholeSymbol": \.wholeSymbol])
      view.setSymbolImage(image, contentTransition: effect, options: options)
      return
    }
    let lasting = try effect(type, words, angle: angle).lasting
    if fact["removed"] != nil { remove(lasting, view) } else { add(lasting, options, view) }
  }
}
