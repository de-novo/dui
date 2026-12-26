// Reference scroll geometry is measured independently from Rust's supplied progress.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { ChromeCdp } from "../../../adapters/render-web/src/chrome.ts";
import { records, sizes } from "./proof.mjs";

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
    const animation = target.getAnimations()[0];
    const timeline = animation?.timeline;
    samples.push({
      offset: parent.scrollTop,
      opacity: Number(style.opacity),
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
const html = join(out, "timeline.html");
fs.writeFileSync(
  html,
  "<!doctype html><meta charset=utf-8><style></style><div class=parent><div class=child></div></div>",
);
const browser = await ChromeCdp.launch();
try {
  for (const [w, h] of sizes) {
    for (const { family, phase, css, samples, animations, notes } of rows) {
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
        observations.push({ ...id, actual });
        assert.deepEqual([actual.height, actual.content], [100, 300]);
        assert.deepEqual(
          actual.samples.map((s) => s.offset),
          [0, 50, 100, 150, 200],
        );
        if (["present", "wrong", "no-range"].includes(phase)) {
          assert.equal(animations.length, 1);
          assert.equal(samples.length, 5);
          for (const [i, s] of actual.samples.entries()) {
            const model = samples[i];
            assert.equal(s.offset, model.offset);
            assert.equal(s.name, "--Read");
            assert.equal(s.source, "parent");
            assert.equal(s.subject, family === "scroll" ? null : "child");
            assert.equal(s.axis, "y");
            assert.ok(
              s.current?.endsWith("%") &&
                Math.abs(parseFloat(s.current) / 100 - model.progress) < 1e-6,
            );
            assert.ok(Math.abs(s.opacity - model.opacity) < 1e-6);
          }
        } else {
          assert.deepEqual(animations, []);
          assert.deepEqual(samples, []);
          assert.match(notes, /Open/);
          // Chrome can account for non-auto insets. The converter leaves them open.
          if (phase !== "inset")
            assert.ok(actual.samples.every((s) => s.opacity === 0.2));
        }
      } catch (error) {
        failures.push({ ...id, error: String(error) });
      } finally {
        await browser.closePage(page);
      }
    }
  }
} finally {
  fs.writeFileSync(
    join(out, "timeline.json"),
    JSON.stringify({ rows, observations, failures }, null, 2) + "\n",
  );
  await browser.close();
}
assert.deepEqual(failures, []);
