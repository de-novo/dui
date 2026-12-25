// What `open` and `setRequestHeader` accept (Fetch §2.2.1 and §2.2.2).
import { window } from "../host/sandbox.mjs";

const { DOMException } = window;

const TOKEN = /^[!#$%&'*+\-.^_`|~\dA-Za-z]+$/;
const NORMALIZED_METHODS = ["DELETE", "GET", "HEAD", "OPTIONS", "POST", "PUT"];
const FORBIDDEN_METHODS = ["CONNECT", "TRACE", "TRACK"];
const FORBIDDEN_HEADERS: ReadonlySet<string> = new Set([
  "accept-charset",
  "accept-encoding",
  "access-control-request-headers",
  "access-control-request-method",
  "access-control-request-private-network",
  "connection",
  "content-length",
  "cookie",
  "cookie2",
  "date",
  "dnt",
  "expect",
  "host",
  "keep-alive",
  "origin",
  "referer",
  "set-cookie",
  "te",
  "trailer",
  "transfer-encoding",
  "upgrade",
  "via",
]);

/** The method of a request, in capitals when it is one of the common methods. */
export function checkedMethod(value: unknown): string {
  const method = String(value);
  if (!TOKEN.test(method)) throw new DOMException(`"${method}" is no method`, "SyntaxError");
  const upper = method.toUpperCase();
  if (FORBIDDEN_METHODS.includes(upper)) {
    throw new DOMException(`The method ${upper} is not allowed.`, "SecurityError");
  }
  return NORMALIZED_METHODS.includes(upper) ? upper : method;
}

/** Checks a header of the page. False when the browser sets that header itself and ignores the page. */
export function checkedHeader(name: unknown, value: unknown): boolean {
  const header = String(name);
  const text = String(value).replace(/^[\t\n\r ]+|[\t\n\r ]+$/g, "");
  if (!TOKEN.test(header) || /[\0\n\r]/.test(text)) {
    throw new DOMException(`The header "${header}" is not valid.`, "SyntaxError");
  }
  const lower = header.toLowerCase();
  return !FORBIDDEN_HEADERS.has(lower) && !/^(?:proxy|sec)-/.test(lower);
}
