#!/usr/bin/env node
// Writes the generated parts of docs/{en,ko,zh-CN}/render-gpui.md from rules/render/gpui.json
// and the committed verdicts: the status line, the cell result and the commands. Each part
// stands between `<!-- gpui-column:NAME:start -->` and `<!-- gpui-column:NAME:end -->`; the
// rest of each document is written by people and stays as it is. A missing marker fails.
//   node adapters/render-gpui/scripts/update-docs.mjs [--check]
// --check writes nothing and fails when a document is not as this script would write it.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { repoRoot } from "./cells.mjs";
import { readVerdicts } from "./picture-verdicts.mjs";

/** The names of the generated parts, in the order they stand in each document. */
export const PARTS = ["status", "results", "commands"];

const marker = (name, side) => `<!-- gpui-column:${name}:${side} -->`;

/** The document with each generated part replaced; a part without its markers fails. */
export function replaceParts(text, parts, file = "the document") {
  let out = text;
  for (const [name, content] of Object.entries(parts)) {
    const [start, end] = [marker(name, "start"), marker(name, "end")];
    const from = out.indexOf(start);
    const to = out.indexOf(end);
    if (from < 0 || to < from || out.indexOf(start, from + 1) >= 0)
      throw new Error(`${file} needs one ${start} … ${end} part`);
    out = `${out.slice(0, from + start.length)}\n${content}\n${out.slice(to)}`;
  }
  return out;
}

/** The counts of the column that the documents give. */
export function columnResults(column) {
  const count = (test) => column.cells.filter(test).length;
  const detailed = (start) => (cell) => cell.reason === "no-official-renderer-proof" && cell.detail.startsWith(start);
  const results = {
    total: column.cells.length,
    proven: count((cell) => cell.status === "supported" && cell.fixture.startsWith("adapters/render-web/")),
    hostProven: count((cell) => cell.status === "supported" && cell.fixture.startsWith("rules/controls/")),
    differs: count((cell) => cell.reason === "assertion-failed"),
    chrome: count(detailed("Chrome cannot draw")),
    webNotDrawn: count(detailed("the web renderer does not draw")),
    webUnproven: count(detailed("the web renderer's picture")),
    placeholder: count((cell) => cell.reason === "placeholder-only"),
  };
  const named = Object.entries(results).filter(([name]) => name !== "total");
  if (named.reduce((sum, [, value]) => sum + value, 0) !== results.total)
    throw new Error("a GPUI column row has a result the docs do not name");
  return { ...results, allProven: results.proven + results.hostProven, notProven: results.chrome + results.webNotDrawn + results.webUnproven };
}

/** The properties with the most cells whose pictures differ from Chrome's, as table rows. */
function differingRows(column) {
  const differing = new Map();
  for (const cell of column.cells.filter((entry) => entry.reason === "assertion-failed")) {
    const property = cell.cell.split("=")[0];
    differing.set(property, (differing.get(property) ?? 0) + 1);
  }
  return [...differing.entries()]
    .sort(([a, x], [b, y]) => y - x || a.localeCompare(b))
    .slice(0, 20)
    .map(([property, cells]) => `| \`${property}\` | ${cells} |`);
}

const link = (file, label = file) => `[\`${label}\`](../../${file})`;

function commands(options) {
  return `\`\`\`sh
# Build the tool that draws models without a window.
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \\
  --target-dir adapters/render-gpui/target

# Compare every cell model with Chrome and record the verdicts.
node adapters/render-gpui/scripts/compare-chrome-pictures.mjs ${options} --verdicts

# Compare some models again; the verdicts of the others are kept.
node adapters/render-gpui/scripts/compare-chrome-pictures.mjs ${options} --verdicts --filter style.wrapShape

# Record what a platform host's pictures prove of the values Chrome cannot draw
# (a whole run in the host's own look; see compare-platform-pictures.mjs for each host).
node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host gtk --proofs

# Regenerate and validate the GPUI column and these documents.
node adapters/render-gpui/scripts/generate-column.mjs
node adapters/render-gpui/scripts/check-column.mjs
node adapters/render-gpui/scripts/update-docs.mjs --check

# Build the standalone fixture crate and validate the models and viewer metadata.
cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml
node adapters/render-gpui/scripts/check-fixtures.mjs

# Capture the smoke fixture manually.
node adapters/render-gpui/scripts/capture.mjs \\
  --input adapters/render-gpui/fixtures/basic.json \\
  --width 390 --height 844 \\
  --out adapters/render-gpui/target/basic-390x844.png
\`\`\``;
}

