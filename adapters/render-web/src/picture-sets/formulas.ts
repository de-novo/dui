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

const root = (...children: SceneNode[]) => group("msqrt", children);
const index = (text: string) => mn(text, { mathStyle: "compact", mathDepth: "add(2)" });
// An empty box `width` wide from `above` the baseline to `below` it, all in px.
const space = (width: number, above: number, below: number) =>
  group(
    "mspace",
    [],
    { width: `${width}px`, height: `${above + below}px` },
    { width: `${width}px`, height: `${above}px`, depth: `${below}px` },
  );
const over = (text: string) => token("mo", text, SMALLER);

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
    [
      "formula raised",
      [
        div({ fontFamily: "DuiCellMath", fontSize: "30px" }, [
          run("ab "),
          formula({ verticalAlign: "super" }, mn("1"), mo("+"), mn("2")),
          run(" cd "),
          formula({ verticalAlign: "sub" }, fraction(mn("1"), mn("2"))),
          run(" ef "),
          formula({ verticalAlign: "middle" }, mn("3")),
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
  for (const [name, scene] of [...scenes, ...tokenScenes(), ...signScenes()])
    picture("display", name, scene, {}, {}, FONT);
}

// Signs that are drawn larger than their text: in another form of the font, or from pieces.
function signScenes(): [name: string, scene: SceneNode[]][] {
  const between = (...children: SceneNode[]) => row(mo("⟨"), ...children, mo("⟩"));
  const display: Style = { mathStyle: "normal" };
  return [
    [
      "formula brackets",
      [
        formula(
          {},
          between(mn("1")),
          between(fraction(mn("2"), mn("3"))),
          between(space(10, 50, 12)),
        ),
      ],
    ],
    [
      "formula brackets alone",
      [formula({}, mo("⟨", { minsize: "50px" }), mo("⟩")), formula({}, mo("⟨"), mo("⟩"))],
    ],
    [
      "formula brackets sized",
      [
        formula(
          {},
          row(mo("⟨", { maxsize: "30px" }), space(6, 40, 20), mo("⟩")),
          row(mo("⟨", { stretchy: "false" }), space(6, 20, 8)),
          row(mo("⟨", { symmetric: "false" }), space(6, 44, 0)),
        ),
      ],
    ],
    [
      "formula sums",
      [
        formula(
          display,
          group("munderover", [mo("∑"), script("1"), script("23")]),
          mn("4"),
          mo("∑", { largeop: "false" }),
        ),
        formula({}, mo("∑"), mn("5")),
      ],
    ],
    [
      "formula integrals",
      [formula(display, group("msubsup", [mo("∫"), script("1"), script("2")]), mn("3"))],
    ],
    [
      "formula roots",
      [formula({}, root(mn("1")), root(fraction(mn("2"), mn("3"))), root(space(12, 50, 20)))],
    ],
    ["formula root in display", [formula(display, root(mn("1"), mo("+"), root(mn("2"))))]],
    [
      "formula root index",
      [
        formula(
          {},
          group("mroot", [mn("1"), index("3")]),
          group("mroot", [space(12, 50, 20), index("45")]),
        ),
      ],
    ],
    [
      "formula braces",
      [
        formula(
          display,
          group("mover", [row(mn("1"), mo("+"), mn("2")), over("⏞")]),
          group("mover", [mn("1234567"), over("⏞")]),
        ),
      ],
    ],
    // Chrome 161 leaves out what of a long arrow is in another tile (256px) than its box.
    [
      "formula arrows",
      [
        formula(
          display,
          group("munder", [mn("89"), over("→")]),
          group("mover", [mn("123456"), over("→")]),
        ),
      ],
    ],
    [
      "formula signs right to left",
      [formula({ writingDirection: "rtl" }, between(fraction(mn("1"), mn("2"))), root(mn("3")))],
    ],
  ];
}

// The elements of MathML Core that the other formulas do not use, each with what the user agent
// sheet declares for it (crates/dui-css/rules/mathml-user-agent.v1.css).
function tokenScenes(): [name: string, scene: SceneNode[]][] {
  const hidden: Style = { display: "none" };
  return [
    [
      "formula tokens",
      [
        formula(
          {},
          token("mi", "ab", { textTransform: "math-auto" }),
          token("mtext", "cd"),
          token("ms", "ef"),
          group("mstyle", [mn("1")]),
          group("mpadded", [mn("2")]),
          group("a", [mn("3")]),
        ),
      ],
    ],
    [
      "formula error and phantom",
      [
        formula(
          {},
          group("merror", [mn("4")], {
            borderWidth: "1px",
            borderStyle: "solid",
            borderColor: "#ff0000",
            background: "#ffffe0",
          }),
          group("mphantom", [mn("5")], { visibility: "hidden" }),
          mn("6"),
        ),
      ],
    ],
    [
      "formula semantics",
      [
        formula(
          {},
          group("semantics", [
            mn("7"),
            token("annotation", "x", hidden),
            group("annotation-xml", [mn("y")], hidden),
          ]),
          group("maction", [mn("8"), mn("9", hidden)]),
        ),
      ],
    ],
  ];
}
