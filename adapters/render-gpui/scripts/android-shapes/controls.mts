import fs from "node:fs";
import { join } from "node:path";

export const groups = {
  clip: ["overflowClipRadius", 16, 32, 100, 80],
  field: ["overflowClipRadius", 16, 32, 100, 80],
  round: ["overflowClipRadius", 0, 32, 100, 80],
  gap: ["borderDashGap", 3, 8, 90, 50],
  dash: ["borderDashLength", 7, 12, 90, 50],
  size: ["listMarkerSize", 12, 16, 100, 32],
  space: ["listMarkerGap", 6, 12, 100, 32],
} as const;
export type Kind = keyof typeof groups;
export const kinds = Object.keys(groups) as Kind[];
export const phases = ["one", "two", "omitted", "zero", "eight"] as const;
export const cases = kinds.flatMap((kind) => {
  const [property, one, two, width, height] = groups[kind];
  return phases
    .filter((p) => p !== "eight" || kind === "size")
    .map((phase, i) => ({
      kind,
      property,
      name: kind + "_" + phase,
      phase,
      amount: [one, two, -1, 0, 8][i],
      width,
      height,
    }));
});
export type Case = (typeof cases)[number];
export function resources(res: string) {
  fs.mkdirSync(join(res, "layout"), { recursive: true });
  fs.writeFileSync(
    join(res, "..", "shapes.tsv"),
    cases.map((c) => [c.name, c.kind, c.amount, c.width, c.height].join("\t")).join("\n") + "\n",
    { flag: "wx" },
  );
}

export const ordinary =
  "px rem em pt dp vw vh svw svh lvw lvh dvw dvh vmin vmax cqw cqh cqi cqb cqmin cqmax sp".split(
    " ",
  );

export const widths = [2, 4, 10];
export const originals = cases.filter(
  (c) => ["one", "two"].includes(c.phase) && ["dash", "gap", "clip", "round"].includes(c.kind),
);
export const id = (c: Case, stroke: number) => c.kind + "_" + stroke;
