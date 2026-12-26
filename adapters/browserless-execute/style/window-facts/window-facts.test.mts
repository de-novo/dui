// Computed styles, style rules and `matchMedia` agree about the window and its media.
import assert from "node:assert/strict";
import test from "node:test";
import { evaluateInDocument } from "../../test-support/run-worker.mjs";

type Options = { state?: object; boxes?: object };
// The window of a run is 1440 by 920 unless it is told otherwise.
const evaluate = (script: string, options: Options = {}) => evaluateInDocument(script, options);

// `computed(css, property)` gives the value on a paragraph with that style; `both(query)` asks
// `matchMedia` and a rule of a style sheet.
const helpers = `
  const sheet = document.head.appendChild(document.createElement('style'));
  const paragraph = document.body.appendChild(document.createElement('p'));
  const computed = (css, property) => { paragraph.style.cssText = css; return getComputedStyle(paragraph).getPropertyValue(property); };
  const both = (query) => {
    sheet.textContent = 'p { z-index: 1 } @media ' + query + ' { p { z-index: 2 } }';
    return [matchMedia(query).matches, getComputedStyle(paragraph).zIndex === '2'];
  };`;

test("lengths of the window are computed for this window", () => {
  const widths = [
    "50vw",
    "50dvw",
    "50svw",
    "50lvw",
    "50vi",
    "10vh",
    "10dvh",
    "10vb",
    "10vmin",
    "10vmax",
    "calc(100vw - 40px)",
    "min(100vw, 2000px)",
    "clamp(1rem, 5vw, 4rem)",
  ];
  assert.deepEqual(
    evaluate(
      `${helpers} return ${JSON.stringify(widths)}.map((width) => computed('width:' + width, 'width'));`,
    ),
    [
      "720px",
      "720px",
      "720px",
      "720px",
      "720px",
      "92px",
      "92px",
      "92px",
      "92px",
      "144px",
      "1400px",
      "1440px",
      "64px",
    ],
  );
});

test("a rule and matchMedia give one answer to a query", () => {
  const queries: [string, boolean][] = [
    ["(min-width: 1200px)", true],
    ["(max-width: 1024px)", false],
    ["(min-width: 80em)", true],
    ["(min-width: 100em)", false],
    ["(width >= 1440px)", true],
    ["(600px < width < 1440px)", false],
    ["(height: 920px)", true],
    ["(min-width: calc(1000px + 27.5rem))", true],
    ["(orientation: landscape)", true],
    ["(min-aspect-ratio: 16/9)", false],
    ["(device-width: 1440px)", true],
    ["(resolution: 1dppx)", true],
    ["(-webkit-min-device-pixel-ratio: 2)", false],
    ["(hover) and (pointer: fine)", true],
    ["(any-pointer: coarse)", false],
    ["(prefers-reduced-motion)", false],
    ["(prefers-color-scheme: light)", true],
    ["not all and (min-width: 1200px)", false],
    ["print, (min-width: 1200px)", true],
    ["print", false],
    ["(unknown-feature: 1)", false],
  ];
  assert.deepEqual(
    evaluate(
      `${helpers} return ${JSON.stringify(queries.map(([query]) => query))}.map((query) => [query, ...both(query)]);`,
    ),
    queries.map(([query, matches]) => [query, matches, matches]),
  );
});

test("the selected media are answered in both, and the query stays as written", () => {
  const media = {
    "prefers-color-scheme": "dark",
    "forced-colors": "active",
    "prefers-contrast": "more",
    hover: "none",
    pointer: "coarse",
    "prefers-reduced-motion": "reduce",
  };
  const queries = [
    "(prefers-color-scheme: dark)",
    "(prefers-color-scheme: light)",
    "(forced-colors: active)",
    "(forced-colors)",
    "(prefers-contrast: more)",
    "(hover: none)",
    "(hover)",
    "(any-hover: hover)",
    "(pointer: coarse)",
    "(prefers-reduced-motion: reduce)",
    "not (hover)",
  ];
  const expected = [true, false, true, true, true, true, false, false, true, true, true];
  const { answers, text } = evaluate(
    `${helpers} const answers = ${JSON.stringify(queries)}.map(both);
    sheet.textContent = '@media (hover: hover) and (min-width: 10px) { p { top: 0 } }';
    const [rule] = sheet.sheet.cssRules;
    rule.media.appendMedium('print'); rule.media.deleteMedium('print');
    return { answers, text: [rule.media.mediaText, rule.media.length, rule.media.item(0)] };`,
    { state: { media } },
  ) as { answers: unknown; text: unknown };
  assert.deepEqual(
    answers,
    expected.map((matches) => [matches, matches]),
  );
  const query = "(hover: hover) and (min-width: 10px)";
  assert.deepEqual(text, [query, 1, query]);
});