function en(r, verdicts, rows) {
  const status = `> Status: dui 0.4 G3 experimental implementation for the cell-proof column (${r.allProven} of ${r.total} cells are proven: dui paints ${r.proven} of their models as Chrome does and ${r.hostProven} as a platform host's toolkit does; ${r.differs} differ from Chrome's pictures; ${r.notProven} cannot be proven by a picture of Chrome or a host, which says nothing about whether dui draws them; ${r.placeholder} are unresolved values drawn as placeholders) and the shipped GPUI WebAssembly viewer (\`dui.sh/demo/\`, \`dui open\`).`;
  const results = `The inventory is the one of the web column: **${r.total} cells**, which ${link("adapters/render-web/src/cells.ts")} derives from the model validator into ${link("rules/render/web.json")}. ${link("rules/render/gpui.json")} gives each cell the result of the committed picture verdicts in ${link("adapters/render-gpui/fixtures/picture-verdicts.json")} (${verdicts.chrome}, \`${verdicts.options.join(" ")}\`) and of the platform hosts' proofs in ${link("adapters/render-gpui/fixtures/platform-verdicts.json")}.

| Result | Cells |
|---|---:|
| Proven: dui paints the model as Chrome does | ${r.proven} |
| Proven: Chrome cannot draw the value, and dui paints it as a platform host does | ${r.hostProven} |
| Different from Chrome's picture (\`assertion-failed\`) | ${r.differs} |
| Not proven: Chrome cannot draw the value (\`no-official-renderer-proof\`) | ${r.chrome} |
| Not proven: the web renderer does not draw the value yet (\`no-official-renderer-proof\`) | ${r.webNotDrawn} |
| Not proven: the web renderer's own picture of the value is not proven (\`no-official-renderer-proof\`) | ${r.webUnproven} |
| Unresolved value, drawn as a placeholder (\`placeholder-only\`) | ${r.placeholder} |
| **Total** | **${r.total}** |

A cell is proven when the web column proves the web renderer's picture of its model against Chrome's own drawing and dui paints the same model as Chrome paints it through the web renderer. "Not proven" means that no picture proves the cell; it does not mean that dui draws nothing. A value that Chrome cannot draw is proven instead by a picture of a platform host (\`compare-platform-pictures.mjs --proofs\`): dui's picture must equal the host's, the model must declare the value, and drawing it without the value must change the picture. The same value in another unit, as \`clamp\`, as a token or inherited is proven when the proven picture drawn with it is byte for byte the same. The detail of every other such cell says what the hosts found, or that no host picture uses it.

Two pictures are equal when at most 8 pixels differ by more than 24 in a colour channel beyond the range of the neighbouring pixels of the other picture, so antialiasing does not count. The \`detail\` of each unsupported row says why in plain words, with what dui reports for the model. \`check-column.mjs\` checks every row against the verdicts without drawing.

${rows.length ? `The properties with the most cells whose pictures differ from Chrome's:\n\n| Property | Cells |\n|---|---:|\n${rows.join("\n")}` : "No cell's picture differs from Chrome's."}`;
  return { status, results, commands: commands(verdicts.options.join(" ")) };
}

