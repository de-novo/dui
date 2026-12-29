import fs from "node:fs";
import path from "node:path";
import { transformSync } from "esbuild";
const { ChromeCdp } = await import(path.resolve("adapters/render-web/src/chrome.ts"));
const out = process.argv[2];
const keys = [
  "",
  "initial",
  "unset",
  "inherit",
  "revert",
  "no-autospace",
  "normal",
  "ideograph-alpha",
  "ideograph-numeric",
  "auto",
];
const trim = ["", "trim-start", "space-first", "normal", "space-all"];
let source =
  'body{margin:0;font:24px/40px "Hiragino Sans"}p{margin:0}.measure{width:max-content}.narrow{width:84px}';
for (const [i, val] of keys.entries()) if (val) source += ".a" + i + "{text-autospace:" + val + "}";
for (const [i, val] of trim.entries())
  if (val) source += ".t" + i + "{text-spacing-trim:" + val + "}";
const sheet = transformSync(source, { loader: "css", minifyWhitespace: true }).code;
fs.writeFileSync(out + "/controls.css", sheet);
function check(keys, trim, sheet) {
  document.documentElement.lang = "ja";
  document.head.innerHTML = "<style>" + sheet + "</style>";
  const wrap = document.body.appendChild(document.createElement("main"));
  const para = wrap.appendChild(document.createElement("p"));
  const widths = (html) => {
    para.innerHTML = html;
    const r = document.createRange();
    r.selectNodeContents(para);
    return [...r.getClientRects()].map((rect) => rect.width).join(",");
  };
  const rows = [];
  for (const [j, parent] of keys.entries()) {
    if (!["", "normal", "no-autospace"].includes(parent)) continue;
    wrap.className = "a" + j;
    for (const [i, value] of keys.entries()) {
      para.className = "measure a" + i;
      rows.push([
        "autospace",
        parent,
        value,
        value ? CSS.supports("text-autospace", value) : "-",
        getComputedStyle(para).textAutospace,
        ...["国A国", "国1国", "国𑁦国", "国１国", "国 1 国", "国৴国"].map(widths),
      ]);
    }
  }
  for (const [j, parent] of trim.entries()) {
    if (!["", "trim-start", "space-first"].includes(parent)) continue;
    wrap.className = "t" + j;
    for (const [i, value] of trim.entries()) {
      para.className = "narrow t" + i;
      rows.push([
        "trim",
        parent,
        value,
        value ? CSS.supports("text-spacing-trim", value) : "-",
        getComputedStyle(para).textSpacingTrim,
        ...[
          "「国」",
          "国国国「国」",
          "国国国<br>「国」",
          "「<span>国</span>」",
          "「国」「国」",
          "国」「国",
        ].map(widths),
      ]);
    }
  }
  return rows;
}
const chrome = await ChromeCdp.launch();
const rows = [];
try {
  for (const [w, h] of [
    [390, 844],
    [1440, 920],
  ]) {
    const page = await chrome.page(w, h);
    await chrome.navigate(page, "data:text/html,<!doctype html><body></body>");
    const result = await chrome.evaluate(
      page,
      "(" +
        check.toString() +
        ")(" +
        [keys, trim, sheet].map((x) => JSON.stringify(x)).join(",") +
        ")",
    );
    for (const row of result) rows.push([w, ...row.map((v) => (v === "" ? "(omitted)" : v))]);
    await chrome.closePage(page);
  }
} finally {
  await chrome.close();
}
fs.writeFileSync(
  out + "/controls.tsv",
  [
    "width\tproperty\tparent\tchild\taccepted\tcomputed\tA\tB\tC\tD\tE\tF",
    ...rows.map((a) => a.join("\t")),
  ].join("\n") + "\n",
);
console.log(rows.length, "computed controls");
