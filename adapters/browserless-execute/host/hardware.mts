// The facts about the machine an application can read.
import NavigatorImpl from "jsdom/lib/jsdom/living/navigator/Navigator-impl.js";
import { hardwareConcurrency } from "../determinism.mts";

// jsdom answers with the processors of this machine. Every window reads the one implementation.
export function fixHardware() {
  Object.defineProperty(NavigatorImpl.implementation.prototype, "hardwareConcurrency", {
    get: () => hardwareConcurrency,
  });
}
