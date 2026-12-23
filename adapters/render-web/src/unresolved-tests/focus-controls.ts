import assert from "node:assert/strict";
import { type Json } from "../cells.js";
import { ChromeCdp } from "../chrome.js";
import {
  location,
  declaration,
  fixtureModel,
  resolvedBackground,
  observedControlStateModel,
  unresolvedTextModel,
  openModel,
} from "./kit.js";

export async function focusTests(cdp: ChromeCdp, scratch: string) {
  const focusModel = fixtureModel(resolvedBackground);
  focusModel.components[0].root.children = [
    {
      kind: "element",
      id: "focus-none",
      tag: "input",
      props: { autoFocus: { kind: "literal", value: true } },
      style: [declaration("outline", { kind: "keyword", value: "none" })],
      children: [],
      location,
    },
    {
      kind: "element",
      id: "focus-unresolved-outline",
      tag: "input",
      style: [
        declaration("outlineStyle", {
          kind: "unresolved",
          text: "var(--focus-outline-style)",
          reason: "Cannot prove the winning built CSS cascade",
        }),
      ],
      children: [],
      location,
    },
    {
      kind: "element",
      id: "focus-declared-outline",
      tag: "input",
      style: [
        declaration(
          "outlineWidth",
          { kind: "length", value: 3, unit: "px" },
          { interaction: "focus" },
        ),
        declaration("outlineStyle", { kind: "keyword", value: "solid" }, { interaction: "focus" }),
        declaration("outlineColor", { kind: "color", value: "#ff0000" }, { interaction: "focus" }),
        declaration(
          "outlineOffset",
          { kind: "length", value: 2, unit: "px" },
          { interaction: "focus" },
        ),
      ],
      children: [],
      location,
    },
  ];
  const focusPage = await openModel(cdp, scratch, "focus-outline", focusModel, {
    component: "root",
    colorScheme: "dark",
    unresolvedLabels: false,
  });
  const focusDiagnostics = (await cdp.evaluate(
    focusPage.page,
    `(async () => {
        const key = (element) => element instanceof HTMLElement ? element.dataset.duiNode ?? element.localName : 'none';
        const state = () => {
          const none = document.querySelector('[data-dui-node="focus-none"]');
          const unresolved = document.querySelector('[data-dui-node="focus-unresolved-outline"]');
          const declared = document.querySelector('[data-dui-node="focus-declared-outline"]');
          const noneStyle = none ? getComputedStyle(none) : undefined;
          const unresolvedStyle = unresolved ? getComputedStyle(unresolved) : undefined;
          const declaredStyle = declared ? getComputedStyle(declared) : undefined;
          return {
            active: key(document.activeElement),
            noneInline: none instanceof HTMLElement ? none.style.outline : 'missing',
            noneComputed: noneStyle?.outlineStyle ?? 'missing',
            unresolvedInline: unresolved instanceof HTMLElement ? unresolved.style.outlineStyle : 'missing',
            unresolvedComputed: unresolvedStyle?.outlineStyle ?? 'missing',
            declaredWidth: declaredStyle?.outlineWidth ?? 'missing',
            declaredStyle: declaredStyle?.outlineStyle ?? 'missing',
            declaredColor: declaredStyle?.outlineColor ?? 'missing',
            declaredOffset: declaredStyle?.outlineOffset ?? 'missing',
          };
        };
        const frame = () => new Promise((resolve) => requestAnimationFrame(resolve));
        const initial = state();
        document.querySelector('[data-dui-node="focus-none"]')?.focus();
        await frame();
        const noneFocused = state();
        document.querySelector('[data-dui-node="focus-unresolved-outline"]')?.focus();
        await frame();
        const unresolvedFocused = state();
        document.querySelector('[data-dui-node="focus-declared-outline"]')?.focus();
        await frame();
        return { initial, noneFocused, unresolvedFocused, declaredFocused: state() };
      })()`,
    true,
  )) as Json;
  assert.notEqual(
    focusDiagnostics.initial.active,
    "focus-none",
    "autofocus must not be replayed as host browser focus",
  );
  assert.equal(focusDiagnostics.initial.noneInline, "none");
  assert.equal(focusDiagnostics.noneFocused.active, "focus-none");
  assert.equal(focusDiagnostics.noneFocused.noneComputed, "none");
  assert.equal(focusDiagnostics.unresolvedFocused.active, "focus-unresolved-outline");
  assert.equal(focusDiagnostics.unresolvedFocused.unresolvedInline, "");
  assert.equal(
    focusDiagnostics.unresolvedFocused.unresolvedComputed,
    "none",
    "an unresolved outline must not fall back to the host browser focus ring",
  );
  assert.equal(focusDiagnostics.declaredFocused.active, "focus-declared-outline");
  assert.equal(focusDiagnostics.declaredFocused.declaredWidth, "3px");
  assert.equal(focusDiagnostics.declaredFocused.declaredStyle, "solid");
  assert.equal(focusDiagnostics.declaredFocused.declaredColor, "rgb(255, 0, 0)");
  assert.equal(focusDiagnostics.declaredFocused.declaredOffset, "2px");
  await cdp.closePage(focusPage.page);
}

