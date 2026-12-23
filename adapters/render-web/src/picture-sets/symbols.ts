import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { adapterRoot, type Json } from "../cells.js";
import { type SceneNode } from "../fixturelib.js";
import { Style, files, el, div, run, picture } from "./kit.js";

export function symbolPictures(): void {
  {
    const font = (name: string): string => {
      const bytes = readFileSync(resolve(adapterRoot, "fixtures/icon-fonts", name));
      const extension = name.split(".").at(-1);
      const asset = `asset-${createHash("sha256").update(bytes).digest("hex")}.${extension}`;
      files.set(asset, bytes);
      return asset;
    };
    const plain = font("material-icons.ttf");
    const variable = font("material-symbols.ttf");
    const icon = (symbol: Json, style: Style): SceneNode => ({
      ...el("Icon", style),
      symbol,
    });
    const glyph = (set: string, name: string, asset: string, code: number): Json => ({
      set,
      name,
      glyph: { character: String.fromCodePoint(code), families: [], asset },
    });
    const home = glyph("material-icons", "home", plain, 0xe88a);
    const symbol = glyph("material-symbols", "favorite", variable, 0xe87d);
    // Half of it at the 0.3 of the two-tone icons, and a ring by the even-odd rule.
    const drawing: Json = {
      set: "custom",
      name: "target",
      drawing: {
        width: 24,
        height: 24,
        paths: [
          { data: "M2 2H22V22H2ZM6 6V18H18V6Z", evenOdd: true },
          { data: "M12 6H18V18H12Z", opacity: 0.3 },
        ],
      },
    };
    const row = (...children: SceneNode[]) => [
      div({ display: "flex", color: "#0040c0" }, children),
    ];
    picture(
      "symbol",
      "glyph",
      row(
        icon(home, { fontSize: "24px" }),
        icon(home, { fontSize: "48px" }),
        icon(home, {
          fontSize: "40px",
          width: "80px",
          height: "64px",
          background: "#eeeeee",
        }),
        icon(home, { fontSize: "24px", color: "#ff000080" }),
      ),
    );
    const axes = (...values: [string, number][]): Json => ({
      kind: "fontVariationAxes",
      axes: values.map(([tag, amount]) => ({
        tag,
        value: amount,
        origin: "explicit",
      })),
    });
    picture(
      "symbol",
      "axes",
      row(
        icon(symbol, { fontSize: "48px" }),
        icon(symbol, { fontSize: "48px", fontVariationAxes: axes(["FILL", 1]) }),
        icon(symbol, {
          fontSize: "48px",
          fontVariationAxes: axes(["opsz", 48], ["wght", 700]),
        }),
        icon(symbol, {
          fontSize: "48px",
          fontVariationAxes: axes(["GRAD", 200]),
        }),
        icon(symbol, { fontSize: "40px", fontWeight: 200 }),
      ),
    );
    picture(
      "symbol",
      "drawing",
      row(
        icon(drawing, { fontSize: "24px" }),
        icon(drawing, { fontSize: "48px", color: "#ff8000" }),
        icon(drawing, {
          fontSize: "24px",
          width: "60px",
          height: "72px",
          background: "#eeeeee",
        }),
        icon(drawing, {
          width: "60px",
          height: "72px",
          replacedContentFit: "contain",
        }),
      ),
    );
    picture("symbol", "wide-drawing-in-text", [
      div({ lineHeight: "40px" }, [
        run("One "),
        icon({ ...drawing, drawing: { ...drawing.drawing, width: 48 } }, { fontSize: "20px" }),
        run(" six"),
      ]),
    ]);
  }
}
