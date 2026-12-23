import assert from "node:assert/strict";
import { type Json } from "../cells.js";
import { ChromeCdp } from "../chrome.js";
import { decodePng, hexColor, sample } from "../png.js";
import {
  location,
  declaration,
  fixtureModel,
  resolvedBackground,
  unresolvedBackground,
  percentHeightChainModel,
  documentShellHeightModel,
  geometryScript,
  openModel,
} from "./kit.js";

export async function labelsPageTests(cdp: ChromeCdp, scratch: string) {
  const model = fixtureModel(resolvedBackground);
  const input = { component: "root", colorScheme: "dark", unresolvedLabels: true };
  const on = await openModel(cdp, scratch, "labels-on", model, input);
  assert.equal(
    await cdp.evaluate(
      on.page,
      `(() => {
        const target = document.querySelector('[data-dui-node="target"]');
        return target.dataset.duiBefore === "◆" &&
          getComputedStyle(target, "::before").content !== "none" &&
          !target.textContent.includes("◆");
      })()`,
    ),
    true,
  );
  const diagnostics = (await cdp.evaluate(
    on.page,
    `(() => {
        const target = document.querySelector('[data-dui-node="target"]');
        const select = document.querySelector('[data-dui-node="language"]');
        const field = document.querySelector('[data-dui-node="field"]');
        const labels = Array.from(document.querySelectorAll('.dui-unresolved-label'))
          .filter((label) => label instanceof HTMLElement && !label.hidden);
        const targetLabel = labels.find((label) =>
          label instanceof HTMLElement && label.dataset.duiUnresolved?.includes('width'));
        return {
          inlineWidth: target instanceof HTMLElement ? target.style.width : 'missing',
          computedWidth: target instanceof HTMLElement ? getComputedStyle(target).width : 'missing',
          labelCount: labels.length,
          labelText: targetLabel?.textContent ?? '',
          labelTitle: targetLabel?.getAttribute('title') ?? '',
          labelPosition: targetLabel ? getComputedStyle(targetLabel).position : '',
          labelInsideElement: target?.contains(targetLabel ?? null) || select?.contains(targetLabel ?? null),
          selectText: select?.textContent ?? '',
          fieldValue: field instanceof HTMLInputElement ? field.value : '',
          fieldText: field?.textContent ?? '',
          rootBackground: getComputedStyle(document.querySelector('[data-dui-node="root-node"]')).backgroundColor,
          rootFill: getComputedStyle(document.querySelector('[data-dui-node="root-node"]')).backgroundImage,
          rootTile: getComputedStyle(document.querySelector('[data-dui-node="root-node"]')).backgroundSize,
          remWidth: getComputedStyle(document.querySelector('[data-dui-node="rem-probe"]')).width,
          rootFontMarked: document.documentElement.classList.contains('dui-unresolved'),
          targetOutlineWidth: target instanceof HTMLElement ? getComputedStyle(target).outlineWidth : 'missing',
          transformContainedInline: document.querySelector('[data-dui-node="transform-contained"]') instanceof HTMLElement
            ? document.querySelector('[data-dui-node="transform-contained"]').style.transform
            : 'missing',
          transformContainedTitle: Array.from(document.querySelectorAll('.dui-unresolved-label'))
            .find((label) => label instanceof HTMLElement && label.dataset.duiUnresolved?.includes('transform'))
            ?.getAttribute('title') ?? '',
          transformProvenInline: document.querySelector('[data-dui-node="transform-proven"]') instanceof HTMLElement
            ? document.querySelector('[data-dui-node="transform-proven"]').style.transform
            : 'missing',
          transformProvenTranslate: document.querySelector('[data-dui-node="transform-proven"]') instanceof HTMLElement
            ? document.querySelector('[data-dui-node="transform-proven"]').style.translate
            : 'missing',
          transformOriginProven: document.querySelector('[data-dui-node="transform-origin-proven"]') instanceof HTMLElement
            ? document.querySelector('[data-dui-node="transform-origin-proven"]').style.transformOrigin
            : 'missing',
          transformOriginProvenTransform: document.querySelector('[data-dui-node="transform-origin-proven"]') instanceof HTMLElement
            ? document.querySelector('[data-dui-node="transform-origin-proven"]').style.transform
            : 'missing',
          transformOriginUnresolved: document.querySelector('[data-dui-node="transform-origin-unresolved"]') instanceof HTMLElement
            ? document.querySelector('[data-dui-node="transform-origin-unresolved"]').style.transformOrigin
            : 'missing',
          transformOriginUnresolvedTransform: document.querySelector('[data-dui-node="transform-origin-unresolved"]') instanceof HTMLElement
            ? document.querySelector('[data-dui-node="transform-origin-unresolved"]').style.transform
            : 'missing',
        };
      })()`,
  )) as Json;
  assert.equal(diagnostics.inlineWidth, "", "the width refinement must not be painted inline");
  assert.equal(
    diagnostics.transformContainedInline,
    "",
    "a percentage transform must not paint when the element size is unresolved",
  );
  assert.match(
    diagnostics.transformContainedTitle,
    /percentage transform depends on an unresolved element size/,
  );
  assert.notEqual(diagnostics.transformProvenInline, "");
  assert.equal(
    diagnostics.transformProvenTranslate,
    "none",
    "a painted model transform already includes the independent translate property",
  );
  assert.equal(diagnostics.transformOriginProven, "0% 0%");
  assert.notEqual(diagnostics.transformOriginProvenTransform, "");
  assert.equal(
    diagnostics.transformOriginUnresolved,
    "",
    "an unresolved origin axis must not fall back to center",
  );
  assert.equal(
    diagnostics.transformOriginUnresolvedTransform,
    "",
    "a transform must not paint around an assumed center when its origin is unresolved",
  );

  const compactPlaceholderModel = fixtureModel(resolvedBackground);
  compactPlaceholderModel.components[0].root.children = [
    {
      kind: "element",
      id: "compact-control",
      tag: "label",
      style: [
        declaration("display", { kind: "keyword", value: "flex" }),
        declaration("alignItems", { kind: "keyword", value: "center" }),
        declaration("width", { kind: "length", value: 36, unit: "px" }),
        declaration("minHeight", { kind: "length", value: 36, unit: "px" }),
      ],
      children: [
        {
          kind: "placeholder",
          id: "compact-placeholder",
          reason:
            "a long unresolved explanation that is diagnostic metadata and must never sizing the surrounding control " +
            "even when it wraps across many lines in a narrow flex item",
          subject: "state",
          location,
        },
      ],
      location,
    },
  ];
  const compact = await openModel(
    cdp,
    scratch,
    "compact-placeholder",
    compactPlaceholderModel,
    input,
  );
  const compactBox = (await cdp.evaluate(
    compact.page,
    `(() => {
        const control = document.querySelector('[data-dui-node="compact-control"]');
        const placeholder = control?.querySelector('.dui-placeholder');
        const controlRect = control?.getBoundingClientRect();
        const placeholderRect = placeholder?.getBoundingClientRect();
        return { controlHeight: controlRect?.height, placeholderHeight: placeholderRect?.height };
      })()`,
  )) as Json;
  assert.equal(compactBox.controlHeight, 36);
  assert.ok(
    Number(compactBox.placeholderHeight) <= 20,
    `placeholder diagnostics must not inflate the control: ${JSON.stringify(compactBox)}`,
  );
  await cdp.closePage(compact.page);
  return { input, diagnostics, on, model };
}

