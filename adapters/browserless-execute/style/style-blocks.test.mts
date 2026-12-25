// Style elements that a script writes rule by rule.
import assert from "node:assert/strict";
import { test } from "node:test";
// @ts-expect-error jsdom has no types.
import { JSDOM } from "jsdom";
// @ts-expect-error jsdom has no types.
import StyleSheet from "jsdom/lib/generated/idl/CSSStyleSheet.js";
import { parseStyleBlocksWhenRead } from "./style-blocks.mts";

parseStyleBlocksWhenRead();
const parsed: string[] = [];
const create = StyleSheet.createImpl;
StyleSheet.createImpl = (...args: [object, unknown[], { rules: string }]) => {
  parsed.push(args[2].rules);
  return create(...args);
};

/** A page with an empty style element, its text and a paragraph. */
function page() {
  const { window } = new JSDOM("<!doctype html><style></style><p>words</p>", {
    pretendToBeVisual: true,
  });
  const { document } = window;
  const style = document.querySelector("style");
  const paragraph = document.querySelector("p");
  assert.ok(style && paragraph);
  const text = style.appendChild(document.createTextNode(""));
  const color = () => window.getComputedStyle(paragraph).color;
  color();
  parsed.length = 0;
  return { window, document, style, text, color };
}

test("a sheet that a script writes rule by rule is parsed once", async () => {
  const { document, style, text } = page();
  for (let rule = 0; rule < 50; rule++) text.data += `.rule-${rule}{color:red}`;
  assert.equal(parsed.length, 0);
  assert.equal(style.sheet?.cssRules.length, 50);
  assert.equal(document.styleSheets.length, 1);
  assert.equal(document.styleSheets[0], style.sheet);
  await Promise.resolve();
  assert.equal(parsed.length, 1);
});

test("a computed style between two writes has the rules so far", () => {
  const { text, color } = page();
  text.data += "p{color:red}";
  assert.equal(color(), "rgb(255, 0, 0)");
  text.data += "p{color:blue}";
  assert.equal(color(), "rgb(0, 0, 255)");
  text.data = "";
  assert.equal(color(), "rgb(0, 0, 0)");
});

test("the list of the document has every sheet, also of an element that left", () => {
  const { document, style, text } = page();
  const { styleSheets } = document;
  text.data = "p{color:red}";
  const other = document.head.appendChild(document.createElement("style"));
  other.textContent = "p{color:blue}";
  assert.equal(styleSheets.length, 2, "a list that was read before");
  assert.equal(styleSheets[0]?.cssRules[0]?.cssText, "p { color: red; }");
  text.data += "p{top:0}";
  style.remove();
  assert.equal(style.sheet, null);
  assert.equal(document.styleSheets.length, 1);
});

test("rules that a script inserted go with the next text, as without the wait", () => {
  const { style, text, color } = page();
  text.data = "p{color:red}";
  style.sheet?.insertRule("p{color:blue}", 1);
  assert.equal(color(), "rgb(0, 0, 255)");
  text.data += "a{top:0}";
  assert.equal(color(), "rgb(255, 0, 0)");
});

test("a listener hears of every version, and one that came later of the last", async () => {
  const { window, style, text } = page();
  // Many short turns instead of one long one: on a busy computer a single timer can end before
  // the events that were there first.
  const task = async () => {
    for (let turn = 0; turn < 20; turn++)
      await new Promise<void>((done) => window.setTimeout(done, 2));
  };
  await task();
  let heard = 0;
  text.data = "p{color:red}";
  style.addEventListener("load", () => heard++);
  await task();
  assert.equal(heard, 1);
  text.data += "a{top:0}";
  text.data += "a{left:0}";
  await task();
  assert.equal(heard, 3);
});
