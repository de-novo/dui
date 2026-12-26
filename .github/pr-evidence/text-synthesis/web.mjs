import { withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
import { ChromeCdp } from "../../../adapters/render-web/src/chrome.ts";
import { transformSync } from "esbuild";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { createHash } from "node:crypto";

const [out, cli, draw] = process.argv.slice(2);
const project = out + "/project",
  pages = project + "/pages";
const fonts = pages + "/fonts";
fs.mkdirSync(fonts, { recursive: true });
const files = [
  ["Arial", 400, "normal"],
  ["Arial Bold", 700, "normal"],
  ["Arial Italic", 400, "italic"],
  ["Arial Bold Italic", 700, "italic"],
];
const hashes = {};
let sheets = "";
for (const [i, [file, weight, style]] of files.entries()) {
  const data = fs.readFileSync("/System/Library/Fonts/Supplemental/" + file + ".ttf");
  hashes[file] = createHash("sha256").update(data).digest("hex");
  fs.writeFileSync(fonts + "/" + i + ".ttf", data);
  for (const name of i === 0 ? ["Solo", "Complete"] : ["Complete"]) {
    sheets +=
      "@font-face{font-family:" +
      name +
      ";font-weight:" +
      weight +
      ";font-style:" +
      style +
      ";src:url(fonts/" +
      i +
      ".ttf)}";
  }
}
const retained = fs.readFileSync(path.join(process.env.COMPOSE_CAPTURE, "fonts/ComingSoon.ttf"));
hashes.ComingSoon = createHash("sha256").update(retained).digest("hex");
fs.writeFileSync(fonts + "/single.ttf", retained);
sheets +=
  "@font-face{font-family:Single;font-weight:400;font-style:normal;src:url(fonts/single.ttf)}";
fs.writeFileSync(out + "/fonts.json", JSON.stringify(hashes, null, 2) + "\n");
const names = [];
const requests = {
  bold: "font-weight:700",
  italic: "font-style:italic",
  both: "font-weight:700;font-style:italic",
  oblique: "font-style:oblique",
  regular: "font-style:normal",
};
const controls = [
  ["omitted", "", ""],
  ["disabled", "", "font-synthesis:none"],
  ["auto", "", "font-synthesis-weight:auto;font-synthesis-style:auto"],
  ["inherit-none", "font-synthesis:none", ""],
  ["weight", "font-synthesis:none", "font-synthesis-weight:auto"],
  ["style", "font-synthesis:none", "font-synthesis-style:auto"],
  ["initial", "font-synthesis:none", "font-synthesis:initial"],
  ["unset", "font-synthesis:none", "font-synthesis:unset"],
  ["oblique-only", "font-synthesis:none", "font-synthesis-style:oblique-only"],
  ["inherit", "font-synthesis:none", "font-synthesis:inherit"],
  ["weight-reset", "font-synthesis:none", "font-synthesis-weight:initial"],
  ["style-reset", "font-synthesis:none", "font-synthesis-style:initial"],
];
const manifest = [];
for (const family of ["Solo", "Complete", "Single"])
  for (const [kind, request] of Object.entries(requests)) {
    const sdk = family === "Single";
    const sample = sdk ? "Hamburg" : "Hamburg 107";
    const name = family.toLowerCase() + "-" + kind;
    const css = transformSync(
      sheets +
        "body{margin:0;padding:16px;color:#15264d;background:white;font:" +
        (sdk ? 20 : 32) +
        "px/64px " +
        family +
        ";" +
        (sdk ? request.replace("700", "900") : request) +
        "}p{margin:0}" +
        controls
          .map(
            ([id, parent, child]) => ".p-" + id + "{" + parent + "}.p-" + id + " p{" + child + "}",
          )
          .join(""),
      { loader: "css", minifyWhitespace: true },
    ).code;
    const html =
      '<!doctype html><html lang="en"><head><meta charset="utf-8"><title>' +
      name +
      "</title><style>" +
      css +
      "</style></head><body>" +
      controls.map(([id]) => '<div class="p-' + id + '"><p>' + sample + "</p></div>").join("") +
      "</body></html>";
    fs.writeFileSync(pages + "/" + name + ".html", html);
    names.push(name);
    manifest.push({ name, css });
  }
fs.writeFileSync(out + "/cases.json", JSON.stringify({ manifest, controls }, null, 2) + "\n");
const sizes = [
  [390, 844],
  [1440, 920],
];
function observe() {
  return {
    supports: ["auto", "none", "oblique-only"].map((value) => [
      value,
      CSS.supports("font-synthesis-style", value),
    ]),
    fonts: [...document.fonts].map((f) => [f.family, f.weight, f.style, f.status]),
    rows: [...document.querySelectorAll("p")].map((p) => {
      const s = getComputedStyle(p);
      const range = document.createRange();
      range.selectNodeContents(p);
      return {
        name: p.parentNode.className.slice(2),
        style: s.fontStyle,
        weight: s.fontWeight,
        synthesisWeight: s.fontSynthesisWeight,
        synthesisStyle: s.fontSynthesisStyle,
        y: p.getBoundingClientRect().y,
        width: range.getBoundingClientRect().width,
      };
    }),
  };
}
const chrome = await ChromeCdp.launch();
try {
  for (const [w, h] of sizes) {
    const page = await chrome.page(w, h);
    for (const dir of ["original", "gpui", "models"])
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
for (const [w, h] of sizes) {
  const dest = out + "/" + w + "/models";
  for (const f of fs.readdirSync(mapped).filter((f) => f.startsWith("asset-")))
    fs.copyFileSync(path.join(mapped, f), dest + "/" + f);
  for (const name of names) {
    const file = dest + "/" + name + ".json";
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
    const base = out + "/" + w + "/gpui/" + name;
    jobs.push([file, base + ".png", w, h].join("\t"));
    // Remove each auto from the typed model. Keep the parent that disables synthesis.
    for (const which of ["Weight", "Style"]) {
      const model = JSON.parse(fs.readFileSync(file));
      for (const c of model.components)
        c.root = withoutCell(c.root, "style.fontSynthesis" + which + "=auto");
      const minus = dest + "/" + name + "-without-" + which + ".json";
      fs.writeFileSync(minus, JSON.stringify(model));
      jobs.push([minus, base + "-without-" + which + ".png", w, h].join("\t"));
    }
  }
}
fs.writeFileSync(out + "/web.tsv", jobs.join("\n") + "\n");
execFileSync(draw, [out + "/web.tsv"], { stdio: "inherit" });
