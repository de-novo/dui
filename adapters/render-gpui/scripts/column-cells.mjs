// The rows of the GPUI column, derived from the web column and the committed picture
// verdicts (picture-verdicts.mjs). A cell is supported when the web renderer's picture of
// its model is proven against Chrome's own drawing (rules/render/web.json) and dui paints
// the same model as Chrome paints it through the web renderer. Every other cell says why
// in plain words. A cell whose value Chrome cannot draw is proven instead by a picture of a
// platform host that uses the value (platform-proofs.mjs), when there is one.

import { cellFindings, isProof } from "./platform-proofs.mjs";

/** The picture name of a cell, as compare-chrome-pictures.mjs names the cell's model. */
export function pictureName(cell) {
  return cell.replaceAll("=", "--").replaceAll(":", "@");
}

const UNRESOLVED =
  "an unresolved value is drawn as a labelled placeholder, so there is no value to compare with Chrome";

/** Why Chrome gives no proven picture of a cell the web column does not prove. */
const WEB_WITHOUT_PICTURE = {
  "no-official-renderer-proof":
    "Chrome cannot draw this value, so no picture of Chrome proves it; this says nothing about whether dui draws it",
  "not-implemented":
    "the web renderer does not draw this value yet, so Chrome gives no picture to compare",
  "assertion-failed":
    "the web renderer's picture of this value differs from Chrome's own drawing, so Chrome's picture of the model proves nothing",
  "placeholder-only": UNRESOLVED,
};

function unsupported(cell, reason, detail) {
  return { cell, status: "unsupported", reason, detail };
}

/** The row of a cell Chrome cannot draw: proven by a host picture, or why none proves it. */
function hostProven(cell, detail, proofs) {
  const findings = cellFindings(proofs, cell);
  const proof = findings.find(({ finding }) => isProof(finding));
  if (!proof) {
    const said = findings.map(({ host, finding }) => `${host} host: ${finding}`).join("; ");
    return unsupported(cell, "no-official-renderer-proof", `${detail}; ${said || "no host picture uses it"}`);
  }
  const shown = proof.finding.startsWith("shown in ");
  const picture = shown ? proof.finding.slice("shown in ".length) : proof.finding.slice("same picture as the proven ".length).split(" with ")[0];
  const { host, source, options } = proofs.hosts[proof.host];
  return {
    cell,
    status: "supported",
    mapping: `dui paints the cell's model as the ${host} host's toolkit draws it`,
    fixture: `rules/controls/measured/${host}.v1.json`,
    check: ["node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host", host, ...options, "--filter", picture.split(" ")[0]].join(" "),
    detail: shown
      ? `${source}: dui's picture of ${picture} is equal to the host's, and drawing it without the value changes it`
      : `${source}: ${proof.finding}, whose picture is equal to the host's`,
  };
}

/** The column row of one cell. */
export function columnCell(cell, webRow, verdicts, proofs = { hosts: {}, cells: {} }) {
  if (cell.endsWith("=unresolved")) return unsupported(cell, "placeholder-only", UNRESOLVED);
  if (!webRow) throw new Error(`${cell} is not in the web column`);
  if (webRow.status !== "supported") {
    const detail = WEB_WITHOUT_PICTURE[webRow.reason];
    if (!detail) throw new Error(`${cell}: no words for the web reason ${webRow.reason}`);
    if (webRow.reason === "no-official-renderer-proof") return hostProven(cell, detail, proofs);
    const reason = webRow.reason === "placeholder-only" ? "placeholder-only" : "no-official-renderer-proof";
    return unsupported(cell, reason, detail);
  }
  const name = pictureName(cell);
  const verdict = verdicts.pictures[name];
  if (verdict === undefined) throw new Error(`no picture verdict for ${cell}; run the comparison`);
  if (verdict === "equal") {
    return {
      cell,
      status: "supported",
      mapping: "dui paints the cell's model as Chrome paints it through the web renderer",
      fixture: webRow.fixture,
      check: `node adapters/render-gpui/scripts/compare-chrome-pictures.mjs ${verdicts.options.join(" ")} --filter ${name}.json`,
    };
  }
  if (verdict.startsWith("not drawn by Chrome"))
    return unsupported(cell, "no-official-renderer-proof", `Chrome cannot draw this model (${verdict})`);
  if (verdict.startsWith("no picture: "))
    return unsupported(cell, "assertion-failed", `dui draws no picture of this model: ${verdict.slice(12)}`);
  const reports = verdict.startsWith("differs; ") ? verdict.slice("differs".length) : "";
  return unsupported(cell, "assertion-failed", `dui's picture of this model differs from Chrome's${reports}`);
}

/** The rows of every cell of the inventory. */
export function columnCells(inventory, web, verdicts, proofs) {
  const webRows = new Map(web.cells.map((row) => [row.cell, row]));
  return inventory.map((cell) => columnCell(cell, webRows.get(cell), verdicts, proofs));
}
