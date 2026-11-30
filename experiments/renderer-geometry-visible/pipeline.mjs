// Instrumented copy of experiments/renderer-geometry/reload.mjs.
// The original file is unchanged. This module never starts a browser.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, watch, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { performance } from "node:perf_hooks";

export const SCREENS = ["Alpha", "Beta"];
export const INITIAL_WIDTH = 80;
export const WARMUP_EDITS = [
  { screen: "Alpha", width: 81 },
  { screen: "Beta", width: 81 },
];
export const TIMED_EDITS = Array.from({ length: 21 }, (_, index) => ({
  index,
  screen: index % 2 === 0 ? "Alpha" : "Beta",
  width: 82 + Math.floor(index / 2),
}));

const TSX = (screen) => `export function ${screen}(){return <div id="box"/>}`;
const CSS = (width) => `#box{width:${width}px;height:24px}`;

export function svgFor(rect) {
  const [x, y, width, height] = rect;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 390 844"><rect x="${x}" y="${y}" width="${width}" height="${height}"/></svg>`;
}

function run(bin, args, input) {
  return execFileSync(bin, args, {
    input,
    maxBuffer: 8 * 1024 * 1024,
    stdio: ["pipe", "pipe", "pipe"],
  });
}

export function createProject(dui, renderer) {
  const project = mkdtempSync(join(tmpdir(), "dui-reload-visible-"));
  const state = {
    project,
    dui,
    renderer,
    dependencies: new Map(),
    cards: new Map(),
    contents: new Map(),
    widths: new Map(),
  };
  for (const screen of SCREENS) {
    writeFileSync(join(project, `${screen}.tsx`), TSX(screen));
    writeCss(state, screen, INITIAL_WIDTH);
    drawScreen(state, screen);
    state.widths.set(screen, INITIAL_WIDTH);
  }
  for (const files of state.dependencies.values()) {
    for (const file of files) state.contents.set(file, readFileSync(join(project, file)));
  }
  return state;
}

export function closeProject(state) {
  rmSync(state.project, { recursive: true, force: true });
}

export function writeCss(state, screen, width) {
  writeFileSync(join(state.project, `${screen}.css`), CSS(width));
}

export function drawScreen(state, screen) {
  const modelStarted = performance.now();
  const model = run(state.dui, ["model", state.project, `${screen}.tsx`, "--built-css", `${screen}.css`]);
  const modelMs = performance.now() - modelStarted;
  const layoutStarted = performance.now();
  const laid = run(state.renderer, [], model);
  const layoutMs = performance.now() - layoutStarted;
  const parsedModel = JSON.parse(model);
  state.dependencies.set(screen, new Set(parsedModel.files.map((file) => file.path)));
  const parsed = JSON.parse(laid);
  const rect = parsed.rect;
  const svg = svgFor(rect);
  state.cards.set(screen, svg);
  return {
    rect,
    svg,
    modelMs,
    layoutMs,
    id: parsed.id,
    unsupported: parsed.unsupported,
    unresolvedStyle: parsed.unresolvedStyle,
  };
}

export function watchChange(state, timeoutMs) {
  let watcher;
  let deadline;
  let settled = false;
  const event = new Promise((resolve, reject) => {
    const finish = (value) => {
      if (settled) return;
      settled = true;
      clearTimeout(deadline);
      resolve(value);
    };
    deadline = setTimeout(() => finish(null), timeoutMs);
    watcher = watch(state.project, (_event, file) => {
      const names = file ? [file] : [...state.contents.keys()];
      for (const name of names) {
        if (!state.contents.has(name)) continue;
        const current = readFileSync(join(state.project, name));
        if (current.equals(state.contents.get(name))) continue;
        state.contents.set(name, current);
        finish(name);
        return;
      }
    });
    watcher.on("error", (error) => {
      if (settled) return;
      settled = true;
      clearTimeout(deadline);
      reject(error);
    });
  });
  return {
    event,
    close() {
      clearTimeout(deadline);
      watcher.close();
    },
  };
}

export async function applyEdit(state, screen, width, timeoutMs = 5000) {
  const other = screen === "Alpha" ? "Beta" : "Alpha";
  const otherSvg = state.cards.get(other);
  const otherWidth = state.widths.get(other);
  const armed = watchChange(state, timeoutMs);
  const writeStarted = performance.now();
  try {
    writeCss(state, screen, width);
    const writeReturned = performance.now();
    const file = await armed.event;
    const watched = performance.now();
    if (file == null) throw Error(`no changed dependency within ${timeoutMs} ms`);
    const affected = SCREENS.filter((name) => state.dependencies.get(name).has(file));
    assert.deepEqual(affected, [screen]);
    const drawn = drawScreen(state, affected[0]);
    const replaced = performance.now();
    assert.deepEqual(drawn.rect, [0, 0, width, 24]);
    assert.equal(drawn.unsupported.length, 0);
    assert.equal(drawn.id, "box");
    assert.ok(state.cards.get(screen).includes(`width="${width}"`));
    assert.equal(state.cards.get(other), otherSvg);
    state.widths.set(screen, width);
    return {
      screen,
      width,
      other,
      otherWidth,
      watchFile: file,
      affected,
      otherSvgStable: true,
      rect: drawn.rect,
      svg: drawn.svg,
      otherSvg,
      writeCallMs: writeReturned - writeStarted,
      writeReturned,
      watchMs: watched - writeReturned,
      modelMs: drawn.modelMs,
      layoutMs: drawn.layoutMs,
      replacementMs: replaced - writeReturned,
      unresolvedStyle: drawn.unresolvedStyle,
    };
  } finally {
    armed.close();
  }
}
