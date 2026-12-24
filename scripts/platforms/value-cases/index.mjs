// Every case of the hosts for single values, by host.
import { appkit } from "./appkit.mjs";
import { constraints } from "./constraints.mjs";
import { controls } from "./controls.mjs";
import { images } from "./images.mjs";
import { layers } from "./layers.mjs";
import { materials } from "./materials.mjs";
import { stacks } from "./stacks.mjs";
import { symbols } from "./symbols.mjs";
import { texts } from "./texts.mjs";

const uikit = { ...layers, ...texts, ...symbols, ...stacks, ...constraints, ...images, ...controls };
/// An iPhone draws every case of UIKit again, and the materials, which are its own.
export const cases = { uikit, appkit, iphone: { ...uikit, ...materials } };
