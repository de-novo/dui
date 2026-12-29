import { project } from "../../../adapters/native-map/rust.mts";
import phone from "../../../rules/controls/measured/uikit-phone.v1.json" with { type: "json" };
import { colors } from "./given.mts";

// The SDK audit reads the original groups before phone differences are applied.
export const { cases, texts, stacks } = project("value_inputs", colors, phone.system, null);
export const popovers = project("case_popovers", colors.BLUE);
