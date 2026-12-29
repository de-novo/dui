// The framework's own animated vectors as the converter writes them, next to what the Android
// host read from their nodes (`vector-*` in fixtures/native-motion/android.json), for
// crates/dui-core/tests/vector_motion.rs, which samples the model at the host's times. The facts of
// each drawable are read from the framework's resources that layoutlib brings, as the adapter reads
// an application's: the vector's named nodes with their attributes, the animators of each target
// and the interpolators they name.
//
//   DUI_ANDROID_HOST=… node scripts/platforms/android-vectors.mjs --write   read and record
//   node scripts/platforms/android-vectors.mjs                               compare the record
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";
import { convertMotion } from "./convert-motion.mts";
import { colorOf } from "../../adapters/native-map/motion-assembly.mts";

const OUTPUT = fileURLToPath(new URL("../../fixtures/native-motion/android-vectors.json", import.meta.url));
const TAKES = fileURLToPath(new URL("../../fixtures/native-motion/android.json", import.meta.url));
const SOURCE = "https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/res/res/";
export const from = { syntax: "theme", text: "animated-vector", location: { file: "a", line: 1, column: 1, start: 0, end: 15 } };
/** The drawable starts on the frame after the call, which the host draws every 16 ms. */
const LATE = 16;
/** What a column of a take reads: the getter of VectorDrawable's node and the model's property. */
const READS = {
  getScaleX: ["transform", "scaleX"],
  getRotation: ["transform", "rotation"],
  getStrokeWidth: ["strokeWidth", "value"],
  getFillAlpha: ["fillOpacity", "value"],
  getTrimPathStart: ["pathTrimStart", "value"],
  getTrimPathEnd: ["pathTrimEnd", "value"],
  getTrimPathOffset: ["pathTrimOffset", "value"],
  length: ["pathData", "length"],
  left: ["pathData", "left"],
  top: ["pathData", "top"],
  right: ["pathData", "right"],
  bottom: ["pathData", "bottom"],
};

