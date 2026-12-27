import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { source } from "../android-lengths/controls.mts";

const read = (folder: string, name: string) =>
  fs.readFileSync(join(source, folder, name + ".xml"), "utf8");
export const widths = [104, 132];
export const strokes = ["gap", "dash"] as const;
export const phases = ["one", "two", "omitted", "zero", "regular", "edge", "thin"] as const;
export const patterns = {
  gap: { attribute: "dashGap", property: "borderDashGap", values: [3, 8, null, 0, 4, 1, 2] },
  dash: { attribute: "dashWidth", property: "borderDashLength", values: [7, 12, null, 0, 6, 1, 4] },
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
    if (width === 132) {
      group("minpx", text, "autoSizeMinTextSize", { one: "18px", two: "22px", omitted: null });
      group("maxpx", text, "autoSizeMaxTextSize", { one: "28px", two: "34px", omitted: null });
    }
    const plain = replace(text, "autoSizeTextType", null);
    if (width === 132)
      group("fontpx", plain.replace("/>", 'android:textSize="14sp" />'), "textSize", {
        one: "18px",
        two: "22px",
        omitted: null,
      });
    group("font", plain.replace("/>", 'android:textSize="14sp" />'), "textSize", {
      one: "11sp",
      two: "13sp",
      omitted: null,
    });
  }
  const original = read("layout", "auto_size_step");
  const ladder = replace(original, "layout_width", "144dp");
  for (const [phase, stride] of Object.entries({
    one: "1px",
    two: "2px",
    omitted: null,
    logical: "1dp",
  }))
    layouts.set("device_144_" + phase, replace(ladder, "autoSizeStepGranularity", stride));
  for (const [name, attribute, value] of [
    ["zero", "autoSizeStepGranularity", "0sp"],
    ["negative", "autoSizeStepGranularity", "-2sp"],
    ["range", "autoSizeMaxTextSize", "10sp"],
    ["minimum", "autoSizeMinTextSize", "0sp"],
  ])
    layouts.set("invalid_" + name, replace(original, attribute, value));
  const shape = read("drawable", "dashed");
  for (const stroke of strokes) {
    const { attribute, values } = patterns[stroke];
    for (const [i, phase] of phases.entries()) {
      for (const thickness of [2, 4]) {
        if (thickness === 4 && phase === "thin") continue;
        const name = (thickness === 4 ? "wide_" : "") + stroke + "_" + phase;
        const amount = thickness === 4 && phase === "regular" && stroke === "dash" ? 8 : values[i];
        drawables.set(
          name,
          replace(
            replace(shape, "width", thickness + "dp"),
            attribute,
            amount === null ? null : amount + "dp",
          ),
        );
        layouts.set(
          name,
          replace(read("layout", "dashed_stroke"), "background", "@drawable/" + name),
        );
      }
    }
  }
  // On the original 90×50 box a 7+4 pattern lands exactly on the first
  // corner (88 dp along the center line). Preserve those trials above.
  // At 91×68 the three turns are at 89, 155 and 244 dp.
  for (const stroke of strokes)
    for (const phase of phases) {
      const name = stroke + "_" + phase;
      const original = layouts.get(name);
      assert.ok(original);
      layouts.set(
        "turn_" + name,
        replace(replace(original, "layout_width", "91dp"), "layout_height", "68dp"),
      );
    }
  for (const [label, width, text, sizes] of [
    ["ordinary", 144, "Grows by steps", [19, 20.5, 21]],
    ["preset", 132, "Preset sizes", [24]],
  ] as const)
    for (const size of sizes) {
      const head = `<TextView xmlns:android="http://schemas.android.com/apk/res/android" android:layout_width="${width}dp" android:layout_height="40dp" android:maxLines="1" android:text="${text}" android:textSize="${size}sp"`;
      for (const [phase, flag] of [
        ["one", "true"],
        ["two", "false"],
        ["omitted", null],
      ]) {
        const name = "fixed_" + label + "_" + String(size).replace(".", "p") + "_" + phase;
        const attr = flag === null ? "" : ' android:includeFontPadding="' + flag + '"';
        layouts.set(name, head + attr + "/>\n");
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
