import { request } from "./constructor-host.mjs";

// The application supplies the installed names in the chooser's order.
export function fontOf(text) {
  const font = request("description", text);
  return font && { ...font, size: font.size };
}

export const gtkFontsActions = {
  pickedFont(found, name, { rule, given }) {
    const result = request("picker", { name, fonts: given[rule.pickedFont] });
    if (!result) return false;
    if (result.rows) {
      found.children.push(...result.rows);
      Object.assign(found.numbers, { chosen: 0, "every-font": 1 });
    }
    if (result.size !== undefined) {
      found.numbers.size = result.size;
      found.slots.size = [String(result.size)];
    }
  },
};
