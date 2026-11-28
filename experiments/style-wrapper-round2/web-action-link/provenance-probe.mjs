// Locate a winning declaration in the supplied stylesheets.
// node.style order is not a file source. A winner outside that set is unknown.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import {assignOrigin} from "./provenance.mjs";

const here = dirname(fileURLToPath(import.meta.url));

function nodeWith(order) {
  return {
    id: "probe",
    tag: "div",
    unresolvedStyle: [{ syntax: "class", text: "probe" }],
    style: order.map((file) => ({ from: { location: { file } } })),
  };
}

export async function wrapperAssignment(css, node) {
  const wrapper = await import("../../wrapper-followup/web/wrapper.mjs");
  const plan = wrapper.buildPlan({ components: [{ root: node }] }, css);
  return (plan.nodes || []).flatMap((item) => item.facts || []).map((fact) => ({
    file: fact.source?.location?.file ?? null,
    property: fact.fields?.declarations?.property ?? null,
    value: fact.fields?.declarations?.value ?? null,
  }));
}

export async function compareSuppliedPair(directory = join(here, "provenance")) {
  const early = readFileSync(join(directory, "early.css"), "utf8");
  const late = readFileSync(join(directory, "late.css"), "utf8");
  const sheets = [
    { file: "early.css", css: early },
    { file: "late.css", css: late },
  ];
  const css = early + "\n" + late;
  const neutral = assignOrigin(sheets, nodeWith(["early.css", "late.css"]));
  const reversed = assignOrigin(sheets, nodeWith(["late.css", "early.css"]));
  const orders = [];
  for (const order of [["early.css", "late.css"], ["late.css", "early.css"]]) {
    const wrapper = await wrapperAssignment(css, nodeWith(order));
    const color = wrapper.find((fact) => fact.property === "color") || null;
    const located = assignOrigin(sheets, nodeWith(order));
    orders.push({
      nodeStyleOrder: order,
      wrapper: color,
      neutral: located,
      wrapperFileFollowsNodeStyleOrder: color?.file === order[0],
      neutralIgnoresNodeStyleOrder: located.status === "located" && located.winners.every((item) => item.file === neutral.winners[0]?.file),
    });
  }
  const unknownNode = nodeWith(["late.css"]);
  const unknownSheets = [{ file: "other.css", css: ".other { color: #333333; }" }];
  const unknown = assignOrigin(unknownSheets, unknownNode);
  const wrapperUnknown = await wrapperAssignment(css, unknownNode);
  return {
    sheets: ["early.css", "late.css"],
    sourceOrder: "early.css then late.css",
    neutral,
    reversedNeutral: reversed,
    orders,
    unknown: {
      supplied: unknownSheets.map((sheet) => sheet.file),
      nodeStyleOrder: ["late.css"],
      neutral: unknown,
      wrapper: wrapperUnknown.find((fact) => fact.property === "color") || null,
    },
  };
}
