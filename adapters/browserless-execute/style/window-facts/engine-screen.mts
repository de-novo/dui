// @ts-expect-error jsdom ships no types for its own modules.
import screenModule from "jsdom/lib/jsdom/living/window/Screen-impl.js";

/**
 * The prototype of the engine's screen. The engine copies the numbers of its screen onto it when
 * it loads; `environment.mts` replaces the copies with readers of the page's screen.
 */
export default (screenModule as { implementation: { prototype: object } }).implementation
  .prototype;
