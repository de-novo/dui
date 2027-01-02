// A missing getter answers undefined until the receiver has its own value.
import { recordMissingBrowserApi } from "./sandbox.mjs";

export function missingGetter(name: string) {
  return function () {
    recordMissingBrowserApi(name);
    return undefined;
  };
}
