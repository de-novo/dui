import { project } from "../../../adapters/native-map/rust.mts";
import phone from "../../../rules/controls/measured/uikit-phone.v1.json" with { type: "json" };
import { colors } from "./given.mts";
import { constraints } from "./constraints.mjs";
import { controls, BARS } from "./controls.mjs";
import { images } from "./images.mjs";
import { stacks } from "./stacks.mjs";
import { symbols } from "./symbols.mjs";
import { texts } from "./texts.mjs";

export const cases = project(
  "value_inputs",
  colors,
  [texts, symbols, stacks, constraints, images, controls],
  phone.system,
  BARS,
);
export const popovers = project("case_popovers", colors.BLUE);
