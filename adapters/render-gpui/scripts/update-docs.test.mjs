import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";

import { repoRoot } from "./cells.mjs";
import { PARTS, replaceParts, updateDocs } from "./update-docs.mjs";

const part = (name, body) => `<!-- gpui-column:${name}:start -->\n${body}\n<!-- gpui-column:${name}:end -->`;
const outside = (text) => text.replace(/<!-- gpui-column:(\w+):start -->[\s\S]*?<!-- gpui-column:\1:end -->/g, "");

test("only the text between the markers changes", () => {
  const text = `# Title\n\nwritten by people\n${part("status", "old")}\nmore people\n${part("results", "old\n| a |")}\ntail\n`;
  const once = replaceParts(text, { status: "new", results: "| b |" });
  assert.equal(outside(once), outside(text));
  assert.match(once, /status:start -->\nnew\n<!--/);
  assert.equal(replaceParts(once, { status: "new", results: "| b |" }), once);
});

test("a missing or doubled marker fails", () => {
  assert.throws(() => replaceParts("no markers", { status: "x" }), /needs one <!-- gpui-column:status:start -->/);
  assert.throws(() => replaceParts(`${part("status", "a")}${part("status", "b")}`, { status: "x" }), /needs one/);
});

test("the documents are written once: a second run changes nothing outside or inside", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "gpui-docs-"));
  fs.mkdirSync(path.join(root, "rules/render"), { recursive: true });
  fs.copyFileSync(path.join(repoRoot, "rules/render/gpui.json"), path.join(root, "rules/render/gpui.json"));
  const documents = ["en", "ko", "zh-CN"].map((language) => path.join("docs", language, "render-gpui.md"));
  for (const file of documents) {
    fs.mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    const stale = PARTS.map((name) => part(name, "stale")).join("\nwritten by people\n");
    fs.writeFileSync(path.join(root, file), `# Doc\n\nkept as it is\n${stale}\nend\n`);
  }
  const before = documents.map((file) => fs.readFileSync(path.join(root, file), "utf8"));
  assert.equal(updateDocs({ root }).stale.length, 3);
  const after = documents.map((file) => fs.readFileSync(path.join(root, file), "utf8"));
  after.forEach((text, at) => assert.equal(outside(text), outside(before[at])));
  assert.deepEqual(updateDocs({ root, check: true }).stale, []);
  assert.deepEqual(updateDocs({ root }).stale, []);
  fs.rmSync(root, { recursive: true, force: true });
});