/** An XML resource as `{ type, arguments, children }`, with its `android:` attributes. */
function resource(root, name) {
  const text = readFileSync(`${root}/${name}.xml`, "utf8").replace(/<!--[\s\S]*?-->/g, "");
  const stack = [{ children: [] }];
  for (const [, close, type, attributes, single] of text.matchAll(/<(\/?)([\w-]+)([^>]*?)(\/?)>/g)) {
    if (type === "xml") continue;
    if (close) {
      stack.pop();
      continue;
    }
    const given = Object.fromEntries([...attributes.matchAll(/android:(\w+)="([^"]*)"/g)].map(([, key, value]) => [key, value]));
    const node = { type, arguments: given, children: [] };
    stack.at(-1).children.push(node);
    if (!single) stack.push(node);
  }
  return stack[0].children[0];
}

const named = (reference) => reference.replace(/^@(android:)?/, "");

/** The facts of the animated vector `name`: its nodes, targets and interpolators. */
function vectorFacts(root, name) {
  const drawable = resource(root, `drawable/${name}`);
  const nodes = {};
  (function walk(node) {
    if (node.arguments.name) nodes[node.arguments.name] = { id: node.arguments.name, type: node.type, values: node.arguments };
    node.children.forEach(walk);
  })(resource(root, named(drawable.arguments.drawable)));
  const targets = drawable.children.map(({ arguments: { name: target, animation } }) => ({ name: target, animation: resource(root, named(animation)) }));
  const resources = {};
  for (const { animation } of targets)
    (function walk(node) {
      const interpolator = node.arguments.interpolator;
      if (interpolator?.startsWith("@interpolator/")) resources[interpolator.slice(14)] = resource(root, named(interpolator));
      node.children.forEach(walk);
    })(animation);
  return { targets, nodes, resources };
}

/** A path whose color ArgbEvaluator blends, as `valueType="colorType"` inflates it. */
const ARGB = {
  targets: [{ name: "paint", animation: { type: "objectAnimator", arguments: { propertyName: "fillColor", valueFrom: "#ff2196f3", valueTo: "#40ff5722", valueType: "colorType", duration: "320", interpolator: "@android:interpolator/linear" }, children: [] } }],
  nodes: { paint: { id: "paint", type: "path", values: { fillColor: "#ff2196f3", pathData: "M 0,0 l 1,0 l 0,1 z" } } },
  resources: {},
};

/** The model style of a node from its attributes, as the adapter writes it. */
function styleOf({ values }) {
  const facts = Object.entries(values)
    .filter(([key]) => key !== "name")
    .map(([key, value]) => ({ platform: "Android", path: `R.attr.${key}`, value: value.startsWith("#") ? colorOf(value) : /^-?[\d.]+$/.test(value) ? Number(value) : value, from }));
  return convertElement(facts).style.map(({ property, value }) => ({ property, value }));
}

/** One row: the converted animations, the nodes they change and the host's values. */
function row(name, facts, take, { reversed = false, tolerance, motion = "animatedVector", extra = [], since = 0 }) {
  const fact = { from, platform: "Android", motion, ...facts, ...(reversed ? { reversed } : {}) };
  const { animations, unresolved } = convertMotion([fact], { target: "vector" });
  if (unresolved.length) throw new Error(`${name}: ${unresolved[0].reason}`);
  const columns = take.columns.slice(1).map((column) => {
    const [node, getter] = column.split(".");
    const [property, pick] = READS[getter];
    return { node, property, pick };
  });
  const vector = facts.nodes ?? facts.transitions[0].drawable.nodes;
  const nodes = [...Object.values(vector).map((node) => ({ id: node.id, style: styleOf(node) })), ...extra.map((id) => ({ id, style: [] }))];
  const until = take.until ?? Infinity;
  const at = take.frames.filter(([time]) => time >= since + LATE && time < until).map(([time, ...values]) => [time - since - LATE, ...values]);
  return { name, fact: { motion, ...facts, ...(reversed ? { reversed } : {}) }, nodes, animations, columns, tolerance, at };
}

/** The columns of the color take, red, green, blue and alpha of the path's fill. */
function argbRow(take) {
  const base = row("vector-argb", ARGB, { columns: ["time", "paint.getFillAlpha"], frames: [] }, { tolerance: 0.5 });
  const columns = ["alpha", "red", "green", "blue"].map((pick) => ({ node: "paint", property: "fillPaint", pick }));
  const at = take.frames.filter(([time]) => time >= LATE).map(([time, ...values]) => [time - LATE, ...values]);
  return { ...base, columns, at };
}

/** The animated selector of the host's take: unchecked to checked by the radio's animated vector,
 * reversible, and its change to checked and back `back` ms later. */
function selectorRows(radio, take) {
  const back = take.given.back;
  const transitions = [{ fromId: "off", toId: "on", reversible: true, drawable: { motion: "animatedVector", ...radio } }];
  const shown = { from: "item-off", to: "item-on", transition: "btn_radio_to_on_mtrl" };
  const ways = [["checked", "off", "on", 0, back], ["unchecked", "on", "off", back, Infinity]];
  return ways.map(([state, fromId, toId, since, until]) => {
    const pictures = { from: shown[fromId === "off" ? "from" : "to"], to: shown[toId === "on" ? "to" : "from"], transition: shown.transition };
    return row(`vector-selector-reversible-${state}`, { transitions, fromId, toId, shown: pictures }, { ...take, until }, { motion: "animatedSelector", extra: ["item-off", "item-on"], since, tolerance: 0.001 });
  });
}

export function rows(root, takes) {
  const radio = vectorFacts(root, "btn_radio_off_to_on_mtrl_animation");
  return [
    row("vector-btn_radio_off_to_on_mtrl_animation", radio, takes["vector-btn_radio_off_to_on_mtrl_animation"], { tolerance: 0.001 }),
    row("vector-btn_radio_off_to_on_mtrl_animation-reversed", radio, takes["vector-btn_radio_off_to_on_mtrl_animation-reversed"], { reversed: true, tolerance: 0.001 }),
    row("vector-btn_checkbox_unchecked_to_checked_mtrl_animation", vectorFacts(root, "btn_checkbox_unchecked_to_checked_mtrl_animation"), takes["vector-btn_checkbox_unchecked_to_checked_mtrl_animation"], { tolerance: 0.001 }),
    row("vector-progress_indeterminate_anim_medium_material", vectorFacts(root, "progress_indeterminate_anim_medium_material"), takes["vector-progress_indeterminate_anim_medium_material"], { tolerance: 0.001 }),
    ...selectorRows(radio, takes["vector-selector-reversible"]),
    argbRow(takes["vector-argb"]),
  ];
}

/// JSON with one row on each line.
const written = (all) => `{\n  "source": ${JSON.stringify(SOURCE)},\n  "rows": [\n${all.map((one) => `    ${JSON.stringify(one)}`).join(",\n")}\n  ]\n}\n`;

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const { takes } = JSON.parse(readFileSync(TAKES, "utf8"));
  if (process.argv.includes("--write")) {
    const host = process.env.DUI_ANDROID_HOST ?? fileURLToPath(new URL("../../target/android-host", import.meta.url));
    writeFileSync(OUTPUT, written(rows(`${host}/platform/res`, takes)));
  }
  console.log(`android vectors: ${OUTPUT}`);
}
