// Keep all calls in one module instance so Rust can observe the fixture cache.
import { controlStyle, el, type Style } from "./picture-sets/kit.js";

type Request = {
  first: Parameters<typeof controlStyle>;
  change: Style;
  lookups: Parameters<typeof controlStyle>[];
  element: Parameters<typeof el>;
  invalid: Parameters<typeof el>;
};

const { first, change, lookups, element, invalid }: Request = JSON.parse(process.argv[2]);
Object.assign(controlStyle(...first), change);
const styles = lookups.map((args) => controlStyle(...args));
const node = el(...element);
let error: string | undefined;
try {
  el(...invalid);
} catch (cause) {
  if (!(cause instanceof Error)) throw cause;
  error = cause.message;
}
process.stdout.write(JSON.stringify([styles, node, error]));
