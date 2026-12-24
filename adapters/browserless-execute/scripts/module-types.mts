// Modules that are no JavaScript, and what a server must say about each kind (HTML, "fetch a single
// module script"): JSON modules and CSS module scripts, chosen by the import's `type` attribute.
import vm from "node:vm";
import { context, window } from "../host/sandbox.mjs";

export type ModuleType = "javascript" | "json" | "css";

export function moduleType(attributes: NodeJS.Dict<string> | undefined): ModuleType {
  const type = attributes?.type;
  if (type === undefined) return "javascript";
  if (type === "json" || type === "css") return type;
  throw new TypeError(`"${type}" is not a type of module`);
}
/** The request destination of a module of this type. */
export const moduleDestination = (type: ModuleType) =>
  ({ javascript: "script", json: "json", css: "style" })[type];

const JAVASCRIPT =
  /^(?:application|text)\/(?:x-)?(?:java|ecma)script$|^text\/(?:javascript1\.[0-5]|jscript|livescript)$/;
const MIME: Record<ModuleType, RegExp> = {
  javascript: JAVASCRIPT,
  json: /^(?:application|text)\/json$|^[^/]+\/[^/]+\+json$/,
  css: /^text\/css$/,
};
/** Whether an answer with this content type is a module of the type. */
export function answersModule(type: ModuleType, contentType: string | null): boolean {
  return MIME[type].test((contentType ?? "").split(";")[0].trim().toLowerCase());
}

/** The module that a JSON or CSS text is: its value or its style sheet as the default export. */
export function dataModule(
  type: "json" | "css",
  source: string,
  identifier: string,
  baseURL: string,
) {
  const value = type === "json" ? window.JSON.parse(source) : styleSheet(source, baseURL);
  return new vm.SyntheticModule(
    ["default"],
    function setDefault() {
      this.setExport("default", value);
    },
    { context, identifier },
  );
}
function styleSheet(source: string, baseURL: string) {
  const sheet = new window.CSSStyleSheet({ baseURL });
  sheet.replaceSync(source);
  return sheet;
}
