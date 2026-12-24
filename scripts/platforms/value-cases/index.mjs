// Every case of the hosts for single values, by host.
import { layers } from "./layers.mjs";
import { symbols } from "./symbols.mjs";
import { texts } from "./texts.mjs";

export const cases = { uikit: { ...layers, ...texts, ...symbols } };
