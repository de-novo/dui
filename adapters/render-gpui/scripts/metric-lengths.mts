// Full-window SDK evidence. Only a complete replay may publish equivalent lengths.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { optionPath } from "./option-path.mts";
import { adapterRoot, drawInDui, option } from "./chrome-models.mjs";
import { compareBoxes, family, model, read, sizes, wrongFace } from "./metric-lengths/flutter.mts";
import {
  alternatives,
  effect,
  ready,
  restored,
  samePicture,
  type Node,
  type Report,
} from "./metric-lengths/proof.mts";
import { readPng } from "./png.mjs";
import { controlInputs, groups, steps, type Group } from "./metric-lengths/groups.mts";
import { host, publish, summarize, type Score } from "./metric-lengths/ledger.mts";
export { summarize };
import { proofsPath, valueWords } from "./platform-proofs.mjs";

function renders(
  dir: string,
  width: number,
  height: number,
  scale: number,
  environment: unknown,
  group: Group,
) {
  const picture = (name: string) => join(dir, name + ".png");
  const scheduled = new Set<string>();
  return {
    async batch(label: string, trees: Record<string, Node>) {
      const list = join(dir, label + ".tsv");
      const jobs = Object.entries(trees).map(([name, root]) => {
        assert.ok(!scheduled.has(name));
        scheduled.add(name);
        const file = join(dir, name + ".json");
        fs.writeFileSync(file, JSON.stringify({ ...model(root, group === steps), environment }));
        return [file, picture(name), width, height, scale, 1].join("\t");
      });
      fs.writeFileSync(list, jobs.join("\n") + "\n");
      await drawInDui(list);
    },
    report(name: string): Report {
      return read(picture(name) + ".json");
    },
    png(name: string) {
      return readPng(picture(name));
    },
  };
}

async function check(
  out: string,
  source: string,
  width: number,
  height: number,
  scale: number,
  group: Group,
) {
  const size = width + "x" + height;
  const native = join(source, size, group === steps ? "native" : "controls");
  const dir = join(out, size + "-" + scale, group.given);
  fs.mkdirSync(dir, { recursive: true });
  const { trees, environment } = controlInputs(group, native);
  const draw = renders(dir, width, height, scale, environment, group);
  const root = trees[group.given];
  const missing = wrongFace(root, "Absent metric proof face", group.id);
  const latin = wrongFace(root, "Roboto Mono", group.id);
  await draw.batch("controls", { ...trees, missing, latin });
  const given = draw.report(group.given);
  const base = draw.png(group.given);
  assert.deepEqual([base.width, base.height], [width * scale, height * scale]);
  for (const scene of [group.given, ...Object.values(group.controls).flat()]) {
    const report = draw.report(scene);
    ready(report);
    compareBoxes(report, native, scene, group === steps ? undefined : group.id);
    assert.deepEqual(report.fontUnits, given.fontUnits);
    samePicture(draw.png(scene), readPng(join(native, scene + "-" + scale + ".png")));
  }
  for (const name of ["missing", "latin"]) {
    const report = draw.report(name);
    assert.equal(
      report.fontUnits[group.id]?.unavailable,
      name === "missing" ? "missing face" : "missing metric glyph",
    );
    for (const property of Object.keys(group.controls))
      assert.throws(() => alternatives(root, property, report, family));
  }
  const scores: Score[] = [];
  for (const [property, [omitted, other]] of Object.entries(group.controls)) {
    if (group !== steps) {
      restored(draw.report(omitted), draw.report("omit-" + property));
      samePicture(draw.png(omitted), draw.png("omit-" + property));
    }
    const adjusted = draw.png(other);
    const omission = effect(base, draw.png(omitted));
    const difference = effect(base, adjusted);
    const direct = draw.report(other);
    if (group === steps) {
      assert.notDeepEqual(given.boxes, direct.boxes);
      assert.notDeepEqual(given.boxes, draw.report(omitted).boxes);
    }
    const same = alternatives(root, property, given, family);
    const changed = alternatives(trees[other], property, direct, family);
    const variants: Record<string, Node> = {};
    for (const item of same) variants[property + "-" + item.unit] = item.tree;
    for (const item of changed) variants[other + "-" + item.unit] = item.tree;
    await draw.batch(property, variants);
    for (const [index, { unit, value, cell, basis, original }] of same.entries()) {
      assert.equal(changed[index].unit, unit);
      assert.notEqual(changed[index].value, value);
      const equalName = property + "-" + unit;
      const variantName = other + "-" + unit;
      restored(given, draw.report(equalName));
      restored(direct, draw.report(variantName));
      samePicture(base, draw.png(equalName));
      samePicture(adjusted, draw.png(variantName));
      scores.push({
        width,
        height,
        scale,
        cell,
        basis,
        value,
        changed: changed[index].value,
        omission,
        difference,
        finding:
          "same picture as the proven " + group.picture + " (dark) with " + valueWords(original),
      });
    }
  }
  console.log(size, scale + "x", scores.length, "equivalent lengths and changed amounts verified");
  return scores;
}