function ko(r, verdicts, rows) {
  const status = `> 상태: 셀 증명 열 기준 dui 0.4 G3 실험 구현(${r.total}개 셀 중 ${r.allProven}개가 증명됨: dui가 그중 ${r.proven}개의 모델을 Chrome과 같게, ${r.hostProven}개를 플랫폼 호스트의 툴킷과 같게 그림. ${r.differs}개는 Chrome 그림과 다름. ${r.notProven}개는 Chrome이나 호스트의 그림으로 증명할 수 없으며, 이는 dui가 그것을 그리는지와 무관함. ${r.placeholder}개는 placeholder로 그리는 미해결 값)이며, 출시된 GPUI WebAssembly 뷰어(\`dui.sh/demo/\`, \`dui open\`)를 제공한다.`;
  const results = `인벤토리는 웹 column과 같습니다. **${r.total}개 셀**이며, ${link("adapters/render-web/src/cells.ts")}가 모델 validator에서 ${link("rules/render/web.json")}으로 도출합니다. ${link("rules/render/gpui.json")}은 각 셀에 ${link("adapters/render-gpui/fixtures/picture-verdicts.json")}의 커밋된 그림 판정(${verdicts.chrome}, \`${verdicts.options.join(" ")}\`)과 ${link("adapters/render-gpui/fixtures/platform-verdicts.json")}의 플랫폼 호스트 증명 결과를 줍니다.

| 결과 | 셀 |
|---|---:|
| 증명됨: dui가 모델을 Chrome과 같게 그립니다 | ${r.proven} |
| 증명됨: Chrome은 이 값을 그릴 수 없고, dui가 플랫폼 호스트와 같게 그립니다 | ${r.hostProven} |
| Chrome 그림과 다름 (\`assertion-failed\`) | ${r.differs} |
| 증명 없음: Chrome이 이 값을 그릴 수 없음 (\`no-official-renderer-proof\`) | ${r.chrome} |
| 증명 없음: 웹 렌더러가 아직 이 값을 그리지 않음 (\`no-official-renderer-proof\`) | ${r.webNotDrawn} |
| 증명 없음: 이 값에 대한 웹 렌더러 자체의 그림이 증명되지 않음 (\`no-official-renderer-proof\`) | ${r.webUnproven} |
| 미해결 값, placeholder로 그림 (\`placeholder-only\`) | ${r.placeholder} |
| **합계** | **${r.total}** |

웹 column이 그 모델에 대한 웹 렌더러의 그림을 Chrome 자체 그림과 대조해 증명하고, dui가 같은 모델을 Chrome이 웹 렌더러를 거쳐 그리는 것과 같게 그릴 때 셀이 증명됩니다. "증명 없음"은 어떤 그림도 그 셀을 증명하지 못한다는 뜻이지, dui가 아무것도 그리지 않는다는 뜻이 아닙니다. Chrome이 그릴 수 없는 값은 대신 플랫폼 호스트의 그림으로 증명합니다(\`compare-platform-pictures.mjs --proofs\`). dui의 그림이 호스트의 그림과 같고, 모델이 그 값을 선언하며, 그 값 없이 그리면 그림이 달라져야 합니다. 같은 값을 다른 단위, \`clamp\`, 토큰, 상속으로 쓴 셀은 증명된 그림을 그렇게 그려 바이트까지 같을 때 증명됩니다. 그 밖의 셀은 detail에 호스트에서 찾은 것이나 그 값을 쓰는 호스트 그림이 없다는 것을 적습니다.

두 그림은 다른 그림의 이웃 픽셀 범위를 색 채널에서 24보다 더 벗어나는 픽셀이 8개 이하일 때 같습니다. 따라서 안티에일리어싱은 세지 않습니다. unsupported 행마다 \`detail\`이 그 이유와 dui가 모델에 대해 보고한 내용을 쉬운 말로 적습니다. \`check-column.mjs\`는 그리지 않고 모든 행을 판정과 대조합니다.

${rows.length ? `Chrome 그림과 다른 셀이 가장 많은 속성:\n\n| 속성 | 셀 |\n|---|---:|\n${rows.join("\n")}` : "Chrome 그림과 다른 셀은 없습니다."}`;
  return { status, results, commands: commands(verdicts.options.join(" ")) };
}

