import { rules, putUnits } from "../worker-rules.mts";
// What `open` and `setRequestHeader` accept (Fetch §2.2.1 and §2.2.2).
import { window } from "../host/sandbox.mjs";

const { DOMException } = window;

/** The method of a request, in capitals when it is one of the common methods. */
export function checkedMethod(value: unknown): string {
  const method = String(value);
  putUnits(method);
  const code = rules.dui_xhr_method();
  if (code === 0) throw new DOMException(`"${method}" is no method`, "SyntaxError");
  if (code === 1) {
    throw new DOMException(`The method ${method.toUpperCase()} is not allowed.`, "SecurityError");
  }
  return code === 2 ? method.toUpperCase() : method;
}

/** Checks a header of the page. False when the browser sets that header itself and ignores the page. */
export function checkedHeader(name: unknown, value: unknown): boolean {
  const header = String(name);
  putUnits(header + String(value));
  const code = rules.dui_xhr_header(header.length);
  if (code === 0) {
    throw new DOMException(`The header "${header}" is not valid.`, "SyntaxError");
  }
  return code === 2;
}
