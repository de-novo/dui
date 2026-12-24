// Generate static links so the gallery works before any JavaScript has loaded.
import assert from "node:assert/strict";
import fs from "node:fs";
import { projects } from "./prepare-showcase.mts";

const escapeText = (s: string) =>
  s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
const entries = projects.map(
  ({ key, name, project, commit, license, licenseSha256, route, stack, archive, canvasSha256 }) => {
    const repo = "https://github.com/" + project;
    const text = fs.readFileSync("fixtures/showcase/" + key + "/LICENSE", "utf8");
    const copyright = text
      .split(/\r?\n/)
      .filter((line) => /^copyright/i.test(line.trim()))
      .join(" ");
    return {
      key,
      name,
      project,
      repo,
      commit,
      license,
      licenseSha256,
      copyright,
      route,
      stack,
      canvas: !!archive || !!canvasSha256,
      ...(canvasSha256 ? { canvasOnly: true } : {}),
      notice: "./demo/archive/" + key + "/LICENSE",
    };
  },
);
const cards = entries
  .map(
    ({
      key,
      name,
      repo,
      commit,
      route,
      stack,
      canvas,
      canvasOnly,
      notice,
    }) => `          <article class="card oss-card">
            <div class="oss-top">
              <h3>${escapeText(name)}</h3>
              <a class="oss-repo" href="${notice}">MIT</a>
            </div>
            <p class="oss-stack">${escapeText(stack)}</p>
            <p><a class="oss-repo" href="${repo}/tree/${commit}">${commit.slice(0, 8)}</a> · <code>${escapeText(route)}</code></p>
            <div class="oss-actions">
              ${canvasOnly ? `<a class="btn btn-primary" href="./demo/?run=${key}" data-phone-width="390" data-i18n="ossCanvas">Open canvas</a>` : `<a class="btn btn-primary" href="./demo/?run=${key}&amp;view=compare" data-i18n="ossCompare">Compare screens</a>`}${
                canvas && !canvasOnly
                  ? `
              <a class="oss-repo" href="./demo/?run=${key}" data-i18n="ossCanvas">Open canvas</a>`
                  : ""
              }
            </div>
          </article>`,
  )
  .join("\n");
function sync(file: string, value: string) {
  if (process.argv.includes("--check"))
    assert.equal(
      fs.readFileSync(file, "utf8"),
      value,
      "Run node scripts/showcase-site.mts to update " + file,
    );
  else fs.writeFileSync(file, value);
}
const html = fs.readFileSync("site/public/showcase.html", "utf8");
const start = html.indexOf('        <div class="oss-grid">');
const end = html.indexOf('        <p class="license-note">', start);
assert(start > 0 && end > start);
sync(
  "site/public/showcase.html",
  html.slice(0, start) +
    '        <div class="oss-grid">\n' +
    cards +
    "\n        </div>\n" +
    html.slice(end),
);
sync("site/public/showcase-licenses.json", JSON.stringify(entries, null, 2) + "\n");
