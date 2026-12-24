// @ts-expect-error jsdom ships no types for its own modules.
import engineEnvironment from "jsdom/lib/jsdom/living/window/environment.js";

export default engineEnvironment as object;
