import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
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
  assert.equal(model.environment?.scrollbar, undefined);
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
  // The export of the product showcase ships these two pictures, and stops without them.
  const pictures = ["tea.svg", "rice.svg"];
  for (const name of pictures)
    copyFileSync(join("examples/locale-products/public", name), join(project, name));
  for (const name of ["index", "about"]) {
    writeFileSync(
      join(project, name + ".html"),
      `<!doctype html><html><head><link rel="stylesheet" href="app.css"></head><body><main><a href="about.html">About</a><button class="narrow">Menu</button><button class="wide">Full navigation</button>${pictures.map((name) => `<img src="/${name}" alt="">`).join("")}</main></body></html>`,
    );
  }
  writeFileSync(
    join(project, "app.css"),
    ".wide { display:none } @media(min-width:800px) { .wide { display:block } .narrow { display:none } }",
  );
  const run = (args: string[]) =>
    JSON.parse(execFileSync(bin, args, { env: { ...process.env, HOME: home }, encoding: "utf8" }));
  const runDir = run(["map", project]).output;
  const read = (dir: string, file: string) => JSON.parse(readFileSync(join(dir, file), "utf8"));
  const report = read(runDir, "report.json");
  const original = read(runDir, "graph.json");
  const routesByLocale = ["/", "/about.html"];
  const locales = ["en", "ko"];
  const renderTree = Array.from({ length: 10 }, (_, i) => ({
    id: String(i),
    tag: "div",
    rect: { x: 0, y: i, width: 10, height: 1 },
  }));
  report.locales = locales;
  report.screenDiscovery = {
    ...report.screenDiscovery,
    routeStates: { rows: routesByLocale.map((path) => ({ path })) },
  };
  report.cells = routesByLocale.flatMap((path, index) =>
    [390, 1440].map((width) => ({
      path,
      width,
      locale: locales[index],
      status: "unverified",
      observation: { renderTree },
    })),
  );
  writeFileSync(join(runDir, "report.json"), JSON.stringify(report));
  const dest = join(root, "locale-products");
  process.env.DUI_BIN = bin;
  const { exportCapturedModel } = await import("./build-pages-demo.mts");
  assert.deepEqual(await exportCapturedModel(runDir, dest, home), { cells: 4, verified: 0 });
  const graph = read(dest, "graph.json");
  assert.deepEqual(graph.nodes, original.nodes);
  assert.deepEqual(graph.edges, original.edges);
  assert.deepEqual(graph.locales, locales);
  assert.deepEqual(graph.screenDiscovery, report.screenDiscovery);
  assert.equal(graph.expandedModel, "expanded-model.json");
  assert.deepEqual(
    graph.cells.map((c: { locale: string }) => c.locale),
    ["en", "en", "ko", "ko"],
  );
  assert.deepEqual(graph.cells[0].renderTree, renderTree);
  assert.equal(graph.sourceInputs, undefined);
  assert.equal(readdirSync(dest).filter((name) => /^asset-.*\.svg$/.test(name)).length, 2);
  for (const name of ["snapshot.json", "browserless-next", "source-inputs.json"])
    assert(!readdirSync(dest).includes(name));
  assert.deepEqual(graph.viewportModels, [
    { width: 390, height: 844, expandedModel: "expanded-model.json" },
    { width: 1440, height: 920, expandedModel: "expanded-model-1440x920.json" },
  ]);
  for (const [width, height, hidden] of [
    [390, 844, 1],
    [1440, 920, 0],
  ] as const) {
    const member = graph.viewportModels.find(
      (m: { width: number; height: number }) => m.width === width && m.height === height,
    );
    const expanded = read(dest, member.expandedModel);
    assert.equal(expanded.environment.scrollbar.type, "overlay");
    assert.equal(expanded.screens.length, 2);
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
