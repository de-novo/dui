// Use the existing Rust constructor service while retaining live control objects.
import { request } from "./constructor-host.mts";
import { checkedProject } from "./rust.mts";
const ports = {
  string: String,
  request,
};
function action(name: string) {
  return (found: object, value: unknown, context: object) =>
    checkedProject("dialog_action", name, found, value, context, ports);
}
export const gtkAboutActions = { aboutPages: action("aboutPages"), license: action("license") };
export const gtkFontsActions = { pickedFont: action("pickedFont") };
export const fontOf = (value: unknown) =>
  checkedProject("dialog_action", "fontOf", {}, value, {}, ports);
