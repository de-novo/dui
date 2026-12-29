// uikit-phone-limits.test.mjs reads these names. The rules are Rust:
// crates/dui-native-map/examples/look/limits.rs.
import { shapedByPhone } from "../../../target/look-tools/look-facts.cjs";
export { limitOfMac } from "../../../target/look-tools/look-facts.cjs";

export const SHAPED_BY_PHONE = shapedByPhone();
