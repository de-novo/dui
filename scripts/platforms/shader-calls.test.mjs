import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { shaderUses } from "./shader-calls.mjs";
import { runUse } from "./shader-pictures.mjs";
import { typedTrees } from "./swift-ast.mjs";

const fixture = (name) => new URL(`../../fixtures/native-shaders/${name}`, import.meta.url);
const trees = JSON.parse(readFileSync(fixture("calls.json"), "utf8"));
const rules = JSON.parse(readFileSync(new URL("../../rules/input/shaders.v1.json", import.meta.url), "utf8"));
const app = "s:3App5LooksV";
const light = { colorScheme: "light" };
const uses = (values = {}, environment = light, platform = "macOS") => shaderUses(trees, { platform, environment, values });
const runs = (name, ...given) => uses(...given).find(({ programs }) => programs.some((one) => one.function === name));
const floats = (...values) => ({ kind: "float", values });

test("the compiler's symbols give each shader's function, library, arguments and target", () => {
  assert.deepEqual(runs("ramp").programs, [
    { effect: "color", function: "ramp", library: "default", arguments: [{ kind: "boundingRect" }], dithersColor: true },
  ]);
  const { target, programs } = runs("stamp");
  assert.equal(target, "style");
  assert.deepEqual(programs[0].arguments, [{ kind: "boundingRect" }, { kind: "image", name: "dots", bundle: "default" }]);
  const canvas = uses().filter((use) => use.target === "canvas");
  assert.deepEqual(canvas.map((use) => use.programs[0].effect), ["color", "distortion", "layer", "paint", "paint"]);
  assert.deepEqual(canvas.map(({ bounds }) => bounds), [undefined, undefined, undefined, [1, 2, 3, 4], undefined]);
});

test("effects on one view are one use in the order they run, without those that are off", () => {
  const { programs, gaps } = runs("glow", { [`${app}5phaseSdvp`]: 0.25 });
  assert.deepEqual(gaps, []);
  assert.deepEqual(programs, [
    { effect: "color", function: "glow", library: "default", arguments: [floats(3), floats(8, 4)] },
    { effect: "distortion", function: "wave", library: "default", arguments: [floats(0.25), floats(6, 14)], maxSampleOffset: [6, 0] },
  ]);
});

test("every kind of argument, with the platform's colors in the given appearance", () => {
  const values = { [`${app}3url10Foundation3URLVvp`]: "/a.metallib", [`${app}4data10Foundation4DataVvp`]: "/b" };
  const [all] = runs("all", values).programs;
  assert.equal(all.library, "url:/a.metallib");
  assert.deepEqual(all.arguments, [
    { kind: "floatArray", values: [1, -2.5, 3] },
    floats(3, 5),
    floats(5, 6),
    floats(1, 2, 3),
    floats(1, 2, 3, 4),
    { kind: "colorArray", colors: ["#ff383cff", "#808080ff"] },
    { kind: "color", color: "#ff383c80" },
  ]);
  assert.equal(runs("all", values, { colorScheme: "dark" }).programs[0].arguments[6].color, "#ff424580");
  assert.deepEqual(runs("all", values, light, "iOS").programs[0].arguments[0], all.arguments[0]);
  assert.match(uses(values, {}).flatMap(({ gaps }) => gaps).map(({ reason }) => reason).join(), /colorScheme/);
  assert.deepEqual(runs("raw", values).programs[0], { effect: "color", function: "raw", library: "data:/b", arguments: [{ kind: "data", path: "/b" }] });
});

test("what only the running app knows is a gap with the key that fills it", () => {
  const open = uses().flatMap(({ gaps }) => gaps);
  assert.deepEqual(open.filter(({ at }) => at?.startsWith(app)).map(({ at }) => at.slice(app.length)), [
    "5phaseSdvp",
    "3url10Foundation3URLVvp",
    "4data10Foundation4DataVvp",
  ]);
  const width = open.find(({ reason }) => /one of the running app/.test(reason));
  assert.deepEqual(runs("wide", { [width.at]: 120 }).programs[0].arguments, [floats(120)]);
  assert(open.some(({ reason }) => /changes while the app runs/.test(reason)));
  assert(open.some(({ reason }) => /given when the app runs/.test(reason)));
  assert(open.some(({ reason }) => /the app's own and takes the shader/.test(reason)));
});

test("a use without its library, pictures or content does not run and says so", () => {
  const given = { appPlatform: "iOS", libraries: { default: "/a.metal" }, width: 1, height: 1, scale: 1 };
  assert.match(runUse({}, runs("stamp"), given).reason, /the picture dots/);
  assert.match(runUse({}, runs("ramp"), given).reason, /a picture of the content/);
  assert.match(runUse({}, runs("checks"), { ...given, libraries: {} }).reason, /the library default/);
  assert.match(runUse({}, uses().find(({ gaps }) => gaps.length), given).reason, /state of the app/);
});

test("the rules name each symbol once", () => {
  const usrs = rules.symbols.map(({ usr }) => usr);
  assert.equal(new Set(usrs).size, usrs.length);
});

test("the recorded tree is what the compiler of this Mac writes", { skip: !existsSync("/usr/bin/xcrun") }, () => {
  const read = (platform) => typedTrees({ sources: [fileURLToPath(fixture("calls.swift"))], platform });
  const found = (given) => shaderUses(given, { platform: "macOS", environment: light });
  assert.deepEqual(found(read("macOS")), found(trees));
  assert.deepEqual(found(read("iOS")), found(trees));
});
