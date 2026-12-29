import assert from "node:assert/strict";
import { test } from "node:test";
import {
  alignElements,
  bodySubtreeElements,
  chromeAlignmentElements,
  collectModelElements,
  modelAlignmentElements,
  type AlignmentElement,
} from "./oracle-alignment.mts";

function element(tag: string, extra: Partial<AlignmentElement> = {}): AlignmentElement {
  return {
    ordinal: 0,
    tag,
    depth: 0,
    classes: [],
    attributes: {},
    ownText: "",
    innerText: "",
    ...extra,
  };
}

test("identity alignment skips oracle-only nodes instead of shifting later pairs", () => {
  const model = [
    element("main", { classes: ["login-shell"] }),
    element("label", { ownText: "Email", innerText: "Email" }),
    element("input", { attributes: { placeholder: "you@example.com" } }),
    element("button", { testId: "submit", ownText: "Sign in", innerText: "Sign in" }),
  ];
  const chrome = [
    element("div", { classes: ["runtime-announcement"] }),
    element("main", { classes: ["login-shell"] }),
    element("label", { ownText: "Email", innerText: "Email" }),
    element("input", { attributes: { placeholder: "you@example.com" } }),
    element("button", { testId: "submit", ownText: "Sign in", innerText: "Sign in" }),
  ];
  const aligned = alignElements(model, chrome, "identity");
  assert.equal(aligned.paired, 4);
  assert.deepEqual(
    aligned.pairs.map((pair) => [pair.modelIndex, pair.chromeIndex]),
    [
      [0, 1],
      [1, 2],
      [2, 3],
      [3, 4],
    ],
  );
  assert.equal(aligned.tagMismatches.length, 0);

  const ordered = alignElements(model, chrome, "order");
  assert.equal(ordered.tagMismatches.length, 4);
});

test("identity alignment uses xpath evidence for static documents", () => {
  const model = [
    element("body", { xpath: "/html[1]/body[1]" }),
    element("section", { xpath: "/html[1]/body[1]/section[1]", depth: 1 }),
  ];
  const chrome = [
    element("body", { xpath: "/html[1]/body[1]" }),
    element("div", { xpath: "/html[1]/body[1]/div[1]", depth: 1 }),
    element("section", { xpath: "/html[1]/body[1]/section[1]", depth: 1 }),
  ];
  const aligned = alignElements(model, chrome, "identity");
  assert.deepEqual(
    aligned.pairs.map((pair) => [pair.modelIndex, pair.chromeIndex]),
    [
      [0, 0],
      [1, 2],
    ],
  );
});

test("synthetic static model and Chrome dump align through their extracted identities", () => {
  const text = (value: string) => ({
    kind: "text",
    parts: [{ kind: "literal", value }],
  });
  const modelRoot = {
    kind: "element",
    tag: "body",
    style: [],
    children: [
      {
        kind: "element",
        tag: "main",
        style: [],
        props: { className: { kind: "literal", value: "shell" } },
        children: [
          {
            kind: "element",
            tag: "a",
            style: [],
            props: { href: { kind: "literal", value: "/docs" } },
            children: [text("Docs")],
          },
        ],
      },
    ],
  };
  const chrome = {
    elements: [
      { index: 0, tag: "html", xpath: "/html[1]", rendered: true },
      { index: 1, tag: "body", xpath: "/html[1]/body[1]", rendered: true, text: {} },
      { index: 2, tag: "script", xpath: "/html[1]/body[1]/script[1]", rendered: true, text: {} },
      {
        index: 3,
        tag: "main",
        xpath: "/html[1]/body[1]/main[1]",
        rendered: true,
        classes: ["shell"],
        attributes: { class: "shell" },
        text: { own: "", inner: "Docs" },
      },
      {
        index: 4,
        tag: "a",
        xpath: "/html[1]/body[1]/main[1]/a[1]",
        rendered: true,
        attributes: { href: "/docs" },
        text: { own: "Docs", inner: "Docs" },
      },
    ],
  };
  const modelElements = collectModelElements(modelRoot);
  const chromeElements = bodySubtreeElements(chrome).filter((entry) => entry.rendered === true);
  const aligned = alignElements(
    modelAlignmentElements(modelElements),
    chromeAlignmentElements(chromeElements),
    "identity",
  );
  assert.equal(aligned.paired, 3);
  assert.deepEqual(
    aligned.pairs.map((pair) => [pair.modelIndex, pair.chromeIndex]),
    [
      [0, 0],
      [1, 2],
      [2, 3],
    ],
  );
});

test("identity alignment does not pair elements through ubiquitous classes alone", () => {
  const shared = ["flex", "items-center", "shrink-0"];
  const model = [element("div", { classes: shared }), element("button", { classes: shared })];
  const chrome = [
    element("div", {
      classes: shared,
      xpath: "/html[1]/body[1]/table[1]/tbody[1]/tr[1]/td[1]/div[1]",
    }),
    element("div", { classes: shared }),
    element("div", { classes: shared }),
    element("div", { classes: shared }),
    element("button", { classes: shared, attributes: { role: "checkbox" } }),
    element("button", { classes: shared, attributes: { role: "checkbox" } }),
    element("button", { classes: shared, attributes: { role: "checkbox" } }),
    element("button", { classes: shared, attributes: { role: "checkbox" } }),
  ];
  const aligned = alignElements(model, chrome, "identity");
  assert.equal(aligned.paired, 0);
});
