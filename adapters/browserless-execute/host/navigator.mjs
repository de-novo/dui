// Declared navigator facts.
import { state } from './artifacts.mjs';
import { installSystem } from './operating-system.mts';
import { window } from './sandbox.mjs';

export function installNavigatorState() {
  if (state.environment?.system) installSystem(window.navigator, state.environment.system);
  if (typeof state.environment?.navigatorOnLine === "boolean") {
    Object.defineProperty(window.navigator, "onLine", { value: state.environment.navigatorOnLine, configurable: true });
  }
  if (state.environment?.language) {
    Object.defineProperty(window.navigator, 'language', { value: state.environment.language, configurable: true });
    Object.defineProperty(window.navigator, 'languages', { value: [state.environment.language], configurable: true });
  }
}