export async function labelDiagnosticTests(
  cdp: ChromeCdp,
  labelsPageTestsShared: Awaited<ReturnType<typeof labelsPageTests>>,
) {
  const { diagnostics, on } = labelsPageTestsShared;
  assert.notEqual(
    diagnostics.computedWidth,
    "173px",
    "the width refinement must not affect layout",
  );
  assert.ok(Number(diagnostics.labelCount) >= 3, "unresolved nodes must carry badges");
  assert.match(String(diagnostics.labelText), /^!\d+$/, "the badge is a small count");
  assert.match(String(diagnostics.labelTitle), /width/);
  assert.match(String(diagnostics.labelTitle), /height/);
  assert.match(String(diagnostics.labelTitle), /unmapped style/);
  assert.equal(diagnostics.labelPosition, "absolute");
  assert.equal(diagnostics.labelInsideElement, false, "badges must not be inserted into content");
  assert.equal(diagnostics.selectText, "한국어English");
  assert.equal(diagnostics.fieldValue, "kept");
  assert.equal(diagnostics.fieldText, "");
  assert.equal(diagnostics.targetOutlineWidth, "1px", "unresolved nodes carry a visible outline");
  assert.equal(diagnostics.rootBackground, "rgb(23, 23, 23)");
  assert.match(String(diagnostics.rootFill), /radial-gradient/);
  assert.equal(diagnostics.rootTile, "20px 20px");
  assert.equal(diagnostics.remWidth, "26px", "2rem uses the expanded 13px root font size");
  assert.equal(diagnostics.rootFontMarked, false);

  const svgAttributes = (await cdp.evaluate(
    on.page,
    `(() => {
        const svg = document.querySelector('[data-dui-node="svg-probe"]');
        const circle = document.querySelector('[data-dui-node="svg-circle-probe"]');
        const lowered = document.querySelector('[data-dui-node="svg-lowered-probe"]');
        const inline = document.querySelector('[data-dui-node="svg-inline-style-probe"]');
        const inlineComputed = inline ? getComputedStyle(inline) : undefined;
        return {
          viewBox: svg?.getAttribute('viewBox'),
          strokeWidth: circle?.getAttribute('stroke-width'),
          camelStrokeWidth: circle?.getAttribute('strokeWidth'),
          strokeLinecap: circle?.getAttribute('stroke-linecap'),
          fillOpacity: circle?.getAttribute('fill-opacity'),
          computedStrokeWidth: circle ? getComputedStyle(circle).strokeWidth : '',
          loweredStrokeWidth: lowered?.getAttribute('stroke-width'),
          inlineStroke: inlineComputed?.stroke,
          inlineStrokeWidth: inlineComputed?.strokeWidth,
          inlineStrokeDasharray: inlineComputed?.strokeDasharray,
          inlineOpacity: inlineComputed?.opacity,
        };
      })()`,
  )) as Json;
  assert.equal(svgAttributes.viewBox, "0 0 24 24");
  assert.equal(svgAttributes.strokeWidth, "2.5");
  assert.equal(svgAttributes.camelStrokeWidth, null);
  assert.equal(svgAttributes.strokeLinecap, "round");
  assert.equal(svgAttributes.fillOpacity, "0.5");
  assert.equal(svgAttributes.computedStrokeWidth, "2.5px");
  assert.equal(svgAttributes.loweredStrokeWidth, "1.75");
  assert.equal(svgAttributes.inlineStroke, "rgb(1, 2, 3)");
  assert.equal(svgAttributes.inlineStrokeWidth, "4px");
  assert.equal(svgAttributes.inlineStrokeDasharray, "5px, 4px");
  assert.equal(svgAttributes.inlineOpacity, "0.72");

  const svgNamespaces = (await cdp.evaluate(
    on.page,
    `(() => {
        const node = (id) => document.querySelector('[data-dui-node="' + id + '"]');
        const use = node('svg-use-probe');
        const useBox = use?.getBoundingClientRect();
        return {
          svg: node('svg-namespace-probe')?.namespaceURI,
          symbol: node('svg-symbol-probe')?.namespaceURI,
          path: node('svg-symbol-path-probe')?.namespaceURI,
          use: use?.namespaceURI,
          foreignObject: node('svg-foreign-object-probe')?.namespaceURI,
          foreignHtml: node('svg-foreign-html-probe')?.namespaceURI,
          useWidth: useBox?.width ?? 0,
          useHeight: useBox?.height ?? 0,
        };
      })()`,
  )) as Json;
  assert.equal(svgNamespaces.svg, "http://www.w3.org/2000/svg");
  assert.equal(svgNamespaces.symbol, "http://www.w3.org/2000/svg");
  assert.equal(svgNamespaces.path, "http://www.w3.org/2000/svg");
  assert.equal(svgNamespaces.use, "http://www.w3.org/2000/svg");
  assert.equal(svgNamespaces.foreignObject, "http://www.w3.org/2000/svg");
  assert.equal(
    svgNamespaces.foreignHtml,
    "http://www.w3.org/1999/xhtml",
    "foreignObject children are HTML integration content",
  );
  assert.ok(svgNamespaces.useWidth > 0, "use of an SVG symbol has a nonzero width");
  assert.ok(svgNamespaces.useHeight > 0, "use of an SVG symbol has a nonzero height");

  const alignment = (await cdp.evaluate(
    on.page,
    `(() => {
        const box = (id) => document.querySelector('[data-dui-node="' + id + '"]').getBoundingClientRect();
        const grid = box('grid-alignment');
        const gridDefault = box('grid-default');
        const gridSelf = box('grid-self');
        const flex = box('flex-content');
        const first = box('flex-line-0');
        const second = box('flex-line-1');
        return {
          defaultX: gridDefault.x - grid.x,
          defaultY: gridDefault.y - grid.y,
          selfX: gridSelf.x - grid.x,
          selfY: gridSelf.y - grid.y,
          firstY: first.y - flex.y,
          secondY: second.y - flex.y,
        };
      })()`,
  )) as Json;
  assert.equal(alignment.defaultX, 45, "justifyItems centers the default child");
  assert.equal(alignment.defaultY, 10, "alignItems end places the default child at its row end");
  assert.equal(alignment.selfX, 90, "justifySelf overrides the container placement");
  assert.equal(alignment.selfY, 20, "alignSelf overrides the container placement");
  assert.equal(alignment.firstY, 0);
  assert.equal(alignment.secondY, 50, "alignContent distributes wrapped flex lines");

  const reversedFlex = (await cdp.evaluate(
    on.page,
    `(() => {
        const box = (id) => document.querySelector('[data-dui-node="' + id + '"]').getBoundingClientRect();
        const col = box('flex-column-reverse');
        const colA = box('flex-col-rev-a');
        const colB = box('flex-col-rev-b');
        const row = box('flex-row-reverse');
        const rowFirst = box('flex-row-rev-first');
        const rowSecond = box('flex-row-rev-second');
        return {
          colHeight: col.height,
          colAY: colA.y - col.y,
          colBY: colB.y - col.y,
          rowFirstX: rowFirst.x - row.x,
          rowSecondX: rowSecond.x - row.x,
        };
      })()`,
  )) as Json;
  assert.equal(
    reversedFlex.colHeight,
    72,
    "column-reverse container wraps both 32px rows + 8px gap",
  );
  assert.equal(reversedFlex.colBY, 0, "column-reverse places B above A");
  assert.equal(reversedFlex.colAY, 40, "column-reverse places A below B");
  assert.equal(reversedFlex.rowFirstX, 160, "row-reverse places first at the right edge");
  assert.equal(reversedFlex.rowSecondX, 0, "row-reverse places second at the left edge");

  const geometryOn = (await cdp.evaluate(on.page, geometryScript())) as Json;
  await cdp.closePage(on.page);
  return { geometryOn };
}

