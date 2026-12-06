import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cp, mkdtemp, readFile, realpath, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

interface Page {
  path: string;
  heading: string;
  next: string;
}

interface Report {
  output: string;
  snapshot: { projectRoot: string };
  screenDiscovery: { sources: Record<string, { kind: string; from?: string }> };
  cells: {
    path: string;
    width: number;
    status: string;
    image?: string;
    observation: { renderTree: { tag: string; text: string }[] };
  }[];
}

interface Graph {
  edges: { source: string; target: string; kind: string; observedWidths?: number[] }[];
}

const astroToolchain = process.argv[2];
assert.ok(astroToolchain, "Pass the path to an installed Astro toolchain (see web-frameworks.yml)");
const repo = resolve(import.meta.dirname, "..");
const fixtures = resolve(repo, "fixtures/web-frameworks");
const dui = resolve(import.meta.dirname, "../target/debug/dui");
const temp = await mkdtemp(join(tmpdir(), "dui-web-frameworks-"));
const widths = [375, 1280];
const pngSignature = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);

try {
  // Keep SvelteKit's optional TypeScript peer isolated from dui's own compiler.
  await cp(join(fixtures, "package.json"), join(temp, "package.json"));
  await cp(join(fixtures, "package-lock.json"), join(temp, "package-lock.json"));
  execFileSync("npm", ["ci", "--no-audit", "--no-fund"], { cwd: temp, stdio: "inherit" });
  await symlink(
    resolve(temp, "node_modules/@typescript/typescript6"),
    join(temp, "node_modules/typescript"),
    "dir",
  );
  await cp(join(fixtures, "screen.css"), join(temp, "screen.css"));
  for (const name of ["vue", "preact", "sveltekit", "astro"]) {
    const app = join(temp, name);
    await cp(join(fixtures, name), app, { recursive: true });
    await writeFile(
      join(app, "package.json"),
      JSON.stringify({ name, private: true, type: "module" }),
    );
    const modules = resolve(name === "astro" ? astroToolchain : temp, "node_modules");
    await symlink(modules, join(app, "node_modules"), "dir");
    const builder = name === "astro" ? "astro" : "vite";
    execFileSync(join(modules, ".bin", builder), ["build"], {
      cwd: app,
      stdio: "inherit",
      env: { ...process.env, ASTRO_TELEMETRY_DISABLED: "1" },
    });
    const buildDir = name === "sveltekit" ? "build" : "dist";
    const report: Report = JSON.parse(
      execFileSync(dui, ["map", app, "--build-dir", buildDir, "--capture"], {
        encoding: "utf8",
        maxBuffer: 16 * 1024 * 1024,
        env: { ...process.env, HOME: temp },
      }),
    );
    const pages: Page[] = JSON.parse(await readFile(join(app, "pages.json"), "utf8"));
    const graph: Graph = JSON.parse(await readFile(join(report.output, "graph.json"), "utf8"));
    assert.equal(report.snapshot.projectRoot, await realpath(app));
    assert.equal(report.screenDiscovery.sources["/"]?.kind, "entry");
    assert.equal(report.cells.length, pages.length * widths.length, name);
    const digests = new Set<string>();
    for (const page of pages) {
      const edge = graph.edges.find(
        (e) =>
          e.kind === "linksTo" &&
          e.source === "route:" + page.path &&
          e.target === "route:" + page.next,
      );
      assert.deepEqual(edge?.observedWidths, widths, `${name}: ${page.path} -> ${page.next}`);
      if (page.next !== "/") {
        const source = report.screenDiscovery.sources[page.next];
        assert.equal(source?.kind, "anchor");
        assert.equal(source?.from, page.path);
      }
      for (const width of widths) {
        const label = `${name} ${page.path} at ${width}px`;
        const cell = report.cells.find((c) => c.path === page.path && c.width === width);
        assert.equal(cell?.status, "verified", label);
        assert.ok(
          cell?.observation.renderTree.some((n) => n.tag === "h1" && n.text === page.heading),
          label,
        );
        assert.ok(cell.image, label);
        const png = await readFile(join(report.output, cell.image));
        assert.ok(png.subarray(0, 8).equals(pngSignature), label);
        assert.equal(png.readUInt32BE(16), width, label);
        assert.ok(png.readUInt32BE(20) > 0, label);
        digests.add(createHash("sha256").update(png).digest("hex"));
      }
    }
    assert.equal(digests.size, report.cells.length, `${name}: expected distinct screen captures`);
    if (name === "vue") {
      const sourceReport = JSON.parse(
        execFileSync(dui, ["map", app], {
          encoding: "utf8",
          maxBuffer: 16 * 1024 * 1024,
          env: { ...process.env, HOME: temp },
        }),
      );
      assert.equal(sourceReport.vueSourceModel?.screens, pages.length, "vue source screens");
      const sourceModelPath = join(sourceReport.output, "source-model.json");
      const sourceModel = JSON.parse(await readFile(sourceModelPath, "utf8"));
      assert.ok(sourceModel.builtCssCascade?.rules?.length, "vue built CSS cascade evidence");
      assert.ok(
        sourceModel.files.some(
          (file: { language: string; path: string }) =>
            file.language === "css" && file.path.startsWith("dist/assets/"),
        ),
        "built stylesheet provenance",
      );
      const home = sourceModel.screens.find((screen: { route?: string }) => screen.route === "/");
      assert.ok(home?.component, "vue home route component");
      const nights = sourceModel.screens.find(
        (screen: { route?: string }) => screen.route === "/nights",
      );
      assert.ok(nights?.component, "vue route uses the declared path rather than its name");
      assert.ok(
        !sourceModel.screens.some((screen: { route?: string }) => screen.route === "/nights/"),
        "vue route name trailing punctuation is not part of the declared path",
      );
      const expandedPath = join(temp, "vue-expanded.json");
      execFileSync(
        dui,
        [
          "expand",
          sourceModelPath,
          "--component",
          home.component,
          "--width",
          "1280",
          "--height",
          "900",
          "--out",
          expandedPath,
        ],
        { encoding: "utf8", maxBuffer: 16 * 1024 * 1024 },
      );
      const expanded = JSON.parse(await readFile(expandedPath, "utf8"));
      const nodes: any[] = [];
      JSON.stringify(expanded, (_key, value) => {
        if (value?.kind) nodes.push(value);
        return value;
      });
      const main = nodes.find((node) => node.tag === "main");
      assert.ok(main, "expanded vue main element");
      assert.equal(main.classEvidence?.closed, true, "static and evaluable Vue classes are closed");
      assert.deepEqual(
        main.classEvidence?.classes?.map((entry: { name: string }) => entry.name).sort(),
        ["fixture-active", "fixture-padded", "fixture-shell"],
        "Vue class evidence",
      );
      const probe = nodes.find((node) => node.tag === "output");
      assert.ok(probe, "expanded vue runtime class probe");
      assert.equal(
        probe.classEvidence?.closed,
        false,
        "a non-literal Vue class expression stays open instead of being emulated",
      );
      assert.deepEqual(
        probe.classEvidence?.classes ?? [],
        [],
        "an opaque Vue class expression contributes no static class facts",
      );
      const style = new Map<string, any>(main.style?.map((part: any) => [part.property, part]));
      assert.deepEqual(style.get("maxWidth")?.value, { kind: "length", value: 30, unit: "rem" });
      assert.deepEqual(style.get("paddingTop")?.value, { kind: "length", value: 2, unit: "rem" });
      assert.deepEqual(style.get("paddingStart")?.value, {
        kind: "length",
        value: 1.5,
        unit: "rem",
      });
      for (const part of main.style ?? []) {
        assert.notEqual(
          part.from?.syntax,
          "class",
          "class syntax must not emulate stylesheet values",
        );
      }
    }
    if (process.env.DUI_WEB_EVIDENCE) {
      await cp(report.output, join(process.env.DUI_WEB_EVIDENCE, name), { recursive: true });
    }
    console.log(
      JSON.stringify({
        framework: name,
        pages: pages.length,
        captures: report.cells.length,
        widths,
      }),
    );
  }
} finally {
  await rm(temp, { recursive: true, force: true });
}
