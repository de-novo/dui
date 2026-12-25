// The size of the window, the screen and the pixel ratio for everything the DOM engine computes from
// them: lengths such as `vw` and `dvh`, media queries, `resolution` and the width of thin borders.
// The engine has one record for all its windows, with fixed numbers. Here it answers for the
// window that asks. This module must load before the engine itself. It knows no page: the size of
// the page's window is given once with `setWindowSize`, before the document exists, so that a
// worker can load the engine before it is given its page.
import { freeze } from "./unfrozen.mts";
import engineEnvironment from "./engine-environment.mts";
import engineScreen from "./engine-screen.mts";

Object.freeze = freeze;
if (Object.isFrozen(engineEnvironment))
  throw new Error("the DOM engine was loaded before the facts about its window");

/** A size may be worked out only when a style depends on it. */
export type WindowSize = { readonly width: number; readonly height: number };

type Screen = {
  readonly width: number;
  readonly height: number;
  readonly availWidth: number;
  readonly availHeight: number;
  readonly colorDepth: number;
  readonly pixelDepth: number;
};
const screenFields = [
  "width",
  "height",
  "availWidth",
  "availHeight",
  "colorDepth",
  "pixelDepth",
] as const satisfies readonly (keyof Screen)[];

let mainWindow: WindowSize | undefined;
let mainScreen: Screen | undefined;
let asking: WindowSize | undefined;

function given<Value>(value: Value | undefined): Value {
  if (value === undefined) throw new Error("the size of the page's window is not given yet");
  return value;
}

Object.defineProperties(engineEnvironment, {
  innerWidth: { get: () => given(asking).width },
  innerHeight: { get: () => given(asking).height },
  screen: { get: () => given(mainScreen) },
});
freeze(engineEnvironment);
// The engine's screen copied the numbers it found when it loaded, before any page; it reads the
// page's screen instead.
Object.defineProperties(
  engineScreen,
  Object.fromEntries(
    screenFields.map((field) => [field, { get: () => given(mainScreen)[field] }]),
  ),
);

/** The size of the page's window, given once before the document exists. */
export function setWindowSize(width: number, height: number): void {
  if (mainWindow !== undefined) throw new Error("the size of the page's window is given once");
  mainWindow = freeze({ width, height });
  mainScreen = freeze({
    width,
    height,
    availWidth: width,
    availHeight: height,
    colorDepth: 24,
    pixelDepth: 24,
  });
  asking = mainWindow;
}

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
