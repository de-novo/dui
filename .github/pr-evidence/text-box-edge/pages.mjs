import { ChromeCdp } from "../../../adapters/render-web/src/chrome.ts";
import { transformSync } from "esbuild";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const [out, cli, draw] = process.argv.slice(2);
const project = out + "/project",
  pages = project + "/pages";
fs.mkdirSync(pages, { recursive: true });
// The archived model and Chrome read the very same fixture. No system font lookup.
fs.linkSync("adapters/render-web/fixtures/cell-fonts/cell-optical.ttf", pages + "/face.ttf");
const edges = [
  "auto",
  "text",
  "text text",
  "text alphabetic",
  "cap text",
  "cap alphabetic",
  "ex text",
  "ex alphabetic",
];
const groups = {
  edges: edges.map((edge) => [edge, "text-box-trim:trim-both;text-box-edge:" + edge]),
  cascade: [
    ["absent", "text-box-trim:trim-both"],
    ["inherit", "text-box-trim:trim-both;text-box-edge:inherit"],
    ["token", "text-box-trim:trim-both;text-box-edge:var(--edge)"],
    ["initial", "text-box-trim:trim-both;text-box-edge:initial"],
    ["unset", "text-box-trim:trim-both;text-box-edge:unset"],
    ["normal", "text-box:normal"],
    ["trim alone", "text-box:trim-both"],
    ["edge alone", "text-box:ex alphabetic"],
  ],
  sides: [
    ["no declaration", ""],
    ["none", "text-box-trim:none"],
    ["start", "text-box-trim:trim-start"],
    ["end", "text-box-trim:trim-end"],
    ["both", "text-box-trim:trim-both"],
    ["override", "text-box:trim-both cap alphabetic", "text-box-edge:ex text"],
    ["child trim", "text-box:trim-start cap alphabetic", "text-box:trim-end ex alphabetic"],
    ["smaller", "text-box:trim-both cap alphabetic", "font-size:20px"],
  ],
  stops: [
    ["top", "padding-top:5px"],
    ["bottom", "border-bottom:3px solid #259a87"],
    ["both", "padding:5px"],
    ["flex", "display:flex"],
    ["grid", "display:grid"],
    ["own trim", "padding:3px;text-box:ex alphabetic"],
    ["flow root", "display:flow-root"],
    ["zero", "padding:0;border:0"],
  ].map(([name, child]) => [name, "text-box:cap alphabetic", child]),
  flow: [
    ["nested", "<div><div>AB</div></div>"],
    ["siblings", "<div>AB</div><div>XY</div>"],
    ["hidden", "<div style='display:none'>HH</div><div>AB</div>"],
    ["absolute", "<div style='position:absolute;right:0'>XX</div><div>AB</div>"],
    ["empty", "<div></div><div>AB</div>"],
    ["two lines", "<div>AB<br>XY</div>"],
    ["direct", "AB"],
    ["middle", "<div>AB</div><div>XY</div><div>CD</div>"],
  ].map(([name, html]) => [
    name,
    "text-box:cap alphabetic;font-size:20px;line-height:36px",
    "",
    html,
  ]),
};
const names = Object.keys(groups),
  sizes = [
    [390, 844],
    [1440, 920],
  ];
for (const [group, rows] of Object.entries(groups)) {
  const css = transformSync(
    `@font-face{font-family:Edge;src:url(face.ttf)}body{margin:0;padding:16px;background:white;font:30px/60px Edge;color:#173867;font-optical-sizing:none}article{height:100px;position:relative;text-box-edge:cap alphabetic;--edge:ex text}section{background:#d9ecff}footer{height:4px;background:#156c67}` +
      rows
        .map(([, a, b], i) => ".r" + i + " section{" + a + "}.r" + i + " div{" + (b ?? "") + "}")
        .join(""),
    { loader: "css", minifyWhitespace: true },
  ).code;
  const html =
    '<!doctype html><html lang="en"><head><meta charset="utf-8"><title>' +
    group +
    "</title><style>" +
    css +
    "</style></head><body>" +
    rows
      .map(
        ([, , , html], i) =>
          '<article class="r' +
          i +
          '"><section>' +
          (html ?? "<div>ABXY</div>") +
          "</section><footer></footer></article>",
      )
      .join("") +
    "</body></html>";
  fs.writeFileSync(pages + "/" + group + ".html", html);
}
fs.writeFileSync(out + "/groups.json", JSON.stringify(groups, null, 2) + "\n");
function observe() {
  const edges = ["text", "cap", "ex", "ideographic", "ideographic-ink"].flatMap((x) =>
    ["text", "alphabetic", "ideographic", "ideographic-ink"].map((y) => x + " " + y),
  );
  return {
    supported: ["auto", "text", "cap", "ex", "ideographic", "ideographic-ink", ...edges].filter(
      (e) => CSS.supports("text-box-edge", e),
    ),
    loaded: [...document.fonts].map((f) => [f.family, f.status]),
    rows: [...document.querySelectorAll("section")].map((s) => {
      const d = s.querySelector("div") ?? s,
        r = document.createRange();
      r.selectNodeContents(s);
      return {
        trim: getComputedStyle(s).textBoxTrim,
        edge: getComputedStyle(s).textBoxEdge,
        childEdge: getComputedStyle(d).textBoxEdge,
        y: s.getBoundingClientRect().y,
        height: s.getBoundingClientRect().height,
        textY: r.getBoundingClientRect().y,
      };
    }),
  };
}
const chrome = await ChromeCdp.launch();
try {
  for (const [w, h] of sizes) {
    const page = await chrome.page(w, h);
    for (const dir of ["original", "gpui"])
      fs.mkdirSync(out + "/" + w + "/" + dir, { recursive: true });
    for (const name of names) {
      await chrome.navigate(page, pathToFileURL(pages + "/" + name + ".html").href);
      await chrome.evaluate(page, "document.fonts.ready.then(()=>true)", true);
      const obs = await chrome.evaluate(page, "(" + observe.toString() + ")()");
      const base = out + "/" + w + "/original/" + name;
      fs.writeFileSync(base + ".json", JSON.stringify(obs));
      fs.writeFileSync(base + ".png", await chrome.screenshot(page));
    }
    await chrome.closePage(page);
  }
} finally {
  await chrome.close();
}
const home = out + "/home";
fs.mkdirSync(home);
const run = (...args) =>
  execFileSync(cli, args, {
    encoding: "utf8",
    maxBuffer: 1 << 27,
    env: { ...process.env, HOME: home },
  });
const mapped = JSON.parse(run("map", project, "--html-dir", "pages")).output;
const jobs = [];
for (const [w, h] of sizes)
  for (const name of names) {
    const file = path.join(mapped, w + "-" + name + ".json");
    run(
      "expand",
      path.join(mapped, "source-model.json"),
      "--screen",
      "route:/pages/" + name + ".html",
      "--width",
      String(w),
      "--height",
      String(h),
      "--out",
      file,
      "--omit-expansion-report",
    );
    const gpui = out + "/" + w + "/gpui/" + name;
    fs.writeFileSync(
      gpui + ".model.json",
      JSON.stringify(JSON.parse(fs.readFileSync(file)).components[0].root),
    );
    jobs.push([file, gpui + ".png", w, h].join("\t"));
  }
fs.writeFileSync(out + "/web.tsv", jobs.join("\n") + "\n");
execFileSync(draw, [out + "/web.tsv"], { stdio: "inherit" });
