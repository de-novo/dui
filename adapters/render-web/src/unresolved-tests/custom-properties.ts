import assert from "node:assert/strict";
import { type Json } from "../cells.js";
import { ChromeCdp } from "../chrome.js";
import { location, declaration, fixtureModel, resolvedBackground, openModel } from "./kit.js";
import type { labelsPageTests } from "./labels.js";

export async function customPropertyTests(
  cdp: ChromeCdp,
  scratch: string,
  labelsPageTestsShared: Awaited<ReturnType<typeof labelsPageTests>>,
) {
  const { input } = labelsPageTestsShared;

  const customPropertiesModel = fixtureModel(resolvedBackground);
  customPropertiesModel.builtCssCascade = {
    version: 1,
    layers: [],
    rules: [
      {
        id: "r000001",
        selector: ".vars",
        selectorAst: { compounds: [{ classes: ["vars"] }] },
        specificity: [0, 1, 0],
        sourceOrder: 0,
        important: false,
        declarations: [
          {
            cssProperty: "--width",
            important: false,
            longhands: [
              {
                cssProperty: "--width",
                value: { kind: "length", value: 173, unit: "px" },
              },
            ],
            from: { syntax: "stylesheet", text: "--width:173px;", location },
          },
        ],
      },
    ],
    registeredProperties: [],
    candidateSets: [],
    matchLimits: [],
  };
  for (const [selector, value, order] of [
    [":root", "#cecece", 1],
    [":root[data-theme=dark]", "#404040", 2],
  ] as const) {
    customPropertiesModel.builtCssCascade.rules.push({
      id: `r00000${order + 1}`,
      selector,
      selectorAst: { compounds: [] },
      specificity: [0, 1, 0],
      sourceOrder: order,
      important: false,
      declarations: [
        {
          cssProperty: "--scoped-grid",
          important: false,
          longhands: [{ cssProperty: "--scoped-grid", value: { kind: "color", value } }],
          from: { syntax: "stylesheet", text: `--scoped-grid:${value};`, location },
        },
      ],
    });
  }
  customPropertiesModel.components[0].root.props = {
    "data-theme": { kind: "literal", value: "light" },
  };
  const target = customPropertiesModel.components[0].root.children.find(
    (child: Json) => child.id === "target",
  );
  target.props = { className: { kind: "literal", value: "vars" } };
  const circleProbe = customPropertiesModel.components[0].root.children
    .find((child: Json) => child.id === "svg-probe")
    ?.children.find((child: Json) => child.id === "svg-circle-probe");
  circleProbe.props.fill = { kind: "literal", value: "var(--scoped-grid)" };
  for (const [name, text] of [
    ["--space", "--space:12px;"],
    ["--rail-space", "--rail-space:calc(var(--space) + 8px);"],
  ]) {
    customPropertiesModel.builtCssCascade.rules[0].declarations.push({
      cssProperty: name,
      important: false,
      longhands: [
        {
          cssProperty: name,
          value: { kind: "cssText", value: text.split(":")[1].slice(0, -1) },
        },
      ],
      from: { syntax: "stylesheet", text, location },
    });
  }
  customPropertiesModel.components[0].root.children.push({
    kind: "element",
    id: "calc-input",
    tag: "input",
    props: { type: { kind: "literal", value: "email" } },
    style: [
      declaration("display", { kind: "keyword", value: "block" }),
      declaration("width", { kind: "length", value: 100, unit: "percent" }),
      declaration("fontSize", { kind: "length", value: 16, unit: "px" }),
      declaration("minHeight", {
        kind: "unresolved",
        text: "calc(1.5em + .5rem + calc(1px * 2))",
        reason: "CSS value after custom-property substitution requires unsupported evaluation",
      }),
    ],
    children: [],
    location,
  });
  for (const property of ["marginStart", "marginEnd"]) {
    const margin = declaration(property, {
      kind: "unresolved",
      text: "calc(var(--rail-space) + var(--space)) var(--space)",
      reason: "CSS custom property substitution is required before shorthand decomposition",
    });
    margin.from.text = "margin-inline:calc(var(--rail-space) + var(--space)) var(--space);";
    target.style.push(margin);
  }
  const marginBottom = declaration("marginBottom", {
    kind: "unresolved",
    text: "max(0.75rem, env(safe-area-inset-bottom,0px))",
    reason: "CSS value after custom-property substitution requires unsupported evaluation",
  });
  marginBottom.from.text = "margin-block-end:max(var(--space), env(safe-area-inset-bottom,0px));";
  target.style.push(marginBottom);
  const customPropertiesPage = await openModel(
    cdp,
    scratch,
    "custom-properties",
    customPropertiesModel,
    input,
  );
  const customPropertiesWidth = (await cdp.evaluate(
    customPropertiesPage.page,
    `(() => {
        const element = document.querySelector('[data-dui-node="target"]');
        return {
          inline: element instanceof HTMLElement ? element.style.width : 'missing',
          computed: element ? getComputedStyle(element).width : 'missing',
          marginInlineStart: element ? getComputedStyle(element).marginInlineStart : 'missing',
          marginInlineEnd: element ? getComputedStyle(element).marginInlineEnd : 'missing',
          marginBottom: element ? getComputedStyle(element).marginBottom : 'missing',
          calcInputWidth: getComputedStyle(document.querySelector('[data-dui-node="calc-input"]')).width,
          calcInputHeight: getComputedStyle(document.querySelector('[data-dui-node="calc-input"]')).height,
          calcInputMinHeight: getComputedStyle(document.querySelector('[data-dui-node="calc-input"]')).minHeight,
          scopedBefore: getComputedStyle(document.querySelector('[data-dui-node="svg-circle-probe"]')).fill,
          rootScoped: document.querySelector('[data-dui-node="root-node"]')?.hasAttribute('data-dui-document-root') === true,
        };
      })()`,
  )) as Json;
  await cdp.evaluate(
    customPropertiesPage.page,
    `document.documentElement.setAttribute('data-theme','dark')`,
  );
  customPropertiesWidth.scopedAfterHostDark = await cdp.evaluate(
    customPropertiesPage.page,
    `getComputedStyle(document.querySelector('[data-dui-node="svg-circle-probe"]')).fill`,
  );
  assert.equal(customPropertiesWidth.inline, "var(--width)");
  assert.equal(
    customPropertiesWidth.computed,
    "173px",
    "built custom-property evidence resolves the modelled var() in the browser",
  );
  assert.equal(customPropertiesWidth.marginInlineStart, "32px");
  assert.equal(customPropertiesWidth.marginInlineEnd, "12px");
  assert.equal(customPropertiesWidth.marginBottom, "12px");
  assert.equal(customPropertiesWidth.calcInputWidth, "120px");
  assert.equal(customPropertiesWidth.calcInputHeight, "32.5px");
  assert.equal(customPropertiesWidth.calcInputMinHeight, "32.5px");
  assert.equal(customPropertiesWidth.rootScoped, true);
  assert.equal(customPropertiesWidth.scopedBefore, "rgb(206, 206, 206)");
  assert.equal(
    customPropertiesWidth.scopedAfterHostDark,
    "rgb(206, 206, 206)",
    "document-root custom properties follow the rendered model root, not the host root",
  );
  await cdp.closePage(customPropertiesPage.page);
}
