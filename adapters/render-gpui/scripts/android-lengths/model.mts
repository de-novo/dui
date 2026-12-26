// The converter sees only the independently altered resources. Host geometry
// and pixels are never available to it.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { repoRoot, adapterRoot } from "../chrome-models.mjs";
import { type Node } from "../metric-lengths/proof.mts";
import { read } from "../metric-lengths/flutter.mts";
import { withoutCell } from "../platform-proofs.mjs";
import { groups, phases, stem, type Group } from "./controls.mts";

const location = { file: "host", line: 1, column: 1, start: 0, end: 1 };
type Value = Node["style"][number]["value"];
function declare(property: string, value: Value) {
  return { property, value, from: { syntax: "inline", text: "host", location } };
}
const length = (property: string, value: number) =>
  declare(property, { kind: "length", unit: "px", value });
const word = (property: string, value: string) => declare(property, { kind: "keyword", value });
const measured = read(join(repoRoot, "rules/controls/measured/android-layouts.v1.json"));
export const face = "Droid Sans Fallback";
export function font(node: Node, size: number, family = face) {
  assert.ok(!node.style.some((d) => d.property.startsWith("font")));
  node.style.push(word("fontFamily", family), length("fontSize", size));
}
export async function convert(res: string) {
  const script = (name: string) =>
    import(pathToFileURL(join(repoRoot, "scripts/platforms", name + ".mjs")).href);
  const { appResources } = await script("android-app");
  const { androidLayout } = await script("android");
  const { treeOf } = await import(pathToFileURL(join(adapterRoot, "scripts/style-cases.mjs")).href);
  const resources = appResources(res);
  const inputs = new Map<string, { node: Node; xml: string }>();
  for (const group of groups)
    for (const phase of phases) {
      const name = stem(group, phase);
      const xml = fs.readFileSync(join(res, "layout", name + ".xml"), "utf8");
      const elements = androidLayout("host", Buffer.from(xml), { direction: "ltr", resources });
      const node = treeOf(elements, { scheme: "light", states: [] });
      assert.equal(node.id, "layout.0");
      inputs.set(name, { node, xml });
    }
  return inputs;
}
export type Inputs = Awaited<ReturnType<typeof convert>>;
export function model(inputs: Inputs, name: string, w: number, h: number) {
  const data = inputs.get(name);
  assert.ok(data);
  const { xml, node } = data;
  // LayoutCases inflates into a clipping FrameLayout. Its only child has
  // explicit dimensions in XML. No measured rectangles enter this model.
  const frame: Node & { tag: string } = {
    kind: "element",
    id: "room",
    tag: "FrameLayout",
    location,
    style: ["width", "height"]
      .map((k) => declare(k, specified(node, k)))
      .concat([
        word("boxSizing", "border-box"),
        word("direction", "column"),
        word("alignItems", "start"),
        word("overflowX", "hidden"),
        word("overflowY", "hidden"),
      ]),
    children: [structuredClone(node)],
  };
  const root: Node & { tag?: string } = {
    tag: "div",
    kind: "element",
    id: "root",
    location,
    style: [
      word("boxSizing", "border-box"),
      length("width", w),
      length("height", h),
      declare("background", { kind: "color", value: measured.colors.window.light }),
      word("direction", "column"),
      word("alignItems", "start"),
      ...["Top", "Bottom", "Start", "End"].map((k) => length("padding" + k, 8)),
    ],
    children: [frame],
  };
  const sha256 = createHash("sha256").update(JSON.stringify({ xml, node })).digest("hex");
  return {
    schemaVersion: 1,
    extractor: { name: "android-lengths", version: "1" },
    ...(xml.includes('android:fadeScrollbars="false"')
      ? {
          environment: {
            language: "en-US",
            languageSource: "state",
            scrollbar: { type: "classic" },
          },
        }
      : {}),
    // Kotlin is the Android native host language in the source model.
    // The underlying declarations retain their XML attribute locations.
    files: [{ path: "host", language: "kotlin", sha256 }],
    components: [{ id: "host#layout", name: "layout", location, root }],
    documentStyle: { rootFontSize: { value: 13, unit: "px" }, colorScheme: "light" },
  };
}
export type Doc = ReturnType<typeof model>;
export function field(root: Node) {
  const child = root.children[0].children[0];
  assert.equal(child.id, "layout.0");
  return child;
}
export function declaration(root: Node, property: string) {
  return specified(field(root), property);
}
export function specified(node: Node, property: string) {
  const entries = node.style.filter((d) => d.property === property);
  assert.equal(entries.length, 1, property);
  const value = entries[0].value;
  assert.ok(value.kind === "length" && typeof value.value === "number" && value.value > 0);
  return value;
}
export function remove(doc: Doc, g: Group) {
  const copy = structuredClone(doc);
  const c = copy.components[0];
  const cell = "style." + g.property + "=length:" + declaration(c.root, g.property).unit;
  c.root = withoutCell(c.root, cell);
  assert.ok(!field(c.root).style.some((d) => d.property === g.property));
  return copy;
}
export function context(doc: Doc, local = face, root = face) {
  const copy = structuredClone(doc);
  const tree = copy.components[0].root;
  font(tree, 18, root);
  font(field(tree), 16, local);
  copy.documentStyle.rootFontSize.value = 18;
  return copy;
}
