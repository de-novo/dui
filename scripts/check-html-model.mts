import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync, mkdtempSync, readFileSync, rmSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const root = mkdtempSync(join(tmpdir(), "dui-html-model-"));
const home = join(root, "home");
try {
  execFileSync("cargo", ["build", "-p", "dui", "--locked"], { stdio: "inherit" });
  const bin = join(process.cwd(), "target/debug/dui");
  const mapped = JSON.parse(
    execFileSync(bin, ["map", "fixtures/html-source"], {
      env: { ...process.env, HOME: home },
      encoding: "utf8",
    }),
  ) as { output: string };
  const model = JSON.parse(readFileSync(join(mapped.output, "source-model.json"), "utf8"));
  const routes = new Set(model.screens.map((screen: { route?: string }) => screen.route));
  for (const route of ["/", "/about.html", "/#overlay:details-dialog"])
    assert.ok(routes.has(route), `route ${route}`);
  const json = JSON.stringify(model);
  assert.ok(json.includes('"tag":"img"'), "local image element");
  assert.ok(json.includes("assetSrc"), "archived local image reference");
  assert.ok(json.includes('"tag":"table"'), "semantic table");
  assert.ok(json.includes('"kind":"present"'), "dialog presentation edge");
  assert.ok(
    readdirSync(mapped.output).some((name) => name.startsWith("asset-") && name.endsWith(".png")),
    "content-addressed image asset",
  );
  const project = join(root, "dist");
  mkdirSync(project);
  for (const name of ["index", "about"]) {
    writeFileSync(
      join(project, name + ".html"),
      `<!doctype html><html><head><link rel="stylesheet" href="app.css"></head><body><main><a href="about.html">About</a><button class="narrow">Menu</button><button class="wide">Full navigation</button></main></body></html>`,
    );
  }
  writeFileSync(
    join(project, "app.css"),
    ".wide { display:none } @media(min-width:800px) { .wide { display:block } .narrow { display:none } }",
  );
  const run = (args: string[]) =>
    JSON.parse(execFileSync(bin, args, { env: { ...process.env, HOME: home }, encoding: "utf8" }));
  const input = join(run(["map", project]).output, "source-model.json");
  for (const [width, height, hidden] of [
    [390, 844, 1],
    [1440, 920, 0],
  ] as const) {
    const out = join(root, width + ".json");
    assert.equal(
      run([
        "expand",
        "--all-screens",
        input,
        "--width",
        String(width),
        "--height",
        String(height),
        "--out",
        out,
      ]).screens,
      2,
    );
    const expanded = JSON.parse(readFileSync(out, "utf8"));
    for (const component of expanded.components) {
      const buttons: boolean[] = [];
      JSON.stringify(component.root, (_key, node) => {
        if (node?.tag === "button")
          buttons.push(
            node.style.some(
              (d: { property: string; value: { value: string } }) =>
                d.property === "display" && d.value.value === "none",
            ),
          );
        return node;
      });
      assert.deepEqual(buttons, [hidden === 0, hidden === 1]);
    }
  }
  console.log("html source model fixture ok");
} finally {
  rmSync(root, { recursive: true, force: true });
}
