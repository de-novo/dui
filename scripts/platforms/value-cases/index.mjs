// Every case of the hosts for single values, by host.
import { appkit } from "./appkit.mjs";
import { constraints } from "./constraints.mjs";
import { controls } from "./controls.mjs";
import { images } from "./images.mjs";
import { layers } from "./layers.mjs";
import { iphone } from "./iphone.mjs";
import { stacks } from "./stacks.mjs";
import { symbols } from "./symbols.mjs";
import { texts } from "./texts.mjs";

const uikit = { ...layers, ...texts, ...symbols, ...stacks, ...constraints, ...images, ...controls };
export const cases = { uikit, appkit, iphone: iphone(uikit) };