export async function hiddenLabelTests(
  cdp: ChromeCdp,
  scratch: string,
  labelsPageTestsShared: Awaited<ReturnType<typeof labelsPageTests>>,
  labelDiagnosticTestsShared: Awaited<ReturnType<typeof labelDiagnosticTests>>,
) {
  const { model, input } = labelsPageTestsShared;
  const { geometryOn } = labelDiagnosticTestsShared;

  const off = await openModel(cdp, scratch, "labels-off", model, {
    ...input,
    unresolvedLabels: false,
  });
  const hiddenLabels = (await cdp.evaluate(
    off.page,
    `Array.from(document.querySelectorAll('.dui-unresolved-label'))
        .filter((label) => label instanceof HTMLElement && !label.hidden).length`,
  )) as number;
  const markerState = (await cdp.evaluate(
    off.page,
    `(() => {
        const target = document.querySelector('[data-dui-node="target"]');
        return {
          marked: target instanceof HTMLElement && target.classList.contains('dui-unresolved'),
          outlineStyle: target instanceof HTMLElement ? getComputedStyle(target).outlineStyle : 'missing',
        };
      })()`,
  )) as Json;
  const geometryOff = (await cdp.evaluate(off.page, geometryScript())) as Json;
  assert.equal(hiddenLabels, 0, "--no-unresolved-labels state must hide every badge");
  assert.equal(markerState.marked, false, "--no-unresolved-labels state must hide every outline");
  assert.equal(markerState.outlineStyle, "none");
  assert.deepEqual(geometryOff, geometryOn, "labels must not change any non-label bounding box");

  const percentChain = await openModel(
    cdp,
    scratch,
    "percent-height-chain",
    percentHeightChainModel(),
    { component: "root", unresolvedLabels: false },
  );
  const percentChainGeometry = (await cdp.evaluate(
    percentChain.page,
    `(() => {
        const box = (id) => document.querySelector('[data-dui-node="' + id + '"]').getBoundingClientRect();
        return {
          target: document.getElementById('dui-target').getBoundingClientRect().height,
          root: box('percent-root').height,
          flex: box('flex-chain').height,
          flexPercent: box('flex-percent').height,
          grid: box('grid-chain').height,
          gridPercent: box('grid-percent').height,
          absolute: box('absolute-fill').height,
        };
      })()`,
  )) as Json;
  assert.equal(percentChainGeometry.target, 844, "the target uses the expansion viewport height");
  assert.equal(percentChainGeometry.root, 844, "the root percentage height resolves");
  assert.equal(percentChainGeometry.flex, 844, "the flex child fills the root");
  assert.equal(
    percentChainGeometry.flexPercent,
    844,
    "height:100% resolves through the flex chain",
  );
  assert.equal(percentChainGeometry.grid, 844, "height:100% enters the grid container");
  assert.equal(
    percentChainGeometry.gridPercent,
    834,
    "height:100% resolves inside the 1fr grid row",
  );
  assert.equal(
    percentChainGeometry.absolute,
    834,
    "an absolute child fills the percentage-height parent",
  );
  await cdp.closePage(percentChain.page);

  const documentShell = await openModel(
    cdp,
    scratch,
    "document-shell-height",
    documentShellHeightModel(),
    { component: "root", unresolvedLabels: false },
  );
  const documentShellGeometry = (await cdp.evaluate(
    documentShell.page,
    `(() => {
        const box = (id) => document.querySelector('[data-dui-node="' + id + '"]').getBoundingClientRect();
        return {
          html: box('document-html').height,
          body: box('document-body').height,
          content: box('document-content').height,
        };
      })()`,
  )) as Json;
  assert.equal(documentShellGeometry.content, 1200);
  assert.equal(
    documentShellGeometry.body,
    1200,
    "a rendered document body keeps its content height",
  );
  assert.equal(
    documentShellGeometry.html,
    1200,
    "a rendered document root keeps its content height",
  );
  await cdp.closePage(documentShell.page);

  await cdp.evaluate(
    off.page,
    "window.scrollTo(48, 0); new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))",
    true,
  );
  const shot = Buffer.from((await cdp.screenshot(off.page)) as Uint8Array);
  const image = decodePng(shot);
  assert.deepEqual(sample(image, 389, 843), hexColor("#171717"));
  await cdp.closePage(off.page);

  const unproven = await openModel(
    cdp,
    scratch,
    "unproven-background",
    fixtureModel(unresolvedBackground),
    input,
  );
  await cdp.evaluate(unproven.page, "window.scrollTo(48, 0)", false);
  const unprovenShot = Buffer.from((await cdp.screenshot(unproven.page)) as Uint8Array);
  assert.deepEqual(sample(decodePng(unprovenShot), 389, 843), hexColor("#ffffff"));
  await cdp.closePage(unproven.page);
}
