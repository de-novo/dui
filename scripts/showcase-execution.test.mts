import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { verifyApps } from "./lib/pagesApps.ts";
import { viewportExecution } from "./lib/pagesExecution.ts";

test("Pages requires retained Next inputs or a compiled Vite entry for the selected build", (t) => {
  const run = fs.mkdtempSync(path.join(os.tmpdir(), "dui-pages-build-"));
  t.after(() => fs.rmSync(run, { recursive: true, force: true }));
  const next = { kind: "next-dev" } as const;
  const vite = { kind: "vite-preview", directory: path.join(run, "dist") } as const;
  fs.mkdirSync(path.join(vite.directory, "assets"), { recursive: true });
  fs.writeFileSync(path.join(vite.directory, "index.html"), "");
  fs.writeFileSync(path.join(run, "source-inputs.json"), "{}");
  assert.equal(viewportExecution(next, run), false);
  fs.writeFileSync(path.join(run, "snapshot.json"), "{}");
  assert.equal(viewportExecution(next, run), false);
  fs.mkdirSync(path.join(run, "browserless-next"));
  assert.equal(viewportExecution(next, run), true);
  assert.equal(viewportExecution(vite, run), false);
  fs.writeFileSync(path.join(vite.directory, "assets", "main.js"), "export {}");
  assert.equal(viewportExecution(vite, run), true);
  assert.equal(viewportExecution(undefined, run), false);
});

test("Pages checks every executed root and the integration list in its own route", () => {
  const screens = Array.from({ length: 12 }, (_, i) => ({
    component: String(i),
    route: i ? "/" + i : "/apps",
  }));
  const filter = {
    kind: "element",
    props: { role: { value: "combobox" }, "aria-expanded": { value: "false" } },
  };
  const list = {
    kind: "text",
    parts: ["Here's a list of your apps for the integration!", ...Array(15).fill("Connect")].map(
      (value) => ({ kind: "literal", value }),
    ),
  };
  const components = screens.map(({ component }) => ({
    id: component,
    root: {
      kind: "element",
      location: { file: "browserless-dom-abc.json" },
      children: [filter, filter, list],
    },
  }));
  const model = { screens, components };
  verifyApps(model, "fixture");
  components[1]!.root.location.file = "static.tsx";
  assert.throws(() => verifyApps(model, "fixture"), /static fallback/);
  components[1]!.root.location.file = "browserless-dom-abc.json";
  filter.props["aria-expanded"].value = "true";
  assert.throws(() => verifyApps(model, "fixture"), /filters/);
  filter.props["aria-expanded"].value = "false";
  components[0]!.root.children = [filter, filter, { ...list, parts: list.parts.slice(0, 1) }];
  assert.throws(() => verifyApps(model, "fixture"), /integrations/);
});
