import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSheets, supportedFacts, unresolvedSections } from "./provenance.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const probe = {
  components: [{
    root: {
      id: "example",
      unresolvedStyle: [{ syntax: "class", text: "sample" }],
      style: [{ from: { location: { file: "irrelevant.css" } } }],
    },
  }],
};

test("two named sheets keep the winning color file even when node style names another file", () => {
  const sheets = [
    { file: "early.css", css: ".sample { color: #111111 }\n" },
    { file: "late.css", css: ".sample { color: #222222 }\n" },
  ];
  const winner = supportedFacts(readSheets(probe, sheets))[0];
  assert.equal(winner.fields.declarations.value, "#222222");
  assert.equal(winner.location.file, "late.css");
  assert.notEqual(winner.location.file, "irrelevant.css");
  const reversed = supportedFacts(readSheets(probe, sheets.toReversed()))[0];
  assert.equal(reversed.fields.declarations.value, "#111111");
  assert.equal(reversed.location.file, "early.css");
  const important = readSheets(probe, [
    { file: "early.css", css: ".sample { color: #111111 !important }\n" },
    { file: "late.css", css: ".sample { color: #222222 }\n" },
  ]);
  assert.equal(supportedFacts(important)[0].location.file, "early.css");
  assert.equal(supportedFacts(important)[0].fields.declarations.value, "#111111");
});

test("a missing sheet identity and a raw syntax error stay intact", () => {
  const unknown = supportedFacts(readSheets(probe, [{ css: ".sample { color: green }" }]))[0];
  assert.equal(Object.hasOwn(unknown.location, "file"), false);
  assert.deepEqual(unknown.diagnostics, [{ code: "unknown-origin", location: unknown.location }]);
  const blank = supportedFacts(readSheets(probe, [{ file: "   ", css: ".sample { color: green }" }]))[0];
  assert.equal(Object.hasOwn(blank.location, "file"), false);
  assert.equal(blank.diagnostics[0].code, "unknown-origin");
  assert.throws(() => readSheets(probe, [
    { file: "open.css", css: ".sample {" },
    { file: "close.css", css: "color: blue }" },
  ]), { name: "CssSyntaxError" });
});

test("an element selector section is an unresolved diagnostic and not an exact location", () => {
  const css = readFileSync(join(here, "../../run39-rule-fixtures/source/pkg/src/navigation-destination.css"), "utf8");
  const model = JSON.parse(readFileSync(join(here, "../../run39-rule-fixtures/evidence/models/navigation-destination-390.json"), "utf8"));
  const plan = readSheets(
    { components: [{ root: model.components[0].root }] },
    [{ file: model.files.find((file) => file.language === "css").path, css }],
  );
  const unresolved = unresolvedSections(plan);
  assert.ok(unresolved.length > 0);
  assert.equal(unresolved.some((item) => item === "unsupported selector or condition: a"), true);
  assert.equal(supportedFacts(plan).some((fact) => JSON.stringify(fact.fields).includes("margin-right")), false);
  assert.equal(supportedFacts(plan).some((fact) => fact.location?.file), false);
});
