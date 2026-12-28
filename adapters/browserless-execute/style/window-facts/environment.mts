// The size of the window, the screen and the pixel ratio for everything the DOM engine computes from
// them: lengths such as `vw` and `dvh`, media queries, `resolution` and the width of thin borders.
// The engine has one record for all its windows, with fixed numbers. Here it answers for the
// window that asks. This module must load before the engine itself.
import { freeze } from "./unfrozen.mts";
import engineEnvironment from "./engine-environment.mts";
import { height, width } from "../../host/options.mjs";

Object.freeze = freeze;
if (Object.isFrozen(engineEnvironment))
  throw new Error("the DOM engine was loaded before the facts about its window");

/** A size may be worked out only when a style depends on it. */
export type WindowSize = { readonly width: number; readonly height: number };

let mainWindow: WindowSize = freeze({ width, height });
let asking = mainWindow;

// Only a checked resize in the selected replay changes the viewport.
// The emulated physical screen and each child frame keep their own dimensions.
export function resizeViewport(size: WindowSize) {
  if (asking !== mainWindow) throw new Error("cannot resize a nested calculation");
  mainWindow = freeze(size);
  asking = mainWindow;
}

export function viewportSize() {
  return mainWindow;
}

Object.defineProperties(engineEnvironment, {
  innerWidth: { get: () => asking.width },
  innerHeight: { get: () => asking.height },
  screen: {
    value: freeze({
      width,
      height,
      availWidth: width,
      availHeight: height,
      colorDepth: 24,
      pixelDepth: 24,
    }),
  },
});
freeze(engineEnvironment);

/** Runs `compute` with the size of the window that it is for. */
export function forWindow<Result>(size: WindowSize, compute: () => Result): Result {
  const before = asking;
  asking = size;
  try {
    return compute();
  } finally {
    asking = before;
  }
}
