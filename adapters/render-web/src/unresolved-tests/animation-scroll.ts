import { settleStyleAnimations } from "../style-animations.js";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { adapterRoot, type Json } from "../cells.js";
import { ChromeCdp } from "../chrome.js";
import { baseModel, decl, keyword, length, type SceneNode } from "../fixturelib.js";
import { location, declaration, openModel } from "./kit.js";

// App stylesheets loaded at the executed origin declare CSS transitions and animations. A
// capture shows their settled end state, the way a page looks once it has settled, so two
// renders of the same model measure the same boxes and colours. dui's own motion records are
// plain Web Animations with fixture-controlled time and are never finished by this step.
export function styleAnimationSettleTest(): void {
  const scratch = mkdtempSync(join(tmpdir(), "dui-render-web-style-animations-"));
  try {
    const served = join(scratch, "served");
    mkdirSync(join(served, "assets"), { recursive: true });
    writeFileSync(
      join(served, "assets/motion.css"),
      [
        ".moving-transition{display:block;height:20px;width:200px !important;",
        "background-color:rgba(0, 0, 255, 0.15);",
        "transition:width 600s linear,background-color 600s linear}",
        "@keyframes grow{from{width:20px}to{width:150px}}",
        ".moving-finite{display:block;height:20px;width:20px;animation:grow 600s linear forwards}",
        "@keyframes pulse{from{width:30px}to{width:90px}}",
        ".moving-infinite{display:block;height:20px;width:30px;animation:pulse 1s linear infinite}",
        // A scroll-driven animation has no clock; it follows the capture's scroll position.
        "@keyframes slide{from{width:40px}to{width:160px}}",
        ".moving-scroll{display:block;height:20px;width:10px;animation:slide linear both;",
        "animation-timeline:scroll(root)}",
        ".tall{display:block;height:3000px}",
        ".dui-motion{display:block;height:20px}",
      ].join("\n"),
    );
    const element = (id: string, className: string, style: Json[] = []): Json => ({
      kind: "element",
      id,
      tag: "div",
      props: { class: { kind: "literal", value: className } },
      style,
      children: [],
      location,
    });
    const model: Json = {
      schemaVersion: 1,
      extractor: { name: "render-web-test", version: "0" },
      files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
      components: [
        {
          id: "root",
          name: "root",
          location,
          root: {
            kind: "element",
            id: "moving-root",
            tag: "main",
            children: [
              {
                kind: "element",
                id: "moving-sheet",
                tag: "link",
                props: {
                  rel: { kind: "literal", value: "stylesheet" },
                  href: { kind: "literal", value: "/assets/motion.css" },
                },
                children: [],
                location,
              },
              element("moving-transition", "moving-transition", [
                declaration("width", { kind: "length", value: 10, unit: "px" }),
              ]),
              element("moving-finite", "moving-finite"),
              element("moving-infinite", "moving-infinite"),
              element("dui-motion", "dui-motion"),
              element("moving-scroll", "moving-scroll"),
              element("tall", "tall"),
            ],
            location,
          },
        },
      ],
      motion: [
        {
          id: "dui-motion-record",
          target: "dui-motion",
          property: "width",
          trigger: { kind: "gesture" },
          from: { kind: "length", value: 40, unit: "px" },
          to: { kind: "length", value: 120, unit: "px" },
          durationMs: 1000,
          easing: { kind: "linear" },
          location,
        },
      ],
      executedDocument: {
        url: "https://dui.local/moving",
        servedRoot: pathToFileURL(`${served}/`).href,
      },
    };
    const modelPath = join(scratch, "model.json");
    writeFileSync(modelPath, JSON.stringify(model));
    const render = (name: string) => {
      const boxes = join(scratch, `${name}.boxes.json`);
      const png = join(scratch, `${name}.png`);
      const stdout = execFileSync(
        process.execPath,
        [
          resolve(adapterRoot, "dist/render-model.js"),
          "--model",
          modelPath,
          "--component",
          "root",
          "--width",
          "390",
          "--height",
          "844",
          "--out",
          png,
          "--boxes-out",
          boxes,
        ],
        { encoding: "utf8" },
      );
      const report = JSON.parse(stdout.trim().split("\n").at(-1) ?? "{}") as Json;
      return { report, boxesText: readFileSync(boxes, "utf8"), png: readFileSync(png) };
    };
    const first = render("first");
    const second = render("second");
    const boxes = new Map<string, Json>(
      (JSON.parse(first.boxesText) as Json[]).map((box) => [String(box.id), box]),
    );
    const transition = boxes.get("moving-transition");
    assert.ok(
      first.report.styleAnimations.finishedTransitions >= 1,
      `the fixture starts a stylesheet transition: ${JSON.stringify(first.report)}`,
    );
    assert.equal(transition?.width, 200, JSON.stringify(transition));
    assert.equal(transition?.background.color, "rgba(0, 0, 255, 0.15)", JSON.stringify(transition));
    assert.equal(boxes.get("moving-finite")?.width, 150, "a finite CSS animation ends filled");
    assert.ok(first.report.styleAnimations.finishedAnimations >= 1, JSON.stringify(first.report));
    const infinite = boxes.get("moving-infinite");
    assert.equal(infinite?.width, 30, "an infinite CSS animation is held at its start time");
    assert.equal(infinite?.styleAnimation, "unresolved", JSON.stringify(infinite));
    assert.deepEqual(first.report.styleAnimations.unresolved, [
      {
        node: "moving-infinite",
        pseudoElement: null,
        animationName: "pulse",
        reason: "infinite CSS animation has no settled end state; shown at its start time",
      },
    ]);
    assert.equal(first.report.styleAnimations.running, 0, JSON.stringify(first.report));
    assert.equal(first.report.styleAnimations.mode, "finish-finite-hold-infinite-at-zero");
    assert.equal(first.report.styleAnimations.heldAtStart, 1);
    assert.equal(first.report.styleAnimations.failed, 0);
    const scroll = boxes.get("moving-scroll");
    assert.equal(scroll?.width, 40, "a scroll-driven animation shows its state at scroll 0");
    assert.notEqual(scroll?.styleAnimation, "unresolved", JSON.stringify(scroll));
    assert.equal(
      boxes.get("dui-motion")?.width,
      40,
      "dui's own motion record keeps its fixture-controlled time",
    );
    assert.equal(second.boxesText, first.boxesText, "two renders measure identical boxes");
    assert.deepEqual(second.report.styleAnimations, first.report.styleAnimations);
    assert.ok(second.png.equals(first.png), "two renders paint identical pixels");
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

export async function referenceStyleAnimationTest(cdp: ChromeCdp, scratch: string) {
  const file = join(scratch, "reference-animations.html");
  writeFileSync(
    file,
    `<!doctype html><style>
    @keyframes rotate { from { transform: rotate(0deg) } to { transform: rotate(90deg) } }
    @keyframes expand { from { width: 10px } to { width: 80px } }
    #loop{width:32px;height:32px;animation:rotate 2s infinite linear}
    #once{animation:expand 10s linear forwards}
    </style><div data-dui-node="original" id="loop"></div><div id="once"></div>`,
  );
  const page = await cdp.page(390, 844, "light");
  try {
    await cdp.navigate(page, pathToFileURL(file).href);
    const result = await cdp.evaluate(
      page,
      `(async()=>{
      const loop=document.querySelector("#loop"), once=document.querySelector("#once");
      const motion=loop.getAnimations()[0]; motion.currentTime=1000;
      const report=await (${settleStyleAnimations.toString()})();
      await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));
      return [report.mode,report.heldAtStart,report.failed,report.running,
        report.unresolved[0]?.node,loop.hasAttribute("data-dui-style-animation"),
        motion.currentTime,motion.playState,loop.getBoundingClientRect().width,once.offsetWidth];
    })()`,
      true,
    );
    assert.deepEqual(result, [
      "finish-finite-hold-infinite-at-zero",
      1,
      0,
      0,
      null,
      false,
      0,
      "paused",
      32,
      80,
    ]);
  } finally {
    await cdp.closePage(page);
  }
}

export async function elementScrollTest(cdp: ChromeCdp, scratch: string): Promise<void> {
  const box = (id: string, changes: Json = {}): SceneNode => ({
    id,
    props: {
      "data-dui-layout-read": "unknown",
      "data-dui-scroll-left": "60",
      "data-dui-scroll-top": "100",
      "data-dui-scroll-max-left": "200",
      "data-dui-scroll-max-top": "160",
      ...changes,
    },
    style: [
      decl("width", length(120)),
      decl("height", length(80)),
      decl("overflowX", keyword("hidden")),
      decl("overflowY", keyword("hidden")),
    ],
    children: [
      { id: id + "-child", style: [decl("width", length(320)), decl("height", length(240))] },
    ],
  });
  const image = `asset-${"a".repeat(64)}.svg`;
  writeFileSync(
    join(scratch, image),
    '<svg xmlns="http://www.w3.org/2000/svg" width="320" height="240"></svg>',
  );
  const model = baseModel({
    id: "root",
    children: [
      box("matched"),
      {
        ...box("intrinsic"),
        children: [
          {
            id: "loaded-image",
            tag: "img",
            props: { assetSrc: image, alt: "" },
            style: [decl("display", keyword("block"))],
          },
        ],
      },
      box("mismatch", { "data-dui-scroll-max-left": "201" }),
      box("unmarked", { "data-dui-layout-read": "known", "data-dui-scroll-status": "restored" }),
      box("fractional", { "data-dui-scroll-left": "60.25" }),
    ],
  });
  model.executedDocument = {
    url: "https://example.test/",
    servedRoot: pathToFileURL(scratch + "/").href,
  };
  model.diagnostics = [{ code: "layout-read-unknown", message: "Element position unverified." }];
  const { page } = await openModel(cdp, scratch, "element-scroll", model, {
    assetBaseUrl: pathToFileURL(scratch + "/").href,
    unresolvedLabels: false,
  });
  const observed = await cdp.evaluate(
    page,
    `window.__duiRenderSettled.then(() => {
    const position = id => {
      const el = document.querySelector('[data-dui-node="' + id + '"]');
      return [el.scrollLeft, el.scrollTop, el.dataset.duiScrollStatus ?? null];
    };
    return [
      position("matched"), position("intrinsic"), position("mismatch"), position("unmarked"), position("fractional"),
      document.querySelectorAll(".dui-unverified-screen").length, window.scrollY
    ];
  })`,
    true,
  );
  assert.deepEqual(observed, [
    [60, 100, "restored"],
    [60, 100, "restored"],
    [0, 0, "unresolved"],
    [0, 0, null],
    [0, 0, "unresolved"],
    1,
    0,
  ]);
  await cdp.closePage(page);
}