export async function controlTests(cdp: ChromeCdp, scratch: string) {
  const controlPage = await openModel(
    cdp,
    scratch,
    "observed-control-state",
    observedControlStateModel(),
    { component: "root", unresolvedLabels: false },
  );
  const controlState = (await cdp.evaluate(
    controlPage.page,
    `(() => {
        const node = (id) => document.querySelector('[data-dui-node="' + id + '"]');
        const email = node('control-email');
        return {
          email: email.value,
          placeholderShown: email.matches(':placeholder-shown'),
          agree: node('control-agree').checked,
          mixedChecked: node('control-mixed').checked,
          mixed: node('control-mixed').indeterminate,
          notes: node('control-notes').value,
          pickIndex: node('control-pick').selectedIndex,
          pickText: node('control-pick').selectedOptions[0]?.textContent ?? '',
        };
      })()`,
  )) as Json;
  assert.deepEqual(controlState, {
    email: "admin@example.com",
    placeholderShown: false,
    agree: true,
    mixedChecked: false,
    mixed: true,
    notes: "typed text",
    pickIndex: 2,
    pickText: "c",
  });
  await cdp.closePage(controlPage.page);

  for (const labels of [true, false] as const) {
    const textPage = await openModel(
      cdp,
      scratch,
      `unresolved-text-${labels ? "on" : "off"}`,
      unresolvedTextModel(),
      { component: "root", unresolvedLabels: labels },
    );
    const textDiagnostics = (await cdp.evaluate(
      textPage.page,
      `(() => {
          const select = document.querySelector('[data-dui-node="unresolved-select"]');
          const selected = select instanceof HTMLSelectElement ? select.selectedOptions[0] : undefined;
          const option = document.querySelector('[data-dui-node="unresolved-option"]');
          const attributeOption = document.querySelector('[data-dui-node="attribute-option"]');
          const host = document.querySelector('[data-dui-node="unresolved-text-host"]');
          const button = document.querySelector('[data-dui-node="unresolved-button"]');
          const input = document.querySelector('[data-dui-node="unresolved-input"]');
          const svgText = document.querySelector('[data-dui-node="unresolved-svg-text"]');
          return {
            selectedText: selected?.textContent ?? '',
            selectedTitle: selected?.getAttribute('title') ?? '',
            selectedDescription: selected?.getAttribute('aria-description') ?? '',
            selectedDisabled: selected?.disabled === true,
            selectValue: select instanceof HTMLSelectElement ? select.value : 'missing',
            selectData: select instanceof HTMLElement ? select.dataset.duiUnresolved ?? '' : '',
            selectTitle: select?.getAttribute('title') ?? '',
            optionText: option?.textContent ?? '',
            optionTitle: option?.getAttribute('title') ?? '',
            optionDescription: option?.getAttribute('aria-description') ?? '',
            attributeText: attributeOption?.textContent ?? '',
            attributeLabel: attributeOption?.getAttribute('label'),
            attributeData: attributeOption instanceof HTMLElement ? attributeOption.dataset.duiUnresolved ?? '' : '',
            attributeTitle: attributeOption?.getAttribute('title') ?? '',
            hostText: host?.textContent ?? '',
            hostPlaceholderTitle: host?.querySelector('.dui-placeholder')?.getAttribute('title') ?? '',
            hostPlaceholderDescription: host?.querySelector('.dui-placeholder')?.getAttribute('aria-description') ?? '',
            buttonLabel: button?.getAttribute('aria-label'),
            buttonValue: button?.getAttribute('value'),
            buttonData: button instanceof HTMLElement ? button.dataset.duiUnresolved ?? '' : '',
            buttonTitle: button?.getAttribute('title') ?? '',
            inputPlaceholder: input?.getAttribute('placeholder'),
            inputData: input instanceof HTMLElement ? input.dataset.duiUnresolved ?? '' : '',
            inputTitle: input?.getAttribute('title') ?? '',
            svgTextText: svgText?.textContent ?? '',
            svgTextTitle: svgText?.getAttribute('title') ?? '',
            svgTextDescription: svgText?.getAttribute('aria-description') ?? '',
            bodyText: document.getElementById('dui-target')?.textContent ?? '',
            visibleLabels: Array.from(document.querySelectorAll('.dui-unresolved-label'))
              .filter((label) => label instanceof HTMLElement && !label.hidden).length,
            markedCount: document.querySelectorAll('.dui-unresolved').length,
          };
        })()`,
    )) as Json;
    assert.equal(textDiagnostics.selectedText, "? expression");
    assert.equal(textDiagnostics.selectValue, "");
    assert.equal(textDiagnostics.selectedDisabled, true);
    assert.match(String(textDiagnostics.selectedTitle), /projectLabel\(\)/);
    assert.match(String(textDiagnostics.selectedTitle), /unproven/);
    assert.match(String(textDiagnostics.selectedDescription), /unproven/);
    assert.equal(textDiagnostics.optionText, "? function");
    assert.match(String(textDiagnostics.optionTitle), /pure function\(\)/);
    assert.match(String(textDiagnostics.optionDescription), /the expression cannot be proven/);
    assert.equal(textDiagnostics.attributeText, "");
    assert.equal(textDiagnostics.attributeLabel, null);
    assert.equal(textDiagnostics.hostText, "before ?expression after");
    assert.match(String(textDiagnostics.hostPlaceholderTitle), /projectLabel\(\)/);
    assert.match(String(textDiagnostics.hostPlaceholderDescription), /unproven/);
    assert.equal(textDiagnostics.buttonLabel, null);
    assert.equal(textDiagnostics.buttonValue, null);
    assert.equal(textDiagnostics.inputPlaceholder, null);
    assert.equal(textDiagnostics.svgTextText, "? expression");
    assert.match(String(textDiagnostics.svgTextTitle), /projectLabel\(\)/);
    assert.match(String(textDiagnostics.svgTextDescription), /the expression cannot be proven/);
    assert.match(String(textDiagnostics.selectData), /value/);
    assert.match(String(textDiagnostics.selectTitle), /projectLabel\(\)/);
    assert.match(String(textDiagnostics.attributeTitle), /projectLabel\(\)/);
    assert.match(String(textDiagnostics.buttonTitle), /projectLabel\(\)/);
    assert.match(String(textDiagnostics.inputTitle), /projectLabel\(\)/);
    assert.match(String(textDiagnostics.attributeData), /label/);
    assert.match(String(textDiagnostics.buttonData), /aria-label/);
    assert.match(String(textDiagnostics.buttonData), /value/);
    assert.match(String(textDiagnostics.inputData), /placeholder/);
    assert.doesNotMatch(String(textDiagnostics.bodyText), /pure function\(\)/);
    assert.doesNotMatch(String(textDiagnostics.bodyText), /projectLabel\(\)/);
    assert.doesNotMatch(String(textDiagnostics.bodyText), /the expression cannot be proven/);
    assert.equal(
      Number(textDiagnostics.visibleLabels) > 0,
      labels,
      `visible diagnostic badges follow unresolvedLabels: ${JSON.stringify(textDiagnostics)}`,
    );
    assert.equal(
      Number(textDiagnostics.markedCount) > 0,
      labels,
      `visible diagnostic outlines follow unresolvedLabels: ${JSON.stringify(textDiagnostics)}`,
    );
    await cdp.closePage(textPage.page);
  }
}
