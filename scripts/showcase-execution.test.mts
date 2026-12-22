import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { verifyApps } from "./lib/pagesApps.ts";
import { expandViewports } from "./build-pages-demo.mts";

test("an unknown project without retained inputs still requests both executions", async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "dui-pages-build-"));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const widths: string[] = [];
  const input = path.join(dir, "source-model.json");
  await expandViewports("future-project", input, dir, dir, 1, {}, async (_, args) => {
    assert.ok(args.includes("--execute") && args.includes("--all-screens"));
    widths.push(args[args.indexOf("--width") + 1]!);
    fs.writeFileSync(
      args[args.indexOf("--out") + 1]!,
      JSON.stringify({
        components: [],
        screens: [],
        environment: { scrollbar: { type: "overlay" } },
      }),
    );
    return {
      status: 0,
      stderr: "",
      stdout: JSON.stringify({
        screens: 1,
        execution: { executed: 0, unverified: 0, staticFallback: 1 },
      }),
    };
  });
  assert.deepEqual(widths, ["390", "1440"]);
  await assert.rejects(
    expandViewports("future-project", input, dir, dir, 1, {}, async () => ({
      status: 0,
      stderr: "",
      stdout: '{"screens":1}',
    })),
    /Invalid Pages execution diagnostics/,
  );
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
