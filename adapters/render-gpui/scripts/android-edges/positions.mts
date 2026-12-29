// Exercise the two axes independently. Both runs receive Android resources
// and requested offsets. No SDK pixels or layout answers enter the model.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { repoRoot } from "../chrome-models.mjs";
import { different } from "../flutter-focus/measure.mts";
import type { Report } from "../metric-lengths/proof.mts";

const layouts = new Map<string, string>();
const shapes = new Map<string, string>();

// A separate feasibility check for raised surfaces and rounded fills.
// Leave room around all four edges of the view for its shadow.
function surfaces() {
  for (const key of ["flat", "z6dp", "z12dp", "r8dp", "r16dp"]) {
    const elevation = key.startsWith("z") ? ' android:elevation="' + key.slice(1) + '"' : "";
    const corner = key.startsWith("r") ? '<corners android:radius="' + key.slice(1) + '" />' : "";
    shapes.set(
      key,
      `<shape xmlns:android="http://schemas.android.com/apk/res/android" android:shape="rectangle">
    <solid android:color="#204080" />
    ${corner}
</shape>
`,
    );
    layouts.set(
      key,
      `<LinearLayout xmlns:android="http://schemas.android.com/apk/res/android"
    android:layout_width="192dp" android:layout_height="160dp"
    android:orientation="vertical" android:padding="48dp" android:background="#ffffff">
    <View android:layout_width="96dp" android:layout_height="64dp"
        android:background="@drawable/${key}"${elevation} />
</LinearLayout>
`,
    );
  }
}
const read = (name: string) =>
  fs.readFileSync(
    join(repoRoot, "scripts/platforms/android-host/app/res/layout", name + ".xml"),
    "utf8",
  );
function horizontal(xml: string) {
  return xml
    .replaceAll("ScrollView", "HorizontalScrollView")
    .replaceAll("layout_width", "layout_temp")
    .replaceAll("layout_height", "layout_width")
    .replaceAll("layout_temp", "layout_height")
    .replace(/\s+android:verticalScrollbarPosition="left"/, "")
    .replaceAll('"vertical"', '"horizontal"');
}
function fixtures() {
  const left = read("scrollbar_left"),
    right = left.replace('"left"', '"right"'),
    fade = read("fading_edge");
  for (const [key, xml] of [
    ["left", left],
    ["right", right],
    ["fade", fade],
  ]) {
    for (const position of [0, 60, 120]) {
      layouts.set(key + "_" + position, xml);
      if (key !== "right") layouts.set("horizontal_" + key + "_" + position, horizontal(xml));
    }
  }
  for (const [key, xml] of [
    ["default", right.replace(/\s+android:scrollbarSize="10dp"/, "")],
    ["thin", right.replace('"10dp"', '"6dp"')],
    ["short", right.replace('"200dp"', '"40dp"')],
    ["none", right.replace('android:scrollbars="vertical"', 'android:scrollbars="none"')],
    ["black", right.replace("<ScrollView ", '<ScrollView android:background="#000000" ')],
    ["white", right.replace("<ScrollView ", '<ScrollView android:background="#ffffff" ')],
    ["fade_short", fade.replace('"200dp"', '"40dp"')],
    ["fade_clipped", fade.replace('"24dp"', '"60dp"')],
  ]) {
    layouts.set(key, xml);
    layouts.set("horizontal_" + key, horizontal(xml));
  }
}

// ScrollView has no child when XML attributes are applied. Drive the
// attached SDK view and the versioned model from the same position.
function offset(name: string) {
  const amount = Number(name.match(/_(\d+)$/)?.[1] ?? 0);
  return name.startsWith("horizontal_") ? [amount, 0] : [0, amount];
}

