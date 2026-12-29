import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { definingInput } from "../../adapters/native-map/inputs.mts";
import { convertCase, problemOf, readSurroundings, surroundingFiles, surroundingProofs } from "../../adapters/native-map/context-proof.mts";

const rules = JSON.parse(readFileSync(new URL("../../rules/input/native-surroundings.v1.json", import.meta.url), "utf8"));
const element = (platform, facts, around) => convertCase({ platform, facts, around })[0] ?? { style: [] };

test("every input that depends on its surroundings is proven with and without them", () => {
  const proofs = surroundingProofs();
  assert.deepEqual([...proofs].filter(([, problem]) => problem), []);
  const inputs = Object.entries(rules.platforms).flatMap(([platform, group]) => group.rules.flatMap((rule) => rule.inputs.map((input) => `${platform}\t${input}`)));
  assert.deepEqual(inputs.filter((input) => !proofs.has(input)), []);
  assert.equal(new Set(inputs).size, inputs.length);
});

test("the recorded results of the cases are up to date", () => {
  for (const name of surroundingFiles()) {
    const { platform, cases } = readSurroundings(name);
    for (const entry of cases) assert.deepEqual(convertCase({ platform, ...entry }), entry.gives, JSON.stringify(entry.facts));
  }
});

test("the screen gives its insets in physical pixels too, and the nearest fact wins", () => {
  const facts = [["widgets.SafeArea.top", true]];
  const top = (around) => element("Flutter", facts, around).style.find(([property]) => property === "paddingTop")?.[1].value;
  const pixels = [["dart:ui.FlutterView.padding", { top: 72 }], ["widgets.MediaQueryData.devicePixelRatio", 3]];
  assert.equal(top(pixels), 24);
  assert.equal(top([...pixels, ["widgets.MediaQueryData.padding", { top: 8 }]]), 8);
  assert.match(element("Flutter", facts, [pixels[0]]).open[0], /MediaQueryData\.padding/);
});

test("code of the app is run by the caller, and never guessed", () => {
  const clip = (value) => element("Flutter", [["widgets.ClipRect.clipper", value]]);
  assert.match(clip({ class: "Wave" }).open[0], /is code of the app/);
  assert.deepEqual(clip(null), { style: [] });
  assert.deepEqual(clip({ result: { left: 0, top: 0, right: 8 } }).style, []);
});

test("the weights of a carousel share the viewport and grow with the scroll position", () => {
  const lengths = (pixels, more = []) =>
    convertCase({
      platform: "Flutter",
      facts: [["material.CarouselView.flexWeights", [1, 2, 1]], ["material.CarouselView.scrollDirection", "horizontal"], ...more],
      around: [["widgets.ScrollMetrics.viewportDimension", 400], ["widgets.ScrollMetrics.pixels", pixels]],
    }).map(({ on, style }) => [on ?? "before", style.find(([property]) => ["paddingStart", "width"].includes(property))?.[1].value]).filter(([, length]) => length);
  // The greatest weight belongs to the first item, so the place before it stays empty.
  assert.deepEqual(lengths(0), [["before", 100], ["item-1", 200], ["item-2", 100]]);
  assert.deepEqual(lengths(0, [["material.CarouselView.consumeMaxWeight", false]]), [["item-1", 100], ["item-2", 200], ["item-3", 100]]);
  assert.deepEqual(lengths(150), [["item-1", 50], ["item-2", 150], ["item-3", 150], ["item-4", 50]]);
});

test("a carousel rests at the item that its controller names", () => {
  const shown = (name, item, more, around = []) => {
    const [first, ...others] = convertCase({
      platform: "Flutter",
      facts: [[`material.CarouselController.${name}`, item], ["material.CarouselView.scrollDirection", "horizontal"], ...more],
      around: [["widgets.ScrollMetrics.viewportDimension", 400], ...around],
    });
    return first.open ? "open" : others.map(({ on }) => on).filter((on) => on.startsWith("item-"));
  };
  const weights = [["material.CarouselView.flexWeights", [1, 2, 1]]];
  const part = ["material.CarouselView.consumeMaxWeight", false];
  assert.deepEqual(shown("initialItem", 2, weights), ["item-2", "item-3", "item-4"]);
  assert.deepEqual(shown("initialItem", 2, [...weights, part]), ["item-2", "item-3", "item-4"]);
  assert.deepEqual(shown("initialItem", 0, [...weights, part]), ["item-1", "item-2", "item-3"]);
  assert.deepEqual(shown("leadingItem", 2, weights), ["item-3", "item-4", "item-5"]);
  assert.equal(shown("leadingItem", 0, weights), "open");
  assert.deepEqual(shown("initialItem", 2, [["material.CarouselView.itemExtent", 200, { unit: "dp" }]]), ["item-3", "item-4"]);
  // How far it is scrolled now counts more.
  assert.deepEqual(shown("initialItem", 2, weights, [["widgets.ScrollMetrics.pixels", 0]]), ["item-1", "item-2"]);
});

