// The effects of symbols as modifiers of SwiftUI, which start by a switch or by a new value.
import SwiftUI
import Symbols

@Observable final class SymbolState {
  var isActive = false
  var count = 0
}

private struct Lasting<Effect: IndefiniteSymbolEffect & SymbolEffect>: View {
  let state: SymbolState
  let (name, points): (String, Double)
  let effect: Effect
  let options: SymbolEffectOptions
  var body: some View {
    Image(systemName: name).font(.system(size: points)).foregroundStyle(.black).symbolEffect(effect, options: options, isActive: state.isActive)
  }
}

private struct Discrete<Effect: DiscreteSymbolEffect & SymbolEffect>: View {
  let state: SymbolState
  let (name, points): (String, Double)
  let effect: Effect
  let options: SymbolEffectOptions
  var body: some View {
    Image(systemName: name).font(.system(size: points)).foregroundStyle(.black).symbolEffect(effect, options: options, value: state.count)
  }
}

/// A view that shows the symbol, and starts the effect as `state` changes.
@MainActor
func symbolView(_ name: String, _ points: Double, _ effect: some IndefiniteSymbolEffect & SymbolEffect, _ options: SymbolEffectOptions, _ state: SymbolState) -> AnyView {
  AnyView(Lasting(state: state, name: name, points: points, effect: effect, options: options))
}

@MainActor
func symbolView(_ name: String, _ points: Double, counting effect: some DiscreteSymbolEffect & SymbolEffect, _ options: SymbolEffectOptions, _ state: SymbolState) -> AnyView {
  AnyView(Discrete(state: state, name: name, points: points, effect: effect, options: options))
}