async function compare(dir: string, tools: string) {
  const load = (folder: string, name: string) => import(pathToFileURL(join(folder, name)).href);
  const { treeOf } = await load(join(repoRoot, "adapters/render-gpui/scripts"), "style-cases.mjs");
  const { androidLayout } = await load(join(repoRoot, "scripts/platforms"), "android.mjs");
  const { appResources } = await load(join(repoRoot, "scripts/platforms"), "android-app.mjs");
  const { model } = await load(tools, "model.mts");
  const { draw, image, report } = await load(tools, "draw.mts");
  for (const [key, xml] of shapes)
    assert.equal(fs.readFileSync(join(dir, "res/drawable", key + ".xml"), "utf8"), xml);
  const resources = appResources(join(dir, "res"));
  const inputs = new Map();
  for (const [name, xml] of layouts) {
    assert.equal(fs.readFileSync(join(dir, "res/layout", name + ".xml"), "utf8"), xml);
    const node = treeOf(androidLayout("host", Buffer.from(xml), { direction: "ltr", resources }), {
      scheme: "light",
      states: [],
    });
    assert.equal(node.id, "layout.0");
    for (const [i, value] of offset(name).entries())
      if (value > 0) {
        const property = "initialScrollOffset" + (i === 0 ? "X" : "Y");
        assert.ok(!node.style.some((d: { property: string }) => d.property === property));
        node.style.push({
          property,
          value: { kind: "length", value, unit: "dp" },
          from: { syntax: "inline", text: "scrollTo", location: node.location },
        });
      }
    inputs.set(name, { xml, node });
  }
  const rows = [];
  for (const [w, h] of [
    [390, 844],
    [1440, 920],
  ])
    for (const z of [1, 2]) {
      const folder = join(w + "x" + h, String(z)),
        out = join(dir, "dui", folder);
      const docs = new Map([...layouts.keys()].map((name) => [name, model(inputs, name, w, h)]));
      await draw(out, w, h, z, docs);
      for (const name of layouts.keys()) {
        const sdk = image(join(dir, "sdk", folder), name),
          actual = image(out, name);
        assert.deepEqual([sdk.width, sdk.height], [w * z, h * z]);
        const { open, unresolved, unrenderable, error }: Report = report(out, name);
        assert.ok(!error);
        const delta = different(sdk, actual);
        const fromFlat = shapes.has(name)
          ? different(sdk, image(join(dir, "sdk", folder), "flat")).count
          : undefined;
        rows.push({ w, h, z, name, ...delta, fromFlat, open, unresolved, unrenderable });
        console.log(folder, name, delta.count, delta.peak);
      }
    }
  fs.writeFileSync(join(dir, "positions.json"), JSON.stringify(rows, null, 2) + "\n");
  assert.equal(rows.length, 4 * layouts.size);
  for (const row of rows) {
    const { name, w, z, count, open, unrenderable, unresolved } = row;
    const key = [name, w, z].join("/");
    if (shapes.has(name) && name !== "flat") continue;
    assert.equal(count, 0, key);
    assert.deepEqual(unrenderable, [], key);
    assert.deepEqual(unresolved, [], key);
    const xml = layouts.get(name);
    assert.ok(xml);
    if (name === "flat" || xml.includes('android:scrollbars="none"'))
      assert.deepEqual(open, [], key);
    else {
      assert.equal(open.length, 1, key);
      assert.match(JSON.stringify(open), /scroll position.*fades/, key);
    }
  }
}
fixtures();
surfaces();
const [mode, folder, tools] = process.argv.slice(2);
if (mode === "resources") {
  const out = join(folder, "res/layout");
  fs.mkdirSync(out, { recursive: true });
  const drawable = join(folder, "res/drawable");
  fs.mkdirSync(drawable, { recursive: true });
  for (const [key, xml] of shapes)
    fs.writeFileSync(join(drawable, key + ".xml"), xml, { flag: "wx" });
  fs.writeFileSync(
    join(folder, "positions.tsv"),
    [...layouts.keys()].map((name) => [name, ...offset(name)].join("\t") + "\n").join(""),
    { flag: "wx" },
  );
  for (const [name, xml] of layouts)
    fs.writeFileSync(join(out, name + ".xml"), xml, { flag: "wx" });
} else {
  assert.equal(mode, "compare");
  await compare(resolve(folder), resolve(tools));
}
