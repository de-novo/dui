import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { CONFINER, sha256 } from "./confined.mjs";
import { coreImageUses } from "./core-image-calls.mjs";
import { runRecipe } from "./core-image-pictures.mjs";
import { openCoreImageHost, representation, runCoreImage } from "./core-image-run.mjs";
import { typedTrees } from "./swift-ast.mjs";

const fixture = (name) => fileURLToPath(new URL(`../../fixtures/native-core-image/${name}`, import.meta.url));
const read = (name) => JSON.parse(readFileSync(fixture(name), "utf8"));
const rules = JSON.parse(readFileSync(new URL("../../rules/input/core-image.v1.json", import.meta.url), "utf8"));
const { cases } = read("drawings.json");
const NAMES = ["typed", "named", "parameters", "code", "steps", "applied", "moved", "masked", "bars", "plain", "state", "passedOn"];
const blur = "s:3App8PicturesC4blurSdvp";
const uses = (trees = read("calls.json"), values = {}) => Object.fromEntries(coreImageUses(trees, { platform: "macOS", values }).map((use, at) => [NAMES[at], use]));
const record = (name) => cases[name].commands[0].image.execution;
const dots = { kind: "image", name: "dots.png", bundle: "default" };
const images = { "default/dots.png": fixture("dots.png") };

test("a filter has the inputs the app sets, by property, by key and by dictionary", () => {
  const all = uses();
  assert.deepEqual(all.typed.programs, [{ function: "CISepiaTone", inputs: { inputImage: dots, inputIntensity: { kind: "float", values: [0.8] } } }]);
  assert.deepEqual(all.named.programs[0].inputs.inputCenter, { kind: "floatArray", values: [10, 4] });
  assert.deepEqual(all.parameters.programs[0].inputs.inputIntensity, { kind: "float", values: [1.5] });
  assert.deepEqual(all.code.programs[0].inputs, { inputMessage: { kind: "data", base64: "ZHVp" }, inputCorrectionLevel: { kind: "text", text: "Q" } });
  assert.deepEqual(all.masked.programs[0].inputs.inputColor0, { kind: "floatArray", values: [1, 1, 1, 1] });
});

test("methods of an image are filters that read the results before them", () => {
  const { programs } = uses().steps;
  assert.deepEqual(programs.map((program) => program.function), ["CIConstantColorGenerator", "CICrop", "CIAffineClamp", "CIGaussianBlur", "CICrop", "CISourceOverCompositing"]);
  assert.deepEqual(programs[4].inputs, { inputImage: { kind: "result", program: 3 }, inputRectangle: { kind: "extent", of: dots } });
  assert.deepEqual(programs[5].inputs, { inputImage: { kind: "result", program: 1 }, inputBackgroundImage: { kind: "result", program: 4 } });
});

test("what the running app decides stays open, with the key of a value that can be given", () => {
  const { state, passedOn } = uses();
  assert.deepEqual([state.programs, state.gaps[0].at], [[], blur]);
  assert.deepEqual(uses(undefined, { [blur]: 3 }).state.programs[0].inputs.inputRadius, { kind: "float", values: [3] });
  assert.match(passedOn.gaps[0].reason, /changes while the app runs/);
  assert.match(runRecipe({}, state, { appPlatform: "macOS" }).reason, /blur is state of the app/);
  assert.match(runRecipe({}, uses().typed, { appPlatform: "macOS" }).reason, /need the picture dots.png/);
});

test("the recorded pictures are the files that their records name", () => {
  assert.deepEqual(Object.keys(cases), NAMES.filter((name) => name !== "passedOn"));
  for (const name of Object.keys(cases)) {
    assert.equal(sha256(readFileSync(fixture(`asset-${record(name).sha256}.png`))), record(name).sha256, name);
    assert.deepEqual(representation(record(name)), cases[name], name);
  }
  const { commands, width, height } = representation(record("typed"), [100, 80], [10, 20, 88, 64]);
  assert.deepEqual([width, height, commands[0].x, commands[0].y, commands[0].width, commands[0].height], [100, 80, 10, 20, 88, 64]);
});

test("the rules name each symbol once and only filters and inputs of the system", () => {
  const usrs = [...rules.symbols.map(({ usr }) => usr), ...rules.open.flatMap((one) => one.usrs)];
  assert.equal(new Set(usrs).size, usrs.length);
  const filters = new Set(rules.filters);
  for (const name of [...Object.values(rules.makers), ...rules.symbols.flatMap(({ filter }) => filter ?? [])]) assert(filters.has(name), name);
});

test("the recorded tree is what the compiler of this Mac writes", { skip: !existsSync("/usr/bin/xcrun") }, () => {
  assert.deepEqual(uses(typedTrees({ sources: [fixture("calls.swift")], platform: "macOS" })), uses());
});

test("a recipe runs once, again only when it changed, and says why it cannot", { skip: !existsSync(CONFINER) }, () => {
  const host = openCoreImageHost();
  try {
    const run = (program, more, earlier) => runCoreImage(host, { appPlatform: "macOS", programs: [program], ...more }, earlier);
    const pixels = { function: "CIPixellate", inputs: { inputImage: { kind: "image", path: images["default/dots.png"] } } };
    const first = run(pixels);
    assert.equal(first.execution.programs[0].inputs.inputImage.sha256, sha256(readFileSync(fixture("dots.png"))));
    assert.equal(run(pixels, {}, first).reused, true);
    const other = run(pixels, { fromOrigin: true }, first);
    assert.equal(other.reused, undefined);
    assert.notEqual(other.execution.sha256, first.execution.sha256);
    assert.match(run(pixels, { appPlatform: "iOS" }, first).execution.unverified, /nobody compared/);
    const color = { kind: "floatArray", values: [1, 0, 0, 1] };
    assert.match(run({ function: "CIConstantColorGenerator", inputs: { inputColor: color } }).reason, /has no end/);
    assert.match(run({ function: "CINothing", inputs: {} }).reason, /no filter CINothing/);
    assert.match(run({ function: "CICrop", inputs: { inputOther: color } }).reason, /no input inputOther/);
    assert.match(run({ function: "CISepiaTone", inputs: { inputImage: color } }).reason, /not a picture/);
  } finally {
    host.close();
  }
});