function zh(r, verdicts, rows) {
  const status = `> 状态：单元证明列为 dui 0.4 G3 实验实现（${r.total} 个单元中 ${r.allProven} 个已证明：其中 ${r.proven} 个 dui 绘制其模型与 Chrome 相同，${r.hostProven} 个与平台宿主的工具包相同；${r.differs} 个与 Chrome 的图片不同；${r.notProven} 个无法用 Chrome 或宿主的图片证明，这与 dui 是否绘制它们无关；${r.placeholder} 个是绘制为占位符的未解析值），同时提供已发布的 GPUI WebAssembly 查看器（\`dui.sh/demo/\`、\`dui open\`）。`;
  const results = `清单与 Web column 相同：**${r.total} 个单元**，由 ${link("adapters/render-web/src/cells.ts")} 从模型 validator 推导到 ${link("rules/render/web.json")}。${link("rules/render/gpui.json")} 为每个单元给出 ${link("adapters/render-gpui/fixtures/picture-verdicts.json")} 中已提交图片判定（${verdicts.chrome}，\`${verdicts.options.join(" ")}\`）以及 ${link("adapters/render-gpui/fixtures/platform-verdicts.json")} 中平台宿主证明的结果。

| 结果 | 单元 |
|---|---:|
| 已证明：dui 绘制模型与 Chrome 相同 | ${r.proven} |
| 已证明：Chrome 无法绘制该值，dui 绘制它与平台宿主相同 | ${r.hostProven} |
| 与 Chrome 的图片不同（\`assertion-failed\`） | ${r.differs} |
| 未证明：Chrome 无法绘制该值（\`no-official-renderer-proof\`） | ${r.chrome} |
| 未证明：Web 渲染器尚未绘制该值（\`no-official-renderer-proof\`） | ${r.webNotDrawn} |
| 未证明：Web 渲染器自身对该值的图片尚未证明（\`no-official-renderer-proof\`） | ${r.webUnproven} |
| 未解析的值，绘制为占位符（\`placeholder-only\`） | ${r.placeholder} |
| **合计** | **${r.total}** |

当 Web column 已将 Web 渲染器对该模型的图片与 Chrome 自身的绘制对照证明，并且 dui 绘制同一模型与 Chrome 经由 Web 渲染器绘制的相同时，单元即已证明。“未证明”表示没有图片证明该单元，并不表示 dui 什么都不画。Chrome 无法绘制的值改由平台宿主的图片证明（\`compare-platform-pictures.mjs --proofs\`）：dui 的图片必须与宿主的相同，模型必须声明该值，且去掉该值重新绘制时图片必须改变。以其他单位、\`clamp\`、令牌或继承写出的同一值，在用它重绘已证明的图片且逐字节相同时即已证明。其余此类单元的 detail 写明宿主的发现，或没有宿主图片使用该值。

当与另一张图片相邻像素范围在某个颜色通道上相差超过 24 的像素不超过 8 个时，两张图片视为相同，因此不计抗锯齿。每个 unsupported 行的 \`detail\` 用通俗的话说明原因以及 dui 对该模型的报告。\`check-column.mjs\` 不绘制，逐行与判定核对。

${rows.length ? `与 Chrome 图片不同的单元最多的属性：\n\n| 属性 | 单元 |\n|---|---:|\n${rows.join("\n")}` : "没有单元的图片与 Chrome 的不同。"}`;
  return { status, results, commands: commands(verdicts.options.join(" ")) };
}

/** Writes (or with `check`, compares) the generated parts of the three documents. */
export function updateDocs({ check = false, root = repoRoot } = {}) {
  const column = JSON.parse(fs.readFileSync(path.join(root, "rules/render/gpui.json"), "utf8"));
  const verdicts = readVerdicts();
  const results = columnResults(column);
  const rows = differingRows(column);
  const stale = [];
  for (const [language, parts] of [["en", en], ["ko", ko], ["zh-CN", zh]]) {
    const file = path.join(root, "docs", language, "render-gpui.md");
    const before = fs.readFileSync(file, "utf8");
    const after = replaceParts(before, parts(results, verdicts, rows), path.relative(root, file));
    if (after === before) continue;
    stale.push(path.relative(root, file));
    if (!check) fs.writeFileSync(file, after);
  }
  return { results, stale };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const check = process.argv.includes("--check");
  const { results, stale } = updateDocs({ check });
  if (check && stale.length) {
    console.error(`not as update-docs.mjs writes them: ${stale.join(", ")}; run update-docs.mjs`);
    process.exit(1);
  }
  console.log(`${check ? "checked" : "updated"} GPUI docs: ${results.allProven}/${results.total} proven, ${results.hostProven} by platform hosts`);
}
