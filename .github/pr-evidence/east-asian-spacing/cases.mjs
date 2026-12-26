import fs from "node:fs";
import { spawnSync } from "node:child_process";
import { pathToFileURL } from "node:url";
import path from "node:path";
import { transformSync } from "esbuild";
const { ChromeCdp } = await import(
  pathToFileURL(path.resolve("adapters/render-web/src/chrome.ts"))
);
const [out, dui] = process.argv.slice(2);
const project = out + "/project";
for (const dir of ["pages", "css"]) fs.mkdirSync(project + "/" + dir, { recursive: true });
const cases = [];
const style =
  'body{margin:0;padding:24px;background:white;color:black;font:24px/40px "Hiragino Sans"}p{margin:0 0 12px}';
function add(name, declaration, strings, extra = "") {
  const source = style + (declaration ? "main{" + declaration + "}" : "") + extra;
  const css = transformSync(source, { loader: "css", minifyWhitespace: true }).code;
  const html =
    '<!DOCTYPE html><html lang="ja"><head><meta charset="utf-8"><title>' +
    name +
    "</title><style>" +
    css +
    "</style></head><body><main>" +
    strings.map((s) => "<p>" + s + "</p>").join("") +
    "</main></body></html>";
  fs.writeFileSync(project + "/css/" + name + ".css", css);
  fs.writeFileSync(project + "/pages/" + name + ".html", html);
  cases.push({ name, declaration, strings, extra, compiledCSS: css.trim() });
}
const mixed = [
  "日本語ABC漢字12月",
  "あA漢9カ。",
  "漢A1字（2026）",
  "漢 A 国 1 字",
  "漢Ａ国１字",
  "国é国",
  "漢A1漢A1漢",
  "漢A<br>1字",
];
const decimal = [
  "漢႐国",
  "あ႓カ",
  "漢꧑国",
  "国𑁦あ",
  "漢၁国",
  "漢௧国",
  "国१字",
  "国１字",
  "漢①国",
  "漢Ⅳ国",
  "漢 ႐ 字",
  "漢、႐。字",
];
const punctuation = [
  "「国」「国」、（国）",
  "漢。」「あ」",
  "漢字漢「国」",
  "漢字漢<br>「国」",
  "漢字漢」「国",
  "「国」「国」",
  "漢字。漢字、漢字。",
  "漢（A）「1」字",
];
const edge = ["日本語 Agx 12", "あいう ABC", "漢A1漢A1漢"];
for (const [key, value] of Object.entries({
  omitted: "",
  normal: "normal",
  off: "no-autospace",
  initial: "initial",
})) {
  const decl = value && "text-autospace:" + value;
  add("mixed-" + key, decl, mixed, "p:nth-child(7){width:84px}");
  add("digits-" + key, decl, decimal);
  add("fractions-" + key, decl, [
    "漢৴国",
    "漢৵国",
    "漢৶国",
    "漢৷国",
    "漢৸国",
    "漢৹国",
    "漢৭国",
    "あ7カ",
    "漢。৴、字",
    "国 ৴ 国",
  ]);
  add("scripts-" + key, decl, [
    "漢𐒠国",
    "漢𑁦国",
    "あ𑃰カ",
    "漢𑄶国",
    "国𑇐字",
    "国𑙐字",
    "漢𖩠国",
    "あ🯰国",
    "国𝟙字",
    "国７字",
  ]);
  add(
    "brahmi-" + key,
    decl,
    ["漢𑁦国あ𑁩カ", "東京𑁦年𑁧月", "日本A𑁨語", "漢𑁦漢𑁦漢", "漢。𑁦、字", "国 𑁦 国"],
    "p:nth-child(4){width:84px}",
  );
}
for (const [key, value] of Object.entries({
  omitted: "",
  normal: "normal",
  all: "space-all",
  start: "trim-start",
  first: "space-first",
})) {
  add(
    "trim-" + key,
    value && "text-spacing-trim:" + value,
    punctuation,
    "p:nth-child(n+3):nth-child(-n+7){width:84px}",
  );
}
for (const [name, value] of Object.entries({
  omitted: "",
  cap: "cap alphabetic",
  ex: "ex alphabetic",
  text: "text text",
  alphabetic: "text alphabetic",
})) {
  add(
    "edge-" + name,
    value && "text-box-edge:" + value,
    edge,
    "p{text-box-trim:trim-both;line-height:60px;background:#dfeeff;margin-bottom:40px}",
  );
}
add(
  "alternate",
  "text-autospace:normal;text-spacing-trim:trim-start",
  [
    "漢A1「漢」「国」",
    "漢A1「漢」「国」",
    "漢A1「漢」「国」",
    "漢A1「漢」「国」",
    "漢A1「漢」「国」",
  ],
  "p:nth-child(2){text-autospace:no-autospace}p:nth-child(3){text-spacing-trim:space-all}p:nth-child(4){text-autospace:initial}p:nth-child(5){text-autospace:inherit;text-spacing-trim:inherit}",
);
add(
  "boundary",
  "text-autospace:normal",
  [
    "漢A1漢A1漢",
    "漢A1漢A1漢",
    "漢A1漢A1漢",
    "漢A1<br>漢A1漢",
    "漢<span>A1</span>漢",
    "漢<span> A1 </span>漢",
    "漢<span>Ａ１</span>漢",
  ],
  "p:nth-child(1){width:84px}p:nth-child(2){width:61px}p:nth-child(3){width:62px}",
);
fs.writeFileSync(out + "/cases.json", JSON.stringify(cases, null, 2) + "\n");
function observe() {
  return [...document.querySelectorAll("p")].map((el) => {
    const r = document.createRange();
    r.selectNodeContents(el);
    const style = getComputedStyle(el);
    const block = el.getBoundingClientRect();
    return {
      autospace: style.textAutospace,
      trim: style.textSpacingTrim,
      edge: style.textBoxEdge,
      text: el.textContent,
      box: [block.x, block.y, block.width, block.height],
      ranges: [...r.getClientRects()].map((c) => [c.x, c.y, c.width, c.height]),
    };
  });
}
const sizes = [
  [390, 844],
  [1440, 920],
];
const chrome = await ChromeCdp.launch();
try {
  for (const [width, height] of sizes) {
    const dir = out + "/" + width;
    for (const folder of ["original", "models", "before", "after"])
      fs.mkdirSync(dir + "/" + folder, { recursive: true });
    const page = await chrome.page(width, height);
    for (const { name } of cases) {
      await chrome.navigate(page, pathToFileURL(project + "/pages/" + name + ".html").href);
      await chrome.evaluate(page, "document.fonts.ready.then(()=>true)", true);
      const report = await chrome.evaluate(page, "(" + observe.toString() + ")()");
      fs.writeFileSync(dir + "/original/" + name + ".json", JSON.stringify(report));
      fs.writeFileSync(dir + "/original/" + name + ".png", await chrome.screenshot(page));
    }
    await chrome.closePage(page);
  }
} finally {
  await chrome.close();
}
const home = out + "/home";
fs.mkdirSync(home);
const run = (...args) => {
  const result = spawnSync(dui, args, {
    encoding: "utf8",
    maxBuffer: 1 << 28,
    env: { ...process.env, HOME: home },
  });
  if (result.status !== 0)
    throw Error(args[0] + ": " + result.stderr.slice(-750) + result.stdout.slice(-350));
  return result.stdout;
};
const env = { language: "en-US", fontMinimums: { hardPx: 0, logicalPx: 6 } };
fs.writeFileSync(
  out + "/inputs.json",
  JSON.stringify({ defaultState: "chrome", states: { chrome: { environment: env } } }),
);
const model = path.join(
  JSON.parse(run("map", project, "--html-dir", "pages")).output,
  "source-model.json",
);
const jobs = [];
for (const [width, height] of sizes) {
  for (const { name } of cases) {
    const dir = out + "/" + width;
    const target = dir + "/models/" + name + ".json";
    run(
      "expand",
      model,
      "--screen",
      "route:/pages/" + name + ".html",
      "--width",
      String(width),
      "--height",
      String(height),
      "--inputs",
      out + "/inputs.json",
      "--out",
      target,
      "--omit-expansion-report",
    );
    jobs.push([target, dir + "/STAGE/" + name + ".png", width, height].join("\t"));
  }
}
for (const stage of ["before", "after"])
  fs.writeFileSync(
    out + "/" + stage + ".tsv",
    jobs.join("\n").replaceAll("/STAGE/", "/" + stage + "/") + "\n",
  );
console.log(jobs.length, "expanded models");
