// Modules that are no JavaScript, and what a server must say about each kind (HTML, "fetch a single
// module script"): JSON modules and CSS module scripts, chosen by the import's `type` attribute.
import vm from "node:vm";
import { scriptType } from "../worker-rules.mts";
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

export function executableClassicScript(script: Element): boolean {
  const noModule = script.hasAttribute("nomodule");
  const type = noModule ? "" : (script.getAttribute("type") ?? "");
  return scriptType(type, true, noModule) === "javascript";
}

export function answersModule(type: ModuleType, contentType: string | null): boolean {
  return scriptType(contentType ?? "", false, false) === type;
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
