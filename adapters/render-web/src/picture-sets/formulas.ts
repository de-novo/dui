// Pictures of whole formulas (MathML Core). They draw with cell-math.ttf, whose MATH table is
// the same on every machine, and every part carries what the user agent sheet of MathML Core
// (appendix A) declares for it, as expansion writes it.
import { cellFont } from "../cell-fonts.js";
import type { SceneNode } from "../fixturelib.js";
import { div, el, picture, run, type Style } from "./kit.js";

const FONT = [cellFont("cell-math.ttf", "DuiCellMath")];
const PART: Style = { display: "block math", fontSize: "math" };
const SMALLER: Style = { mathStyle: "compact", mathDepth: "add(1)" };

const token = (tag: string, text: string, style: Style = {}, props = {}): SceneNode =>
  el(tag, { ...PART, ...style }, text, props);
const mn = (text: string, style: Style = {}) => token("mn", text, style);
const mo = (text: string, props = {}) => token("mo", text, {}, props);
const group = (tag: string, children: SceneNode[], style: Style = {}, props = {}): SceneNode =>
  el(tag, { ...PART, ...style }, children, props);
const row = (...children: SceneNode[]) => group("mrow", children);
const script = (text: string) => mn(text, SMALLER);

function fraction(above: SceneNode, below: SceneNode, props = {}): SceneNode {
  const deeper: Style = { mathDepth: "auto-add", mathStyle: "compact" };
  const parts = [group("mrow", [above], deeper), group("mrow", [below], deeper)];
  return group("mfrac", parts, { paddingStart: "1px", paddingEnd: "1px" }, props);
}

const formula = (style: Style, ...children: SceneNode[]): SceneNode =>
  el(
    "math",
    {
      display: "math",
      fontFamily: "DuiCellMath",
      fontSize: "24px",
      mathDepth: 0,
      mathStyle: "compact",
      ...style,
    },
    children,
  );

const cell = (child: SceneNode) =>
  el(
    "mtd",
    {
      display: "table-cell",
      textAlign: "-webkit-center",
      paddingTop: "6px",
      paddingBottom: "6px",
      paddingStart: "8px",
      paddingEnd: "8px",
    },
    [child],
  );
const tableRow = (...cells: SceneNode[]) => el("mtr", { display: "table-row" }, cells);

export function formulaPictures(): void {
  const scenes: [name: string, scene: SceneNode[]][] = [
    [
      "formula line",
      [
        div({ fontFamily: "DuiCellMath" }, [
          run("ab "),
          formula({}, mn("1"), mo("+"), mn("2"), mo("="), mn("3")),
          run(" cd"),
        ]),
      ],
    ],
    ["formula fraction", [formula({}, fraction(mn("1"), row(mn("2"), mo("+"), mn("3"))))]],
    [
      "formula block",
      [
        formula(
          { display: "block math", mathStyle: "normal", paddingStart: "10px" },
          fraction(fraction(mn("1"), mn("2")), mn("3")),
          mo("+"),
          mn("4"),
        ),
      ],
    ],
    [
      "formula stack",
      [formula({}, fraction(mn("1"), mn("23"), { linethickness: "0" }), mo("-"), mn("4"))],
    ],
    [
      "formula scripts",
      [
        formula(
          {},
          group("msubsup", [mn("1"), script("2"), script("34")]),
          group("msub", [mn("5"), script("6")]),
          group("msup", [mn("7"), script("8")]),
        ),
      ],
    ],
    [
      "formula prescripts",
      [
        formula(
          {},
          group("mmultiscripts", [
            mn("1"),
            script("2"),
            script("3"),
            group("mprescripts", []),
            script("45"),
            script("6"),
          ]),
        ),
      ],
    ],
    [
      "formula limits",
      [
        formula(
          { mathStyle: "normal" },
          group("munderover", [mn("12"), script("3"), script("456")]),
          group("mover", [mn("7"), script("8")]),
        ),
      ],
    ],
    [
      "formula table",
      [
        formula(
          {},
          el("mtable", { display: "inline-table", mathStyle: "compact" }, [
            tableRow(cell(mn("1")), cell(fraction(mn("2"), mn("3")))),
            tableRow(cell(row(mn("4"), mo("+"), mn("5"))), cell(mn("6"))),
          ]),
        ),
      ],
    ],
    [
      "formula colors",
      [
        formula(
          { color: "#c00000" },
          group("mrow", [fraction(mn("1"), mn("2"))], {
            background: "#ddddff",
            paddingTop: "4px",
            paddingBottom: "4px",
          }),
          group("mrow", [fraction(mn("3"), mn("4"))], { visibility: "hidden" }),
          mn("5", { color: "#0000c0" }),
        ),
      ],
    ],
  ];
  for (const [name, scene] of scenes) picture("display", name, scene, {}, {}, FONT);
}
