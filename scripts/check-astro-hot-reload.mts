// Verify the document body and both disclosure states before and after a source-only edit.
import assert from "node:assert/strict";
import { execFileSync, spawn, type ChildProcess } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";

import { withGpuiChromium, gpuiViewports } from "./verify-gpui-viewer.mts";
import { openFixture, nodes, text, layoutBoxes } from "./gpui-fixture.mts";

const root = resolve(import.meta.dirname, "..");
const binary = resolve(process.env.DUI_BIN ?? join(root, "target/debug/dui"));
const stage = mkdtempSync(join(tmpdir(), "dui-astro-hot-"));
const project = join(stage, "project");
const home = join(stage, "home");
mkdirSync(join(project, "src/pages"), { recursive: true });
mkdirSync(join(project, "dist"), { recursive: true });
writeFileSync(join(project, "package.json"), JSON.stringify({ dependencies: { astro: "^7.0.0" } }));
const sourcePath = join(project, "src/pages/index.astro");
const disclosures =
  "<details><summary>More</summary><p>Initially concealed</p></details><details open><summary>Note</summary><blockquote><p>Initially shown</p></blockquote></details>";
const pageSource = `---
const title = "Astro mounted regression";
---
<html>
  <head><title>{title}</title></head>
  <body>
    <main>
      <h1>
        Mingalaba
      </h1>
      <p>Updated <time>Friday</time> at <em>noon</em> <strong>UTC</strong>, note<sup>2</sup>.</p>
      ${disclosures}
      <table><tr><th>Plan</th></tr><tr><td>mounted cell</td></tr></table>
    </main>
  </body>
</html>
`;
writeFileSync(sourcePath, pageSource);
writeFileSync(
  join(project, "dist/index.html"),
  `<!doctype html><html><head><title>Astro mounted regression</title></head><body><main><h1>Mingalaba</h1><p>Updated <time>Friday</time> at <em>noon</em> <strong>UTC</strong>, note<sup>2</sup>.</p>${disclosures}<table><tr><th>Plan</th></tr><tr><td>mounted cell</td></tr></table></main></body></html>`,
);

const env = { ...process.env, HOME: home, DUI_CHROMIUM: "/absent" };
let server: ChildProcess | undefined;
try {
  const mapped = JSON.parse(
    execFileSync(binary, ["map", project], { env, encoding: "utf8", maxBuffer: 20 * 1024 * 1024 }),
  ) as { output: string };
  const archive = mapped.output;
  assert.ok(readFileSync(join(archive, "astro-source-state.json"), "utf8").includes("Mingalaba"));
  const model = JSON.parse(readFileSync(join(archive, "source-model.json"), "utf8")) as {
    screens?: { id: string; component: string }[];
  };
  const graph = JSON.parse(readFileSync(join(archive, "graph.json"), "utf8")) as {
    nodes: { id: string; kind: string; component?: string }[];
  };
  const screens = model.screens ?? [];
  for (const screen of screens) {
    assert.ok(
      graph.nodes.some(
        (node) =>
          node.kind === "screen" && node.id === screen.id && node.component === screen.component,
      ),
      "live model screen identity must match the mounted archive node",
    );
  }
  const serialized = JSON.stringify(model);
  assert.ok(serialized.includes("mounted cell"), "table content is materialized");
  assert.ok(screens.some((screen) => screen.id === "route:/"));

  server = spawn(binary, ["serve", archive], { env, stdio: ["ignore", "pipe", "ignore"] });
  const url = await new Promise<string>((done, fail) => {
    const timer = setTimeout(() => fail(Error("dui serve timed out")), 10_000);
    createInterface({ input: server!.stdout! }).on("line", (line) => {
      const match = line.match(/http:\/\/127\.0\.0\.1:\d+/);
      if (match) {
        clearTimeout(timer);
        done(match[0]);
      }
    });
  });

  await withGpuiChromium(gpuiViewports[0], async (page) => {
    const marker = "Mingalaba mounted save marker";
    const revisions = new Map<number, number>();
    for (const heading of ["Mingalaba", marker]) {
      if (heading === marker) writeFileSync(sourcePath, pageSource.replace("Mingalaba", marker));
      for (const { width, height } of gpuiViewports) {
        const read = await openFixture(page, url, "route:/", width, height);
        const { model, root, execution } = await read(heading);
        if (heading === marker) assert.ok(execution.modelRevision > revisions.get(width)!);
        revisions.set(width, execution.modelRevision);
        const body = nodes(root, "main")[0];
        assert.ok(body, "missing main content");
        assert.equal(text(nodes(body, "h1")[0]).trim(), heading);
        assert.equal(text(nodes(body, "td")[0]), "mounted cell");
        assert.equal(
          text(nodes(body, "p")[0]).replace(/\s+/g, " ").trim(),
          "Updated Friday at noon UTC, note2.",
        );
        assert.doesNotMatch(text(body), /\[html\]|stale static-build content/);
        const boxes = layoutBoxes(binary, stage, model, width, height);
        const visible = boxes
          .filter((box) => box.visible)
          .flatMap((box) => box.textLines.map((line) => line.text))
          .join(" ")
          .replace(/\s+/g, " ");
        assert.ok(visible.includes(heading), visible);
        assert.ok(visible.includes("mounted cell"), visible);
        const details = nodes(body, "details");
        assert.deepEqual(
          details.map((el) => [
            Object.hasOwn(el.props ?? {}, "open"),
            text(nodes(el, "summary")[0]),
          ]),
          [
            [false, "More"],
            [true, "Note"],
          ],
        );
        assert.equal(text(nodes(details[0], "p")[0]), "Initially concealed");
        assert.equal(text(nodes(details[1], "blockquote")[0]), "Initially shown");
        assert.ok(visible.includes("Initially shown"), visible);
        assert.ok(!visible.includes("Initially concealed"), visible);
      }
    }
  });
  console.log(JSON.stringify({ ok: true, documentBody: true, sourceInvalidation: true }));
} finally {
  server?.kill("SIGTERM");
  rmSync(stage, { recursive: true, force: true });
}
