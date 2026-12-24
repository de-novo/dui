import assert from "node:assert/strict";
import { test } from "node:test";
import { gtkAboutActions } from "./gtk-about.mjs";

const pages = (given) => {
  const found = { slots: {}, numbers: {} };
  const answer = gtkAboutActions.aboutPages(found, undefined, {
    rule: { aboutPages: "page" },
    given,
  });
  return answer === false ? false : found;
};
const tabs = ({ slots }) =>
  slots.pages[0].content.map(({ control, slots: { label } }) =>
    control.state ? `[${label[0]}]` : label[0],
  );

test("the header names the pages that the app fills, and the first one shows", () => {
  const found = pages({ authors: ["Ada"], license: "Text", "system-information": "Linux" });
  assert.deepEqual(tabs(found), ["[About]", "Credits", "License", "System"]);
  assert.deepEqual(
    [found.numbers, found.slots.credits, found.slots.document],
    [{}, undefined, undefined],
  );
});

test("the credits come in the order of the page, and people with an address are links", () => {
  const found = pages({
    artists: ["Di"],
    authors: ["Ada", "Bo <bo@example.org>", "Cy https://example.org"],
    "translator-credits": "Ed\nFay",
    page: "credits",
  });
  assert.deepEqual(tabs(found), ["About", "[Credits]"]);
  assert.deepEqual(
    found.slots.credits.map(({ slots, control }) => [slots.role[0], slots.names, control.numbers]),
    [
      ["Created by", ["Ada", "Bo", "Cy"], { "link-2": 1, "link-3": 2 }],
      ["Translated by", ["Ed", "Fay"], {}],
      ["Design by", ["Di"], {}],
    ],
  );
});

test("the text of a license or of the system stands on its page", () => {
  assert.deepEqual(pages({ license: "Text", page: "license" }).slots.document, ["Text"]);
  assert.deepEqual(pages({ "system-information": "Linux", page: "system" }).slots.document, [
    "Linux",
  ]);
  assert.equal(pages({ license: "Text", page: "system" }), false);
  assert.equal(pages({ authors: ["Ada", 3] }), false);
  assert.equal(pages({ license: "" }), false);
});

test("a license that GTK knows shows by its name, and one of the app's own does not", () => {
  const rule = { license: { "gpl-3-0": "GNU GPL", custom: "" } };
  const named = (value) => {
    const found = { slots: {} };
    return gtkAboutActions.license(found, value, { rule }) === false ? false : found.slots.license;
  };
  assert.deepEqual(
    [named("gpl-3-0"), named("GTK_LICENSE_GPL_3_0"), named("custom"), named("beerware")],
    [["GNU GPL"], ["GNU GPL"], undefined, false],
  );
});
