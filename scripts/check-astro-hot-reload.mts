// Astro static models must mount document body content, not an `[html]` placeholder, and a
// source save must invalidate the unchanged static dist in the same mounted card.
import assert from "node:assert/strict";
import { execFileSync, spawn, type ChildProcess } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { withChromiumPage } from "./chromium-page.mts";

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
    components?: { root?: unknown }[];
  };
  const graph = JSON.parse(readFileSync(join(archive, "graph.json"), "utf8")) as {
    nodes: { id: string; kind: string; component?: string }[];
  };
  const screens = (model as { screens?: { id: string; component: string }[] }).screens ?? [];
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
  assert.ok(!serialized.includes('"tag":"html"'), "document root stays structural");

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

  await withChromiumPage(async (page) => {
    const ev = async <T,>(expression: string) =>
      (
        (await page.call("Runtime.evaluate", {
          expression,
          returnByValue: true,
          awaitPromise: true,
        })) as { result: { value: T } }
      ).result.value;
    const openViewer = async (width: number, height: number) => {
      const target = new URL(url);
      target.searchParams.set("view", "overview");
      target.searchParams.set("screen", "route:/");
      target.searchParams.set("width", String(width));
      target.searchParams.set("height", String(height));
      await page.call("Emulation.setDeviceMetricsOverride", {
        width,
        height,
        deviceScaleFactor: 1,
        mobile: width < 600,
      });
      await page.call("Page.navigate", { url: String(target) });
    };
    const cardText = () =>
      ev<string>(`(() => {
        const cards=[...document.querySelectorAll('.screen-card,.mobile-deck-card')];
        const card=cards.find(c=>c.dataset.selected==='true'||c.classList.contains('selected'))??cards[0];
        const frame=card?.querySelector('.approximate-model-content');
        const shadow=frame?.shadowRoot;
        return shadow?[...shadow.children].filter(el=>el.tagName!=='STYLE').map(el=>el.textContent).join(' ').replace(/\\s+/g,' ').trim():'';
      })()`);
    const waitText = async (needle: string, timeout = 8000) => {
      const start = performance.now();
      for (;;) {
        const text = await cardText();
        if (text.includes(needle)) return text;
        if (performance.now() - start > timeout) {
          const dom = await ev<string>(`(() => {
            const cards=[...document.querySelectorAll('.screen-card,.mobile-deck-card')];
            const card=cards[0];
            const frame=card?.querySelector('.approximate-model-content');
            return JSON.stringify({
              url:location.href,ready:document.readyState,cards:cards.length,
              body:document.body.innerText.slice(0,300),card:card?.outerHTML.slice(0,500),
              frame:frame?.outerHTML.slice(0,300),shadowText:frame?.shadowRoot?.textContent?.slice(0,500),shadow:(()=>{const html=frame?.shadowRoot?.innerHTML??'';const at=html.indexOf('Mingalaba');return html.slice(Math.max(0,at-80),at+500)||html.slice(0,500)})()
            });
          })()`);
          throw Error(`missing ${needle}; card text was ${text.slice(0, 300)}; dom ${dom}`);
        }
        await new Promise((resolve) => setTimeout(resolve, 40));
      }
    };

    for (const [width, height] of [
      [390, 844],
      [1440, 920],
    ] as const) {
      await openViewer(width, height);
      const initial = await waitText("Mingalaba");
      assert.ok(initial.includes("mounted cell"), initial);
      assert.ok(initial.includes("Updated Friday at noon UTC, note2."), initial);
      assert.ok(!initial.includes("[html]"), initial);
      const disclosure = await ev<string[]>(`(() => {
        const root = document.querySelector('.approximate-model-content')?.shadowRoot;
        return [...root.querySelectorAll('details')].map(el => [
          el.open, el.querySelector('summary')?.textContent,
          el.querySelector('p')?.checkVisibility({contentVisibilityAuto: true}),
          el.querySelector('blockquote p')?.textContent ?? ''
        ].join('|'));
      })()`);
      assert.deepEqual(disclosure, ["false|More|false|", "true|Note|true|Initially shown"]);
    }

    writeFileSync(sourcePath, pageSource.replace("Mingalaba", "Mingalaba mounted save marker"));
    const desktopHot = await waitText("Mingalaba mounted save marker");
    assert.ok(desktopHot.includes("mounted cell"), desktopHot);
    await openViewer(390, 844);
    const mobileHot = await waitText("Mingalaba mounted save marker");
    for (const hot of [desktopHot, mobileHot]) {
      assert.ok(hot.includes("mounted cell"), hot);
      assert.ok(!hot.includes("[html]"), hot);
      assert.ok(
        !hot.includes("stale static-build content"),
        "an exactly correlated text edit must not fall back to the stale-source placeholder",
      );
    }
  });
  console.log(
    JSON.stringify({ ok: true, mountedDocumentBody: true, mountedSourceInvalidation: true }),
  );
} finally {
  server?.kill("SIGTERM");
  rmSync(stage, { recursive: true, force: true });
}