test("the track for fast scrolling ends where the middle of the handle stops", () => {
  const margins = (place) => convertCase({ platform: "Android", facts: [["R.attr.thumbPosition", place]], around: [["android.view.View.size", { width: 40, height: 48 }, { on: "fastScroll/thumb" }]] }).flatMap(({ style = [] }) => style.map(([property, { value }]) => [property, value]));
  assert.deepEqual(margins("midpoint"), [["marginTop", 24], ["marginBottom", 24]]);
  assert.deepEqual(margins("inside"), []);
});

// What a rule names: every text in it, without the part of the control after `@`.
const namesIn = (rule) => (typeof rule === "string" ? [rule.split("@")[0]] : rule && typeof rule === "object" ? Object.values(rule).flatMap(namesIn) : []);

/// The platforms of each input that some platform converts.
function platformsByInput() {
  const known = new Map();
  for (const { input } of JSON.parse(readFileSync(new URL("../../rules/input/native.v1.json", import.meta.url), "utf8")).entries) {
    const at = input.indexOf("/");
    const name = input.slice(at + 1);
    known.set(name, (known.get(name) ?? new Set()).add(input.slice(0, at)));
  }
  return known;
}
// A name of a library that both platforms have, such as SwiftUICore, is the platform's own too.
const borrowed = (known, platform, rule) =>
  namesIn(rule).filter((name) => known.has(name) && !known.get(name).has(platform) && definingInput(`${platform}/${name}`) === `${platform}/${name}`);

// Another platform can change what its input means without a look at this rule.
test("a rule of a platform names no input of another one", () => {
  const known = platformsByInput();
  const found = Object.entries(rules.platforms).flatMap(([platform, group]) => group.rules.flatMap((rule) => borrowed(known, platform, rule).map((name) => `${platform} ${rule.by}: ${name}`)));
  assert.deepEqual(found, []);
  const line = rules.platforms.Android.rules.find(({ by }) => by === "languageLine");
  assert.deepEqual(borrowed(known, "Android", line), []);
  assert.deepEqual(borrowed(known, "Android", { ...line, gives: { height: "UIKit.NSParagraphStyle.minimumLineHeight@row" } }), ["UIKit.NSParagraphStyle.minimumLineHeight"]);
});

test("a stroke inside a filled shape needs its own node when it is not a plain ring", () => {
  const self = { value: { api: "SwiftUICore.Rectangle.init()", args: {} } };
  const fill = ["SwiftUICore.Shape.fill(_:style:)", { content: { value: [0, 0, 255, 255] } }];
  const border = (style) => ["SwiftUICore.InsettableShape.strokeBorder(_:style:antialiased:)", { self, content: { value: [255, 0, 0, 255] }, style: { value: { lineWidth: { value: 4, unit: "dp" }, ...style } } }];
  const convert = (...facts) => convertCase({ platform: "iOS", facts, around: [["SwiftUICore.GeometryProxy.size", { width: 80, height: 50 }]] })[0];
  assert.deepEqual(convert(fill, border({ dash: { value: [4, 2], unit: "dp" } })).open, ["The stroke lies inside the filled shape, so it needs a node of its own"]);
  assert.equal(convert(fill, border({})).open, undefined);
});

test("native display replay matches SDK placement, named values and omission controls", () => {
  const operations = new Set([
    "leastWidth", "floating", "windowInDisplay", "freeWindow", "launcherCells", "cutout", "betweenBars",
    "fitInside", "fitOutside", "alignPlace", "pages", "windowWidth", "popupPlace", "layoutResult", "tabPlace",
    "selectionToolbar", "screenPoints", "hairline", "shiftOfAscent", "insets", "cells",
  ]);
  const seen = new Set();
  for (const file of ["android.json", "compose.json", "flutter.json"]) {
    const { platform, cases } = readSurroundings(file);
    const { rules: list, values = {}, screen } = rules.platforms[platform];
    const direct = new Map(list.flatMap((rule) => rule.inputs.map((key) => [key, rule.by])));
    const physical = new Set(Object.values(screen?.facts ?? {}));
    for (const entry of cases) {
      const used = new Set();
      const visit = (value) => {
        if (!value || typeof value !== "object") return;
        const { api } = value;
        if (typeof api === "string") used.add((values[api] ?? values[api.slice(0, api.lastIndexOf("."))])?.by);
        for (const child of Object.values(value)) visit(child);
      };
      for (const [path, value] of entry.facts) {
        used.add(direct.get(path));
        visit(value);
      }
      if (entry.around?.some(([path]) => physical.has(path))) used.add("screenPoints");
      const selected = [...used].filter((name) => operations.has(name));
      if (!selected.length) continue;
      const sdk = { platform, ...entry };
      assert.deepEqual(convertCase(sdk), entry.gives, JSON.stringify(entry.facts));
      for (const [place, input] of Object.entries(entry.proves)) assert.equal(problemOf(sdk, place), undefined, input);
      for (const name of selected) seen.add(name);
    }
  }
  assert.deepEqual(seen, operations);
});
