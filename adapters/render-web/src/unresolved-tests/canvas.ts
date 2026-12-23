import { controlClipping } from "../control-clipping.js";
import assert from "node:assert/strict";
import { type Json } from "../cells.js";
import { ChromeCdp } from "../chrome.js";
import { decodePng, sample } from "../png.js";
import { location, declaration, text, fixtureModel, resolvedBackground, openModel } from "./kit.js";
import type { labelsPageTests } from "./labels.js";

export async function canvasTests(
  cdp: ChromeCdp,
  scratch: string,
  labelsPageTestsShared: Awaited<ReturnType<typeof labelsPageTests>>,
) {
  const { input } = labelsPageTestsShared;

  const canvasModel = fixtureModel(resolvedBackground);
  canvasModel.components[0].root.style = [
    ...(canvasModel.components[0].root.style ?? []).filter(
      (entry: Json) => entry.property !== "width",
    ),
    declaration("width", { kind: "length", value: 800, unit: "px" }),
  ];
  canvasModel.components[0].root.children = [
    {
      kind: "element",
      id: "unrenderable-canvas",
      tag: "canvas",
      props: {
        width: { kind: "literal", value: "420" },
        height: { kind: "literal", value: "180" },
        "data-dui-canvas-status": { kind: "literal", value: "unrenderable" },
        "data-dui-canvas-reason": { kind: "literal", value: "canvas drawing not rasterized" },
      },
      style: [declaration("display", { kind: "keyword", value: "block" })],
      children: [text("canvas-fallback", "fallback content")],
      location,
    },
    {
      kind: "element",
      id: "laid-out-canvas",
      tag: "canvas",
      props: {
        "data-dui-canvas-status": { kind: "literal", value: "unrenderable" },
        "data-dui-canvas-width": { kind: "literal", value: "686" },
        "data-dui-canvas-height": { kind: "literal", value: "320" },
      },
      style: [declaration("display", { kind: "keyword", value: "block" })],
      location,
    },
    {
      kind: "element",
      id: "zoomed-canvas",
      tag: "canvas",
      props: {
        "data-dui-canvas-status": { kind: "literal", value: "unrenderable" },
        "data-dui-canvas-width": { kind: "literal", value: "343" },
        "data-dui-canvas-height": { kind: "literal", value: "160" },
      },
      style: [
        declaration("display", { kind: "keyword", value: "block" }),
        declaration("zoom", { kind: "number", value: 2 }),
      ],
      location,
    },
  ];
  const canvasPage = await openModel(cdp, scratch, "unrenderable-canvas", canvasModel, input);
  const canvasBoxes = (await cdp.evaluate(
    canvasPage.page,
    `(() => [...document.querySelectorAll('[data-dui-node$="-canvas"]')].map((element) => {
        const rect = element.getBoundingClientRect();
        return {
          node: element.dataset.duiNode,
          placeholder: element.classList.contains('dui-placeholder'),
          label: element.getAttribute('aria-label'),
          reason: element.getAttribute('aria-description'),
          text: element.textContent,
          width: rect.width,
          height: rect.height,
        };
      }))()`,
  )) as Json[];
  assert.deepEqual(
    canvasBoxes.map((box) => [box.node, box.placeholder, box.width, box.height]),
    [
      ["unrenderable-canvas", true, 420, 180],
      ["laid-out-canvas", true, 686, 320],
      ["zoomed-canvas", true, 686, 320],
    ],
    `an unrenderable canvas is a placeholder of its own box: ${JSON.stringify(canvasBoxes)}`,
  );
  assert.equal(canvasBoxes[0].label, "Unknown placeholder: canvas");
  assert.equal(canvasBoxes[0].reason, "unrenderable (canvas drawing not rasterized)");
  assert.ok(
    !String(canvasBoxes[0].text).includes("fallback content"),
    "canvas fallback content is never painted",
  );
  await cdp.closePage(canvasPage.page);
  // Compare a direct browser drawing with an independently encoded frame.
  const frameCommands = [
    ["set", "fillStyle", "#357"],
    ["fillRect", 0, 0, 96, 60],
    ["save"],
    ["beginPath"],
    ["rect", 10, 0, 30, 50],
    ["clip"],
    ["clearRect", 0, 0, 96, 60],
    ["restore"],
    ["setTransform", 1, 0, 0, 1, 20, 10],
    ["setLineDash", 4, 2],
    ["beginPath"],
    ["arc", 20, 15, 12, 0, Math.PI * 2],
    ["stroke"],
    ["path2D"],
    ["rect", 4, 1, 5, 9],
    ["fillPath"],
    ["stroke"],
    ["set", "font", "12px sans-serif"],
    ["fillText", "D", 0, 0],
  ];
  canvasModel.components[0].root.children = [
    frameCommands,
    [...frameCommands, ["drawImage", "remote", 0, 0]],
    [...frameCommands, ["set", "filter", "url(x)"]],
    [...frameCommands, ["save"]],
    [...frameCommands, ["constructor"]],
    [...frameCommands, ["set", "__proto__", 0]],
    [...frameCommands, ["lineTo", "1", 0]],
    [...frameCommands, ["set", "lineWidth", false]],
  ].map((commands, index) => ({
    kind: "element",
    tag: "canvas",
    id: "frame-" + index,
    location,
    props: {
      width: { kind: "literal", value: "96" },
      height: { kind: "literal", value: "60" },
      "data-dui-canvas-status": { kind: "literal", value: "recorded" },
      "data-dui-canvas-frame": {
        kind: "literal",
        value: { version: 1, width: 96, height: 60, commands },
      },
    },
  }));
  const sprite = {
    version: 2,
    width: 8,
    height: 8,
    commands: [
      [
        "gradient",
        "fillStyle",
        "radial",
        [4, 4, 0, 4, 4, 5],
        [
          [0, "red"],
          [1, "blue"],
        ],
      ],
      ["fillRect", 0, 0, 8, 8],
    ],
  };
  const paintCommands = [
    [
      "gradient",
      "fillStyle",
      "linear",
      [0, 0, 0, 60],
      [
        [0, "#842"],
        [1, "#f80"],
      ],
    ],
    ["fillRect", 0, 0, 96, 60],
    ["setTransform", 1, 0, 0, 1, 8, 4],
    [
      "gradient",
      "strokeStyle",
      "conic",
      [0, 24, 12],
      [
        [0, "red"],
        [1, "green"],
      ],
    ],
    ["strokeRect", 0, 0, 48, 24],
    ["drawImage", sprite, 2, 2],
    ["drawImage", sprite, 4, 10, 16, 16],
    ["drawImage", sprite, 0, 0, 4, 4, 32, 16, 24, 24],
  ];
  const invalidPaint = [
    ["gradient", "fillStyle", "linear", [0, 1, 2, 3], [[2, "red"]]],
    ["gradient", "fillStyle", "radial", [0, 0, -1, 4, 4, 5], []],
    ["gradient", "strokeStyle", "conic", [0, 0, 0], [[0, "var(--color)"]]],
    ["gradient", "__proto__", "linear", [0, 1, 2, 3], []],
    ["drawImage", { ...sprite, commands: paintCommands }, 0, 0],
    ["drawImage", { ...sprite, width: 4096, height: 1024 }, 0, 0],
    ["drawImage", "https://example.invalid/image", 0, 0],
  ];
  const paintModel = structuredClone(canvasModel);
  paintModel.components[0].root.children.forEach((child: unknown, index: number) => {
    const el = child as (typeof canvasModel.components)[0]["root"];
    Object.assign(el.props["data-dui-canvas-frame"].value as object, {
      version: 2,
      commands: index === 0 ? paintCommands : [...paintCommands, invalidPaint[index - 1]],
    });
  });
  const transparentFrame = (id: string, commands: unknown[]): Json => ({
    kind: "element",
    tag: "canvas",
    id,
    location,
    props: {
      width: { kind: "literal", value: "96" },
      height: { kind: "literal", value: "60" },
      "data-dui-canvas-status": { kind: "literal", value: "recorded" },
      "data-dui-canvas-frame": {
        kind: "literal",
        value: { version: 1, width: 96, height: 60, commands },
      },
    },
    style: [
      declaration("position", { kind: "keyword", value: "absolute" }),
      declaration("left", { kind: "length", value: 0, unit: "px" }),
      declaration("top", { kind: "length", value: 0, unit: "px" }),
    ],
  });
  const transparentModel = fixtureModel(resolvedBackground);
  transparentModel.components[0].root.children = [
    {
      kind: "element",
      id: "transparent-backing",
      tag: "div",
      location,
      style: [
        declaration("position", { kind: "keyword", value: "absolute" }),
        declaration("left", { kind: "length", value: 0, unit: "px" }),
        declaration("top", { kind: "length", value: 0, unit: "px" }),
        declaration("width", { kind: "length", value: 96, unit: "px" }),
        declaration("height", { kind: "length", value: 60, unit: "px" }),
        declaration("background", { kind: "color", value: "#c00000" }),
      ],
    },
    transparentFrame("transparent-empty", []),
    transparentFrame("transparent-clears", [
      ["setTransform", 2, 0, 0, 2, 0, 0],
      ["clearRect", 0, 0, 48, 30],
      ["save"],
      ["setTransform", 2, 0, 0, 2, 6, 8],
      ["clearRect", 0, 0, 48, 30],
      ["restore"],
      ["setTransform", 1, 0, 0, 1, 0, 0],
    ]),
    transparentFrame("transparent-clip", [
      ["save"],
      ["beginPath"],
      ["rect", 4, 4, 20, 20],
      ["clip"],
    ]),
  ];
  for (const [width, height] of [
    [390, 844],
    [1440, 920],
  ]) {
    const replay = await openModel(cdp, scratch, "canvas-frame-" + width, canvasModel, {
      ...input,
      width,
      height,
    });
    const parity = await cdp.evaluate(
      replay.page,
      `(() => {
        const ref=document.createElement("canvas");
        ref.width=96;ref.height=60;
        const c=ref.getContext("2d");
        c.fillStyle="#357";c.fillRect(0,0,96,60);c.save();c.beginPath();c.rect(10,0,30,50);
        c.clip();c.clearRect(0,0,96,60);c.restore();c.translate(20,10);c.setLineDash([4,2]);
        c.beginPath();c.arc(20,15,12,0,Math.PI*2);c.stroke();const sub=new Path2D();sub.rect(4,1,5,9);c.fill(sub);
        c.arc(30,20,5,NaN,NaN);c.stroke();c.font="12px sans-serif";c.fillText("D",0,0);
        const canvas=document.querySelector('canvas[data-dui-node="frame-0"]');
        return [canvas?.toDataURL()===ref.toDataURL(),document.querySelectorAll('.dui-placeholder[data-dui-node^="frame-"]').length];
      })()`,
    );
    assert.deepEqual(parity, [true, 7]);
    const paint = await openModel(cdp, scratch, "canvas-paints-" + width, paintModel, {
      ...input,
      width,
      height,
    });
    const compared = await cdp.evaluate(
      paint.page,
      `(() => {
        const ref=document.createElement("canvas");
        ref.width=96;ref.height=60;
        const c=ref.getContext("2d");
        const g=c.createLinearGradient(0,0,0,60);
        g.addColorStop(0,"#842");g.addColorStop(1,"#f80");c.fillStyle=g;c.fillRect(0,0,96,60);
        c.translate(8,4);
        const ring=c.createConicGradient(0,24,12);
        ring.addColorStop(0,"red");ring.addColorStop(1,"green");c.strokeStyle=ring;c.strokeRect(0,0,48,24);
        const source=new OffscreenCanvas(8,8), ink=source.getContext("2d");
        const dot=ink.createRadialGradient(4,4,0,4,4,5);
        dot.addColorStop(0,"red");dot.addColorStop(1,"blue");ink.fillStyle=dot;ink.fillRect(0,0,8,8);
        c.drawImage(source,2,2);c.drawImage(source,4,10,16,16);c.drawImage(source,0,0,4,4,32,16,24,24);
        const canvas=document.querySelector('canvas[data-dui-node="frame-0"]');
        return [canvas?.toDataURL()===ref.toDataURL(),document.querySelectorAll('.dui-placeholder[data-dui-node^="frame-"]').length];
      })()`,
    );
    assert.deepEqual(compared, [true, 7]);
    await cdp.closePage(paint.page);

    const transparent = await openModel(
      cdp,
      scratch,
      "canvas-transparent-" + width,
      transparentModel,
      {
        ...input,
        width,
        height,
      },
    );
    await cdp.send(
      "Emulation.setDeviceMetricsOverride",
      {
        width,
        height,
        deviceScaleFactor: 1,
        mobile: false,
        screenWidth: width,
        screenHeight: height,
      },
      transparent.page.sessionId,
    );
    const transparency = (await cdp.evaluate(
      transparent.page,
      `(() => {
        const ref=document.createElement("canvas");
        ref.width=96;ref.height=60;
        const frames=[...document.querySelectorAll('canvas[data-dui-node^="transparent-"]')];
        return {
          transparent: frames.map((canvas) => canvas.toDataURL() === ref.toDataURL()),
          canvases: frames.length,
          placeholders: document.querySelectorAll('.dui-placeholder[data-dui-node^="transparent-"]').length,
        };
      })()`,
    )) as Json;
    assert.deepEqual(transparency, {
      transparent: [true, true, true],
      canvases: 3,
      placeholders: 0,
    });
    const transparentShot = decodePng(await cdp.screenshot(transparent.page));
    assert.deepEqual(
      sample(transparentShot, 24, 24),
      [192, 0, 0, 255],
      `transparent recorded canvases must reveal the backing at viewport ${width}`,
    );
    await cdp.closePage(transparent.page);

    const edges = await cdp.evaluate(
      replay.page,
      `((clip) => {
        const ancestor=document.createElement("div");
        ancestor.style.cssText="position:relative;width:100px;height:40px;overflow:hidden;border:1px solid;";
        document.body.replaceChildren(ancestor);
        const button=document.createElement("button");
        button.style.cssText="display:block;box-sizing:border-box;width:80px;height:24px;margin-left:40px";
        ancestor.append(button);
        const clipped=clip(button);
        ancestor.style.overflow="auto";
        const scroll=clip(button);
        ancestor.style.overflow="hidden";
        button.style.marginLeft="0";
        const fits=clip(button);
        button.style.marginLeft="110px";
        return [clipped,scroll,fits,clip(button),document.documentElement.scrollWidth<=innerWidth];
      })(${controlClipping.toString()})`,
    );
    assert.deepEqual(edges, [{ left: 0, right: 20, top: 0, bottom: 0 }, null, null, null, true]);
    await cdp.closePage(replay.page);
  }
}
