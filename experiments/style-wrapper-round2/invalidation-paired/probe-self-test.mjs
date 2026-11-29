// Headless Chrome check for computed color, painted heading, and the unrelated control.
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { probePage, pairChanged, supplementEdit, loadProbeTable, styleControlDocument, cardRenderersFromModel } from "./run.mjs";

const probeSource = probePage.toString();
const colorStart = probeSource.indexOf("function colorVisible");
const colorEnd = probeSource.indexOf("function unrelatedState");
const colorSource = probeSource.slice(colorStart, colorEnd);
if (colorStart < 0 || colorEnd < 0 || /innerHTML/.test(colorSource)) {
  console.error("color probe still reads markup");
  process.exit(1);
}

const probes = loadProbeTable();
const local = supplementEdit({ id: "local-style", file: "index.html", needle: "a", replacement: "b" }, probes, 1440, 0);
if (local.mode !== "color" || local.color !== "#b42318") {
  console.error("local-style was not a computed color probe", local);
  process.exit(1);
}
const unrelated = supplementEdit({ id: "unrelated", file: "examples.html", needle: "a", replacement: "b" }, probes, 390, 3);
if (unrelated.mode !== "unrelated" || unrelated.sentinel !== "Unrelated probe." || unrelated.color !== null) {
  console.error("unrelated probe was not target-and-home", unrelated);
  process.exit(1);
}

const changed = pairChanged(
  [
    { id: "/examples.html", markupHash: "a", headingText: "old", headingColor: "rgb(0, 0, 0)" },
    { id: "/", markupHash: "b", headingText: "home", headingColor: "rgb(1, 1, 1)" },
  ],
  [
    { id: "/", markupHash: "b", headingText: "home", headingColor: "rgb(1, 1, 1)" },
    { id: "/examples.html", markupHash: "c", headingText: "next", headingColor: "rgb(0, 0, 0)" },
  ],
);
if (changed.length !== 1 || changed[0].id !== "/examples.html") {
  console.error("changed cards were zipped by position", changed);
  process.exit(1);
}

const forwarded = Object.fromEntries(styleControlDocument().edits.map((edit) => [edit.id, edit]));
for (const id of ["local-style", "inherited-style", "shared-file", "unrelated"]) {
  if (!forwarded[id]?.expect || !forwarded[id]?.sentinel) {
    console.error("style edit dropped expect or sentinel", forwarded[id]);
    process.exit(1);
  }
}
if ("color" in forwarded.unrelated || forwarded["inherited-style"].color !== forwarded["inherited-style"].sentinel) {
  console.error("sentinel forwarding mismatched color", forwarded);
  process.exit(1);
}
if (forwarded["local-style"].expect !== "color" || forwarded.unrelated.expect !== "mounted-home-unchanged") {
  console.error("expect was not forwarded", forwarded);
  process.exit(1);
}

const zippedArrays = {
  cards: ["/", "/examples.html"],
  renderers: ["index.html#document", "examples.html#document"],
};
if (cardRenderersFromModel(zippedArrays) !== null) {
  console.error("parallel arrays became a card map");
  process.exit(1);
}
const namedOnly = { screens: [{ id: "route:/", component: "index.html#document" }] };
const namedPairs = cardRenderersFromModel(namedOnly);
if (!Array.isArray(namedPairs) || namedPairs.length !== 0) {
  console.error("screen id was rewritten into a card", namedPairs);
  process.exit(1);
}
const frozen = cardRenderersFromModel({
  screens: [
    { id: "route:/", name: "Home", route: "/", component: "index.html#document" },
    {
      id: "route:/examples.html#overlay:manifest-dialog",
      route: "/examples.html#overlay:manifest-dialog",
      component: "examples.html#dialog-manifest-dialog",
    },
  ],
});
if (
  JSON.stringify(frozen) !==
  JSON.stringify([
    { card: "/", renderer: "index.html#document" },
    { card: "/examples.html#overlay:manifest-dialog", renderer: "examples.html#dialog-manifest-dialog" },
  ])
) {
  console.error("frozen screen pairs were not kept", frozen);
  process.exit(1);
}
const conflict = cardRenderersFromModel({
  screens: [
    { route: "/", component: "index.html#document" },
    { route: "/", component: "other.html#document" },
  ],
});
if (conflict !== null) {
  console.error("conflicting routes stayed a map", conflict);
  process.exit(1);
}

const chrome = ["/usr/bin/google-chrome", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"].find((candidate) => fs.existsSync(candidate));
if (!chrome) {
  console.error("chrome missing; node checks passed");
  process.exit(2);
}

const dir = fs.mkdtempSync(path.join(os.tmpdir(), "invalidation-probe-"));
const htmlPath = path.join(dir, "probe.html");
const html = `<!doctype html><meta charset="utf-8"><title>probe</title><body><script>
const api = (${probeSource})();
api.selfTest();
</script>`;
fs.writeFileSync(htmlPath, html);
const run = spawnSync(chrome, ["--headless=new", "--disable-gpu", "--no-sandbox", "--window-size=1440,920", "--virtual-time-budget=2000", `--dump-dom`, htmlPath], {
  encoding: "utf8",
});
const dom = `${run.stdout}\n${run.stderr}`;
const match = dom.match(/data-probe="([^"]+)"/);
if (run.status !== 0 || !match) {
  console.error(dom);
  process.exit(1);
}
const payload = JSON.parse(match[1].replaceAll("&quot;", '"').replaceAll("&#39;", "'"));
if (!payload.ok) {
  console.error(JSON.stringify(payload));
  process.exit(1);
}
console.log(JSON.stringify({ ok: true, chrome, checks: payload.checks, normalized: payload.normalized }));
