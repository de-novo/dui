import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { confined, sha256 } from "./confined.mjs";
import { canvasCommands, canvasPrograms, drawing, runShaders, sameRun } from "./shader-run.mjs";

const recorded = JSON.parse(readFileSync(new URL("../../fixtures/native-shaders/drawings.json", import.meta.url), "utf8"));
const record = (name) => recorded.cases[name].commands[0].image.execution;
const picture = (name) => readFileSync(new URL(`../../fixtures/native-shaders/asset-${record(name).sha256}.png`, import.meta.url));

test("a drawing of a shader stands around its element as far as the shader reads", () => {
  const views = Object.entries(recorded.cases).filter(([, one]) => one.replacesElement);
  assert.deepEqual(views.map(([name]) => name), ["color", "grouped", "distortion", "layer", "chain"]);
  for (const [name, expected] of views) assert.deepEqual(drawing(record(name)), expected, name);
  assert.deepEqual(recorded.cases.distortion.replacesElement, { x: -6, y: 0, width: 84, height: 40 });
  assert.equal(recorded.cases.distortion.width, 96);
});

test("the files of the fixtures are the pictures their records name", () => {
  for (const name of Object.keys(recorded.cases)) assert.equal(sha256(picture(name)), record(name).sha256, name);
});

test("SwiftUI runs a shader on each thing the content paints", () => {
  assert.equal(record("color").contentSha256.length, 3);
  assert.equal(record("grouped").contentSha256.length, 1);
  assert.notEqual(record("color").sha256, record("grouped").sha256);
  assert.equal(record("paint").contentSha256, undefined);
});

test("a shader in a canvas gets the bounds SwiftUI gives it there", () => {
  const values = (name) => record(name).programs[0].arguments.map((one) => one.values);
  assert.deepEqual(values("canvas-layer"), [[3], [0, 0, 0, 0]]);
  assert.deepEqual(values("canvas-paint")[0], [20, 10, 42, 20]);
  const paint = [{ effect: "paint", function: "f", arguments: [{ kind: "boundingRect" }] }, { effect: "paint", function: "g" }];
  assert.deepEqual(canvasPrograms(paint)[0].arguments, [{ kind: "float", values: [0, 0, 0, 0] }]);
  assert.equal(canvasPrograms(paint)[1].arguments, undefined);
});

test("a shader in a canvas is one picture among its commands, cut by the path it fills", () => {
  const [image, ...rest] = canvasCommands(record("canvas-distortion"));
  assert.deepEqual([image.op, image.x, image.y, image.width, image.height, rest.length], ["image", -6, 0, 96, 40, 0]);
  const path = { segments: [{ type: "move", x: 0, y: 0 }] };
  const commands = canvasCommands(record("canvas-paint"), path);
  assert.deepEqual(commands.map(({ op }) => op), ["save", "clip", "image", "restore"]);
  assert.equal(commands[1].path, path);
});

test("a picture is used again only when nothing that decides it changed", () => {
  const { sha256: _, ...planned } = record("distortion");
  assert(sameRun(record("distortion"), planned));
  for (const change of [
    { width: 85 },
    { scale: 3 },
    { timeMs: 300 },
    { contentSha256: [] },
    { tools: [] },
    { programs: [{ ...planned.programs[0], arguments: [{ kind: "float", values: [0.5] }] }] },
    { programs: [{ ...planned.programs[0], dithersColor: true }] },
    { programs: [{ ...planned.programs[0], librarySha256: "0".repeat(64) }] },
  ])
    assert(!sameRun(record("distortion"), { ...planned, ...change }), JSON.stringify(change));
});

const mac = existsSync("/usr/bin/sandbox-exec");

test("the sandbox keeps a run from the network, the user's files and other folders", { skip: !mac }, () => {
  const [folder, other] = ["dui-sandbox-", "dui-other-"].map((name) => realpathSync(mkdtempSync(join(tmpdir(), name))));
  try {
    const place = { folder, sdk: "" };
    writeFileSync(join(other, "secret"), "secret");
    writeFileSync(join(folder, "own"), "own");
    const refused = (command, ...args) => assert.match(confined(place, command, args) ?? "", /not permitted/, args.join(" "));
    assert.equal(confined(place, "/bin/cat", [join(folder, "own")]), null);
    assert.equal(confined(place, "/usr/bin/touch", [join(folder, "new")]), null);
    refused("/bin/cat", join(other, "secret"));
    refused("/bin/ls", "/Users");
    refused("/usr/bin/touch", join(other, "new"));
    refused("/usr/bin/nc", "-v", "-w", "1", "127.0.0.1", "9");
    assert.match(confined(place, "/bin/sleep", ["5"], 200), /did not end in 0.2 seconds/);
  } finally {
    for (const one of [folder, other]) rmSync(one, { recursive: true });
  }
});

test("a system without a sandbox runs nothing and says so", { skip: mac }, () => {
  assert.match(runShaders({}, {}).reason, /no sandbox-exec/);
});
