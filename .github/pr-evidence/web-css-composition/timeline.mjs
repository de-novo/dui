// Reference scroll geometry is measured independently from Rust's supplied progress.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { ChromeCdp } from "../../../adapters/render-web/src/chrome.ts";
import { records, sizes } from "./proof.mjs";
import {
  checkControl,
  checkEffect,
  checkOriginal,
  controls,
  endpoints,
} from "./timeline-checks.mjs";

async function observe(css, family) {
  document.querySelector("style").textContent = css;
  const parent = document.querySelector(".parent");
  const child = document.querySelector(".child");
  const target = family === "scope" ? parent : child;
  const settle = () =>
    new Promise((done) =>
      requestAnimationFrame(() =>
        requestAnimationFrame(() => requestAnimationFrame(done)),
      ),
    );
  await settle();
  const samples = [];
  for (const offset of [0, 50, 100, 150, 200]) {
    parent.scrollTop = offset;
    await settle();
    const style = getComputedStyle(target);
    const animations = target.getAnimations();
    const animation = animations[0];
    const timeline = animation?.timeline;
    samples.push({
      offset: parent.scrollTop,
      opacity: Number(style.opacity),
      count: animations.length,
      nullTimeline: timeline === null,
      animationTime: animation?.currentTime?.toString() ?? null,
      animation: style.animationName,
      direction: style.animationDirection,
      state: style.animationPlayState,
      fill: style.animationFillMode,
      delay: style.animationDelay,
      progress: animation?.effect?.getComputedTiming().progress ?? null,
      current: timeline?.currentTime?.toString() ?? null,
      driver: timeline?.constructor.name ?? null,
      source: timeline?.source?.className ?? null,
      subject: timeline?.subject?.className ?? null,
      axis: timeline?.axis ?? null,
      name: style.animationTimeline,
      start: style.animationRangeStart,
      end: style.animationRangeEnd,
    });
  }
  return {
    height: parent.clientHeight,
    content: parent.scrollHeight,
    scope: getComputedStyle(parent).timelineScope,
    samples,
  };
}

const out = resolve(process.argv[2]);
const rows = records(out, "motion.log", "timeline-input");
const pairs = records(out, "motion.log", "timeline-control");
const controlObservations = [];
const failures = [];
const observations = [];
const cases = [
  ["scroll", "case"],
  ["view", "inset"],
  ["scope", "blocked"],
];
assert.deepEqual(
  rows.map((r) => [r.family, r.phase]),
  cases.flatMap(([family, fallback]) =>
    ["present", "wrong", "no-range", "omitted", fallback].map((phase) => [
      family,
      phase,
    ]),
  ),
);
assert.deepEqual(
  pairs.map((r) => [r.family, r.phase]),
  cases.flatMap(([family]) => controls.map((phase) => [family, phase])),
);
for (const pair of pairs) {
  const omitted = rows.find(
    (r) => r.family === pair.family && r.phase === "omitted",
  );
  assert.ok(pair.css.startsWith(omitted.css));
}
const html = join(out, "timeline.html");
fs.writeFileSync(
  html,
  "<!doctype html><meta charset=utf-8><style></style><div class=parent><div class=child></div></div>",
);
const browser = await ChromeCdp.launch();
try {
  for (const [w, h] of sizes) {
    for (const row of [...rows, ...pairs]) {
      const { family, phase, css } = row;
      const page = await browser.page(w, h);
      const id = { w, family, phase };
      try {
        await browser.navigate(page, pathToFileURL(html).href);
        const args = [css, family].map((v) => JSON.stringify(v)).join(",");
        const actual = await browser.evaluate(
          page,
          "(" + observe.toString() + ")(" + args + ")",
          true,
        );
        const paired = controls.includes(phase);
        const observed = paired ? controlObservations : observations;
        observed.push({ ...id, actual });
        const frames = endpoints(
          rows.find((r) => r.family === family && r.phase === "present"),
        );
        if (paired) checkControl(row, actual, frames);
        else checkOriginal(row, actual, frames);
        checkEffect(row, actual);
      } catch (error) {
        failures.push({ ...id, error: String(error), stack: error.stack });
      } finally {
        await browser.closePage(page);
      }
    }
  }
} finally {
  fs.writeFileSync(
    join(out, "timeline.json"),
    JSON.stringify(
      { rows, observations, pairs, controlObservations, failures },
      null,
      2,
    ) + "\n",
  );
  await browser.close();
}
assert.deepEqual(failures, []);
