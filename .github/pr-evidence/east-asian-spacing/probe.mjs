import fs from "node:fs";
import { withChromiumPage } from "../../../scripts/chromium-page.mts";
import { transformSync } from "esbuild";
const out = process.argv[2];
const forms = {
  "text-autospace": [
    "normal",
    "no-autospace",
    "auto",
    "ideograph-alpha",
    "ideograph-numeric",
    "ideograph-alpha ideograph-numeric",
    "insert",
    "replace",
    "punctuation",
    "initial",
    "inherit",
    "unset",
  ],
  "text-spacing-trim": [
    "normal",
    "space-all",
    "trim-start",
    "space-first",
    "trim-both",
    "trim-all",
    "space-start",
    "trim-end",
    "space-end",
    "trim-adjacent",
    "auto",
    "initial",
    "inherit",
  ],
  "text-box-edge": [
    "auto",
    "text",
    "text text",
    "ex alphabetic",
    "cap alphabetic",
    "cap text",
    "ex text",
    "text alphabetic",
    "ideographic",
    "ideographic-ink",
    "cap ideographic",
  ],
  "text-combine-upright": ["all", "none", "digits", "digits 2", "digits 4"],
};
const values = [];
for (const [prop, choices] of Object.entries(forms)) {
  for (const value of ["", ...choices]) values.push({ prop, value, cls: "v" + values.length });
}
const css = transformSync(
  'body{margin:0;font:24px/40px "Hiragino Sans"}.wide{white-space:pre;width:max-content}.line{width:84px}.large{font-size:40px}.small{font-size:16px}.on{text-autospace:normal;text-spacing-trim:trim-start}' +
    values
      .map(({ cls, prop, value }) => (value ? "." + cls + "{" + prop + ":" + value + "}" : ""))
      .join(""),
  { loader: "css", minifyWhitespace: true },
).code;
fs.writeFileSync(out + "/compiled.css", css);
function sample(values, css) {
  document.head.innerHTML = "<style>" + css + "</style>";
  document.body.innerHTML = "";
  const tests = [];
  const pairs = [
    "国৴国",
    "国৹国",
    "国৭国",
    "国𐒠国",
    "国𑁦国",
    "国𑃰国",
    "国𑄶国",
    "国𑇐国",
    "国𑙐国",
    "国𖩠国",
    "国🯰国",
    "国𝟙国",
    "国A国",
    "国1国",
    "国 A 国",
    "国Ａ国",
    "国１国",
    "国あ国",
    "国カ国",
    "国々国",
    "国ᄀ国",
    "国가国",
    "国%国",
    "国Α国",
    "国é国",
    "国é国",
    "国١国",
    "国Ⅷ国",
    "国①国",
    "国_国",
    "国🧪国",
    "国ー国",
    "国©国",
    "国あA",
    "国A1国",
    "国ＡA国",
    "国\u00a0A国",
    "国漢％A漢",
    "国Ⅻ国",
    "国あ１漢",
    "国A\n国",
    "国。「Ａ」",
  ];
  for (const { prop, value, cls } of values) {
    const ok = !value || CSS.supports(prop, value);
    const el = document.body.appendChild(document.createElement("div"));
    el.className = cls + " wide";
    const actual = getComputedStyle(el).getPropertyValue(prop);
    const observed = { prop, value, ok, actual };
    tests.push(observed);
    if (!ok || !["text-autospace", "text-spacing-trim"].includes(prop)) continue;
    const width = (html) => {
      el.innerHTML = html;
      return el.getBoundingClientRect().width;
    };
    observed.widths = Object.fromEntries(
      (prop === "text-autospace"
        ? pairs
        : [
            "「国」",
            "国」「国",
            "国」「「国",
            "国」、国",
            "国。「国",
            "国」「国）、",
            "「「国」「国」",
            "国。　国",
            "「（国）」",
          ]
      ).map((s) => [s, width(s)]),
    );
    observed.sizes = [];
    for (const html of [
      "<b class=large>国</b><i class=small>A</i>",
      "<i class=small>A</i><b class=large>国</b>",
      "<b class=small>国</b><i class=large>A</i>",
      "<i class=large>A</i><b class=small>国</b>",
      "<span class=on>国</span>A",
      "A<span class=on>国</span>",
      "<span class=on>A</span>国",
      "国<span class=on>A</span>",
    ]) {
      observed.sizes.push(width(html));
    }
    el.className = cls + " line";
    observed.rows = [];
    for (const html of [
      "国国国「国」",
      "国国国<br>「国」",
      "国国国」「国",
      "漢A1漢A1漢",
      "「国」「国」",
      "漢字。漢字、漢字。",
    ]) {
      el.innerHTML = html;
      const r = document.createRange();
      r.selectNodeContents(el);
      const box = el.getBoundingClientRect();
      observed.rows.push([...r.getClientRects()].map((c) => [c.x, c.y - box.y, c.width]));
    }
  }
  return { ua: navigator.userAgent, tests };
}
await withChromiumPage(async ({ call }) => {
  const result = await call("Runtime.evaluate", {
    expression:
      "(" + sample.toString() + ")(" + JSON.stringify(values) + "," + JSON.stringify(css) + ")",
    returnByValue: true,
  });
  if (result.exceptionDetails) throw Error(JSON.stringify(result.exceptionDetails));
  fs.writeFileSync(out + "/probe.json", JSON.stringify(result.result.value));
  console.log(
    result.result.value.tests
      .filter((r) => r.ok)
      .map((r) => r.prop + " " + r.value + "=" + r.actual)
      .join("\n"),
  );
});