test("the preferred color scheme decides where the page supports both", () => {
  const script = `${helpers}
    const pair = 'color: light-dark(rgb(1, 1, 1), rgb(2, 2, 2));';
    return ['', 'color-scheme: light dark;', 'color-scheme: dark;', 'color-scheme: light;'].map((scheme) => computed(scheme + pair, 'color'));`;
  const [light, dark] = ["rgb(1, 1, 1)", "rgb(2, 2, 2)"];
  assert.deepEqual(evaluate(script), [light, light, dark, light]);
  assert.deepEqual(evaluate(script, { state: { media: { "prefers-color-scheme": "dark" } } }), [
    light,
    dark,
    dark,
    light,
  ]);
});

test("a frame has the size of its element, the document around it keeps its own", () => {
  const box = { x: 0, y: 0, width: 304, height: 154, clientWidth: 300, clientHeight: 150 };
  assert.deepEqual(
    evaluate(
      `${helpers}
      const frame = document.body.appendChild(document.createElement('iframe')).contentWindow;
      frame.document.head.innerHTML = '<style>p { width: 50vw; z-index: 1 } @media (max-width: 300px) { p { z-index: 2 } }</style>';
      const inner = frame.document.body.appendChild(frame.document.createElement('p'));
      const style = frame.getComputedStyle(inner);
      return [style.width, style.zIndex, computed('width: 50vw', 'width')];`,
      { boxes: { "/html[1]/body[1]/iframe[1]": box } },
    ),
    ["150px", "2", "720px"],
  );
});

test("host answers and standalone keywords select the same rules and script branches", () => {
  const media = {
    "prefers-color-scheme": "dark",
    "prefers-contrast": "custom",
    "forced-colors": "active",
    "prefers-reduced-motion": "no-preference",
    pointer: "coarse",
    hover: "none",
  };
  const answers = {
    "prefers-color-scheme": { keyword: "dark", bare: true },
    "prefers-contrast": { keyword: "custom", bare: true },
    "forced-colors": { keyword: "active", bare: true },
    "prefers-reduced-motion": { keyword: "no-preference", bare: false },
    pointer: { keyword: "coarse", bare: true },
    "any-pointer": { keyword: "coarse", bare: true },
    hover: { keyword: "none", bare: false },
    "any-hover": { keyword: "none", bare: false },
  };
  const queries = Object.entries(answers).flatMap(([name, { keyword }]) => [
    `(${name})`,
    `(${name}: ${keyword})`,
    `not (${name})`,
  ]);
  queries.push(
    "(any-hover: hover)",
    "(any-pointer: fine)",
    "(prefers-contrast: more)",
    "(pointer: coarse) and (min-width: 900px)",
    "(prefers-color-scheme: light), (max-width: 40px)",
    "(unknown-feature: fast)",
  );
  const script = `${helpers}
    const queries = ${JSON.stringify(queries)};
    return [queries.map(both), computed("color-scheme: light dark; color: light-dark(red, blue)", "color")];`;
  const legacy = evaluate(script, { state: { media } });
  // Conflicting old keywords expose any path still computing from the bootstrap copy.
  const host = evaluate(script, {
    state: { media: { pointer: "fine", hover: "hover" }, _duiMediaAnswers: answers },
  });
  assert.deepEqual(host, legacy);
  const expected = Object.values(answers).flatMap(({ bare }) => [bare, true, !bare]);
  expected.push(false, false, false, true, false, false);
  assert.deepEqual(host, [expected.map((answer) => [answer, answer]), "rgb(0, 0, 255)"]);
});

test("missing or incomplete answers leave the engine's own conditions intact", () => {
  const script = `${helpers}
    return ["(width: 1440px)", "(height: 920px)", "(unknown-feature: fast)",
            "(hover)", "(pointer: fine)", "(prefers-color-scheme: light)"].map(both);`;
  const state = {
    media: { pointer: "none", hover: "none", "prefers-color-scheme": "dark" },
    _duiMediaAnswers: { width: { bare: false }, height: { keyword: "off" } },
  };
  assert.deepEqual(
    evaluate(script, { state }),
    evaluate(script, { state: { _duiMediaAnswers: {} } }),
  );
});