export async function runMetrics() {
  const target = option("--host", host);
  const filter = option("--filter");
  if (process.argv.includes("--filter")) assert.ok(filter, "missing metric picture");
  const recording = process.argv.includes("--proofs");
  if (recording) assert.ok(!process.argv.includes("--filter"), "cannot publish a filtered run");
  for (const arg of process.argv.slice(2).filter((x) => x.startsWith("--"))) {
    assert.ok(
      [
        "--metric-lengths",
        "--filter",
        "--host",
        "--proofs",
        "--host-data",
        "--tool",
        "--out",
      ].includes(arg),
      "unknown metric option " + arg,
    );
  }
  if (target === "flutter-caret" || target === "flutter-focus") {
    const { execFileSync } = await import("node:child_process");
    execFileSync(
      "cargo",
      [
        "run",
        "--locked",
        "-q",
        "--manifest-path",
        join(adapterRoot, "../../tools/check/Cargo.toml"),
        "--example",
        "flutter-replay",
        "--",
        ...process.argv.slice(2),
      ],
      { stdio: "inherit" },
    );
    return;
  }
  if (target === "android-lengths") {
    const { check } = await import("./android-lengths/check.mts");
    return check();
  }
  const base = optionPath("--out", "target/metric-checks");
  fs.mkdirSync(base, { recursive: true });
  const out = fs.mkdtempSync(join(base, "proof-"));
  console.log("Metric proof directory", out);
  const file = option("--proofs");
  const destination = recording
    ? file && !file.startsWith("--")
      ? resolve(file)
      : proofsPath
    : undefined;
  if (target === "appkit-values" || target === "mac-catalyst-attributed-text") {
    const { apple, appleLedger, replayApple, catalyst, catalystLedger, replayCatalyst } =
      await import("./metric-lengths/apple.mts");
    const [manifest, replay, register] =
      target === catalyst.host
        ? ([catalyst, replayCatalyst, catalystLedger] as const)
        : ([apple, replayApple, appleLedger] as const);
    assert.ok(
      !filter || manifest.groups.some((g) => g.picture === filter),
      "unknown metric picture",
    );
    // A filtered report still verifies the complete SDK series before returning its subset.
    const rows = replay(out);
    const findings = register(rows, destination);
    const subset = Object.entries(findings).filter(
      ([, value]) => !filter || value.startsWith("same picture as the proven " + filter + " ("),
    );
    fs.writeFileSync(
      join(out, "equivalences.json"),
      JSON.stringify(Object.fromEntries(subset), null, 2) + "\n",
    );
    return;
  }
  assert.equal(target, host);
  const selected = groups.filter((g) => !filter || g.picture === filter);
  assert.ok(selected.length > 0, "unknown metric picture");
  const source = optionPath("--host-data", ".github/pr-evidence/flutter-metric-lengths");
  process.env.DUI_DRAW_FONTS = join(adapterRoot, "fonts");
  process.env.DUI_DRAW_BOXES = "1";
  process.env.DUI_DRAW_FONT_UNITS = "1";
  const scores: Score[] = [];
  for (const [w, h] of sizes)
    for (const scale of [1, 2])
      for (const group of selected) scores.push(...(await check(out, source, w, h, scale, group)));
  const findings = summarize(scores, selected);
  fs.writeFileSync(join(out, "scores.json"), JSON.stringify(scores, null, 2) + "\n");
  fs.writeFileSync(join(out, "equivalences.json"), JSON.stringify(findings, null, 2) + "\n");
  if (destination) publish(destination, findings);
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  if (process.argv[2] === "--fact-trees") {
    // native_map_tools.wasm uses the Node adapter's object handles and callbacks.
    const { factTree } = await import("./style-cases.mjs");
    const convert = factTree(process.argv[3] as Parameters<typeof factTree>[0]);
    const inputs: Parameters<typeof convert>[0][] = JSON.parse(fs.readFileSync(0, "utf8"));
    process.stdout.write(JSON.stringify(inputs.map((input) => convert(input))));
  } else await runMetrics();
}
