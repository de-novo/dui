// The same XML bytes go to layoutlib and the Android reader. Each triplet
// varies a single attribute, including when the owner is a drawable.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { phases, source } from "../android-lengths/controls.mts";

const ns = 'xmlns:android="http://schemas.android.com/apk/res/android"';
const size = (w: number, h: number) =>
  `android:layout_width="${w}dp" android:layout_height="${h}dp"`;
const attr = "$attribute";
type Case = { id: string; input: string; values: [string, string]; xml: string; bitmap?: string };
export const cases: Case[] = [];
function group(id: string, input: string, a: string, b: string, xml: string, bitmap?: string) {
  cases.push({ id, input, values: [a, b], xml, bitmap });
}
const field = (w: number, h: number, extra: string, color = "#b43c23") =>
  `<View ${size(w, h)} android:background="${color}" ${extra} />`;
const box = (tag: string, extra: string, children: string) =>
  `<${tag} ${ns} ${size(164, 112)} android:background="#dbe6ef" ${extra}>\n${children}\n</${tag}>\n`;
const pad =
  'android:paddingStart="8dp" android:paddingEnd="12dp" android:paddingTop="6dp" android:paddingBottom="10dp"';
function relatives() {
  const a = field(
    32,
    24,
    'android:id="@+id/a" android:layout_marginStart="36dp" android:layout_marginTop="26dp"',
    "#1b557d",
  );
  const b = field(
    36,
    26,
    'android:id="@+id/b" android:layout_marginStart="90dp" android:layout_marginTop="60dp"',
    "#217148",
  );
  for (const rule of [
    "above",
    "below",
    "toLeftOf",
    "toRightOf",
    "toStartOf",
    "toEndOf",
    "alignStart",
    "alignEnd",
    "alignLeft",
    "alignRight",
    "alignTop",
    "alignBottom",
  ]) {
    group(
      "relative_" + rule.toLowerCase(),
      "layout_" + rule,
      "@id/a",
      "@id/b",
      box("RelativeLayout", pad, a + b + field(16, 12, attr)),
    );
  }
  for (const [key, axis] of [
    ["pair", "layout_below"],
    ["tie", "layout_alignBottom"],
  ]) {
    group(
      "sibling_" + key,
      axis,
      "@id/a",
      "@id/b",
      box(
        "RelativeLayout",
        pad,
        a +
          b +
          field(
            16,
            12,
            attr +
              ' android:layout_toEndOf="@id/a" android:layout_marginStart="4dp" android:layout_marginTop="3dp"',
          ),
      ),
    );
  }
}
function gravity() {
  const item = field(44, 28, attr);
  const delta =
    'android:layout_marginStart="8dp" android:layout_marginEnd="4dp" android:layout_marginTop="6dp" android:layout_marginBottom="2dp"';
  for (const [id, extra] of [
    ["plain", ""],
    ["margins", delta],
  ]) {
    group(
      "frame_" + id,
      "layout_gravity",
      "center",
      "end|bottom",
      box("FrameLayout", pad, field(44, 28, attr + " " + extra)),
    );
    group(
      "row_" + id,
      "layout_gravity",
      "center_vertical",
      "bottom",
      box(
        "LinearLayout",
        pad + ' android:orientation="horizontal" android:baselineAligned="false"',
        field(44, 28, attr + " " + extra),
      ),
    );
    group(
      "column_" + id,
      "layout_gravity",
      "center_horizontal",
      "end",
      box(
        "LinearLayout",
        pad + ' android:orientation="vertical"',
        field(44, 28, attr + " " + extra),
      ),
    );
  }
  for (const dir of ["horizontal", "vertical"]) {
    const kids = field(44, 28, "") + field(28, 36, "", "#1b557d");
    group(
      "gravity_" + dir,
      "gravity",
      "center",
      "end|bottom",
      box("LinearLayout", pad + ' android:orientation="' + dir + '" ' + attr, kids),
    );
  }
  for (const part of [
    "padding",
    "paddingStart",
    "paddingTop",
    "paddingHorizontal",
    "paddingVertical",
  ]) {
    group(
      "frame_" + part.toLowerCase(),
      part,
      "20dp",
      "8dp",
      box("FrameLayout", attr, item.replace(attr, "")),
    );
  }
}
function artwork() {
  const src = 'android:src="@drawable/quarters"';
  const img = (s: string) => `<ImageView ${ns} ${size(96, 56)} ${src} ${s} />\n`;
  group("scale_fit", "scaleType", "fitStart", "fitEnd", img(attr));
  group("scale_crop", "scaleType", "centerCrop", "fitXY", img(attr));
  group("scale_inside", "scaleType", "centerInside", "center", img(attr));
  group("image_color", "tint", "#b4437894", "#de73422b", img(attr + ' android:scaleType="fitXY"'));
  group(
    "image_blend",
    "tintMode",
    "src_in",
    "multiply",
    img(attr + ' android:tint="#a0c04020" android:scaleType="fitXY"'),
  );
  group("image_inset", "padding", "12dp", "6dp", img(attr + ' android:scaleType="fitXY"'));
  for (const key of ["filter", "mipMap"]) {
    const xml = img('android:scaleType="fitXY"')
      .replace("quarters", "$drawable")
      .replace("96dp", "37dp")
      .replace("56dp", "27dp");
    group(
      "bitmap_" + key.toLowerCase(),
      key,
      "true",
      "false",
      xml,
      `<bitmap ${ns} ${src} ${attr} />\n`,
    );
  }
  const chip = (baseline: number) =>
    `<ImageView ${size(26, 22)} ${src} android:scaleType="fitXY" android:baseline="${baseline}dp" />`;
  const tile = (baseline: number) => chip(baseline).replace(src, 'android:background="#175278"');
  const marker = tile(6).replace('android:baseline="6dp"', attr);
  group(
    "baseline_image",
    "baseline",
    "6dp",
    "20dp",
    box("LinearLayout", 'android:orientation="horizontal"', tile(16) + marker),
  );
  const anchor = (id: string, top: number, base: number) =>
    tile(base).replace(
      "<ImageView ",
      `<ImageView android:id="@+id/${id}" android:layout_marginTop="${top}dp" android:layout_marginStart="44dp" `,
    );
  group(
    "relative_baseline",
    "layout_alignBaseline",
    "@id/a",
    "@id/b",
    box(
      "RelativeLayout",
      pad,
      anchor("a", 20, 16) +
        anchor("b", 54, 10) +
        tile(8).replace("<ImageView ", "<ImageView " + attr + " "),
    ),
  );
  const nested = `<LinearLayout ${size(32, 54)} android:orientation="vertical" ${attr}>${chip(6)}${chip(8)}</LinearLayout>`;
  group(
    "baseline_child",
    "baselineAlignedChildIndex",
    "1",
    "0",
    box("LinearLayout", 'android:orientation="horizontal"', chip(16) + nested),
  );
}
function chains() {
  // Put both anchors beyond a third sibling. Their near margins can no
  // longer cancel the distance from the parent to the edge being tested.
  const stem = field(30, 24, 'android:id="@+id/seed"', "#af9f3e");
  const a = field(
    42,
    32,
    'android:id="@+id/a" android:layout_below="@id/seed" android:layout_toEndOf="@id/seed"',
    "#1b557d",
  );
  const b = field(
    32,
    24,
    'android:id="@+id/b" android:layout_below="@id/a" android:layout_toEndOf="@id/a"',
    "#217148",
  );
  for (const name of ["above", "toLeftOf", "toStartOf"])
    group(
      "chain_" + name.toLowerCase(),
      "layout_" + name,
      "@id/a",
      "@id/b",
      box("RelativeLayout", pad, stem + a + b + field(16, 12, attr)),
    );
  const over = field(32, 20, 'android:layout_marginTop="-4dp"');
  for (const tag of ["FrameLayout", "LinearLayout", "RelativeLayout"])
    group(
      "clip_" + tag.toLowerCase(),
      "clipToPadding",
      "false",
      "true",
      box(tag, pad + " " + attr, over),
    );
}
function additions() {
  const rtl = 'android:layoutDirection="rtl" ';
  const fixed = field(30, 18, 'android:layout_gravity="start|top"', "#1b557d");
  for (const [name, dir] of [
    ["ltr", ""],
    ["rtl", rtl],
  ]) {
    group(
      "stack_" + name,
      "layout_gravity",
      "end|bottom",
      "center",
      box("FrameLayout", dir + pad, fixed + field(24, 16, attr)),
    );
    group(
      "gravity_x_" + name,
      "layout_gravity",
      "end",
      "center_horizontal",
      box("FrameLayout", dir + pad, field(24, 16, attr)),
    );
    const anchor = field(
      38,
      20,
      'android:id="@+id/a" android:layout_marginStart="38dp"',
      "#1b557d",
    );
    const next = field(28, 18, 'android:id="@+id/b" android:layout_marginStart="86dp"', "#217148");
    group(
      "relative_end_" + name,
      "layout_toEndOf",
      "@id/a",
      "@id/b",
      box("RelativeLayout", dir + pad, anchor + next + field(16, 12, attr)),
    );
  }
  const dot = (base: number) =>
    `<ImageView ${size(26, 22)} android:background="#175278" android:baseline="${base}dp" />`;
  const col = `<LinearLayout ${size(32, 54)} android:orientation="vertical" ${attr}>${dot(6)}${dot(8)}</LinearLayout>`;
  group(
    "baseline_boxes",
    "baselineAlignedChildIndex",
    "1",
    "0",
    box("LinearLayout", 'android:orientation="horizontal"', dot(16) + col),
  );
  const scroll = fs
    .readFileSync(join(source, "layout/scrollbar_left.xml"), "utf8")
    .replace('android:verticalScrollbarPosition="left"', attr + ' android:scrollY="20dp" ' + rtl);
  group("scroll_rtl", "verticalScrollbarPosition", "right", "left", scroll);
  const slider = `<SeekBar ${ns} ${size(160, 18)} android:max="100" android:progress="50" ${attr} />`;
  for (const key of ["progressBackgroundTint", "thumbTint", "progressTint"])
    group("rail_" + key.toLowerCase(), key, "#175278", "#b43c23", slider);
}
function rails() {
  const slider = (extra: string) =>
    `<SeekBar ${ns} ${size(160, 48)} android:max="100" android:progress="40" ${attr} ${extra} />\n`;
  group("split_disabled", "splitTrack", "true", "false", slider('android:enabled="false"'));
  group("split_enabled", "splitTrack", "true", "false", slider(""));
  for (const key of ["progressBackgroundTint", "thumbTint", "progressTint"])
    group("seek_" + key.toLowerCase(), key, "#175278", "#b43c23", slider(""));
  const scroll = fs.readFileSync(join(source, "layout/scrollbar_left.xml"), "utf8");
  group(
    "scroll_side",
    "verticalScrollbarPosition",
    "right",
    "left",
    scroll.replace('android:verticalScrollbarPosition="left"', attr),
  );
}
relatives();
gravity();
artwork();
rails();
additions();
chains();
export function names(one: Case, phase: (typeof phases)[number]) {
  const id = one.id + "_" + phase;
  const index = phases.indexOf(phase);
  const vary = (text: string) =>
    text.replace(attr, index === 2 ? "" : `android:${one.input}="${one.values[index]}"`);
  assert.equal((one.bitmap ?? one.xml).split(attr).length, 2);
  return {
    id,
    xml: vary(one.xml.replace("$drawable", id)),
    bitmap: one.bitmap && vary(one.bitmap),
  };
}
export function resources(dir: string) {
  for (const sub of ["layout", "drawable", "drawable-nodpi"])
    fs.mkdirSync(join(dir, sub), { recursive: true });
  const png = "drawable-nodpi/quarters.png";
  fs.copyFileSync(join(source, png), join(dir, png), fs.constants.COPYFILE_EXCL);
  for (const one of cases)
    for (const phase of phases) {
      const { id, xml, bitmap } = names(one, phase);
      fs.writeFileSync(join(dir, "layout", id + ".xml"), xml, { flag: "wx" });
      if (bitmap) fs.writeFileSync(join(dir, "drawable", id + ".xml"), bitmap, { flag: "wx" });
    }
}
