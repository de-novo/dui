// The look of Jetpack Compose's Material 3 as controls.test.mjs reads it. Rust builds the table:
// `node adapters/native-map/look-colors.mts compose` compares it with the recorded one.
import { androidLook } from "../../adapters/native-map/rust.mts";

export const table = (measured, base) => androidLook("table", "compose", measured, base);
