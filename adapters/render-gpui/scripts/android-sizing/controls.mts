import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { source } from "../android-lengths/controls.mts";

const read = (folder: string, name: string) =>
  fs.readFileSync(join(source, folder, name + ".xml"), "utf8");
export const widths = [104, 132];
export const strokes = ["gap", "dash"] as const;
export const phases = ["one", "two", "omitted", "zero", "regular", "edge"] as const;
export const patterns = {
  gap: { attribute: "dashGap", property: "borderDashGap", values: [3, 8, null, 0, 4, 1] },
  dash: { attribute: "dashWidth", property: "borderDashLength", values: [7, 12, null, 0, 8, 1] },
} as const;

function replace(xml: string, key: string, value: string | null) {
  const re = new RegExp("android:" + key + '="[^"]+"', "g");
  assert.equal(xml.match(re)?.length, 1, key);
  return xml.replace(re, value === null ? "" : "android:" + key + '="' + value + '"');
}

export function cases() {
  const layouts = new Map<string, string>(),
    drawables = new Map<string, string>();
  for (const width of widths) {
    const text = replace(read("layout", "auto_size_step"), "layout_width", width + "dp");
    const preset = replace(read("layout", "auto_size_presets"), "layout_width", width + "dp");
    const group = (
      prefix: string,
      xml: string,
      key: string,
      changes: Record<string, string | null>,
    ) => {
      for (const [phase, amount] of Object.entries(changes))
        layouts.set(prefix + "_" + width + "_" + phase, replace(xml, key, amount));
    };
    group("step", text, "autoSizeStepGranularity", {
      one: "7sp",
      two: "4sp",
      omitted: null,
      edge: "1px",
      large: "64sp",
    });
    group("preset", preset, "autoSizePresetSizes", {
      one: "@array/sizes",
      two: "@array/second",
      edge: "@array/single",
      omitted: null,
    });
    group("mode", text, "autoSizeTextType", { uniform: "uniform", none: "none", omitted: null });
    group("min", text, "autoSizeMinTextSize", { one: "11sp", two: "13sp", omitted: null });
    group("max", text, "autoSizeMaxTextSize", { one: "16sp", two: "17sp", omitted: null });
    const plain = replace(text, "autoSizeTextType", null);
    group("font", plain.replace("/>", 'android:textSize="14sp" />'), "textSize", {
      one: "11sp",
      two: "13sp",
      omitted: null,
    });
  }
  const original = read("layout", "auto_size_step");
  for (const [name, attribute, value] of [
    ["zero", "autoSizeStepGranularity", "0sp"],
    ["negative", "autoSizeStepGranularity", "-2sp"],
    ["range", "autoSizeMaxTextSize", "10sp"],
    ["minimum", "autoSizeMinTextSize", "0sp"],
  ])
    layouts.set("invalid_" + name, replace(original, attribute, value));
  const shape = replace(read("drawable", "dashed"), "width", "4dp");
  for (const stroke of strokes) {
    const { attribute, values } = patterns[stroke];
    for (const [i, phase] of phases.entries()) {
      const name = stroke + "_" + phase;
      drawables.set(name, replace(shape, attribute, values[i] === null ? null : values[i] + "dp"));
      layouts.set(
        name,
        replace(read("layout", "dashed_stroke"), "background", "@drawable/" + name),
      );
    }
  }
  return { layouts, drawables };
}
export function resources(res: string) {
  const { layouts, drawables } = cases();
  const arrays =
    "<resources>" +
    Object.entries({ sizes: [12, 17, 40], second: [30, 14, 11, 14], single: [10] })
      .map(
        ([name, list]) =>
          '<array name="' +
          name +
          '">' +
          list.map((n) => "<item>" + n + "sp</item>").join("") +
          "</array>",
      )
      .join("") +
    "</resources>\n";
  for (const [folder, files] of [
    ["layout", layouts],
    ["drawable", drawables],
    ["values", new Map([["sizes", arrays]])],
  ] as const) {
    fs.mkdirSync(join(res, folder), { recursive: true });
    for (const [name, xml] of files)
      fs.writeFileSync(join(res, folder, name + ".xml"), xml, { flag: "wx" });
  }
}
