import { type Json } from "../cells.js";
import { baseModel } from "../fixturelib.js";
import {
  Style,
  files,
  el,
  div,
  number,
  picture,
  pictures,
  checkerPaint,
  gradient,
  redSvgPaint,
} from "./kit.js";

export function controlListPictures(): void {
  {
    const controls = (style: Style) => [
      div(style, [
        el("input", { marginStart: "4px" }, [], {
          type: "checkbox",
          checked: true,
        }),
        el("input", { marginStart: "4px" }, [], { type: "checkbox" }),
        el("input", { marginStart: "4px" }, [], { type: "radio", checked: true }),
        el("input", { width: "100px" }, [], { type: "range", value: "40" }),
        el("progress", { width: "120px", height: "16px" }, [], { value: "0.6" }),
      ]),
    ];
    pictures("accentColor", ["auto", "#ff0000", "#ffdd00", "currentcolor"], controls);
    pictures("colorScheme", ["normal", "light", "dark"], (style) => [
      div(style, [
        el("input", { width: "120px" }, [], { type: "text", value: "Ag" }),
        el("input", {}, [], { type: "checkbox" }),
        el("button", {}, "Go"),
      ]),
    ]);
    // The text cursor of the field with the focus, and the ring around it.
    const field = (props: Json) => (style: Style) => [
      el("input", { width: "160px", fontSize: "30px", ...style }, [], {
        type: "text",
        "data-dui-control-focused": "true",
        ...props,
      }),
    ];
    pictures("caretColor", ["auto", "#ff0000", "currentcolor"], field({ value: "Ag" }));
    pictures("caretShape", ["auto", "bar", "block", "underscore"], field({ value: "Ag" }));
    picture("caretShape", "block-empty", field({})({ caretShape: "block", caretColor: "#00aa00" }));
    picture("outlineStyle", "auto-field", field({ value: "Ag" })({ outlineStyle: "auto" }));
    for (const [name, style] of Object.entries<Style>({
      plain: {},
      color: { outlineColor: "#ff0000", outlineWidth: "6px" },
      offset: { outlineOffset: "6px" },
      border: {
        borderWidth: "3px",
        borderStyle: "solid",
        borderColor: "#888888",
      },
      round: { borderTopLeftRadius: "12px", borderBottomRightRadius: "30px" },
    }))
      picture("outlineStyle", `auto-${name}`, [
        div(
          {
            marginTop: "12px",
            marginStart: "12px",
            width: "80px",
            height: "40px",
            outlineStyle: "auto",
            ...style,
          },
          "Ag",
        ),
      ]);
    // CSS Color Adjust 1 §2.2: the scheme of the root element also colors the canvas.
    for (const name of ["light", "dark"]) {
      const page = div(
        { width: "240px", height: "160px", fontSize: "20px", colorScheme: name },
        "Ag Moon",
      );
      number(page, "root");
      files.set(
        `style.colorScheme--${name}-page.json`,
        `${JSON.stringify(baseModel(page), null, 1)}\n`,
      );
    }
  }

  {
    const list = (style: Style, extra: Style = {}) => [
      el(
        "ul",
        {
          fontFamily: "Arial",
          marginTop: "0px",
          marginBottom: "0px",
          paddingStart: "50px",
          ...extra,
        },
        [
          el("li", { background: "#eeeeee", ...style }, "one"),
          el("li", { background: "#ddddff", ...style }, "two"),
        ],
      ),
    ];
    const image = (paint: Json, width?: number, height?: number): Json => ({
      kind: "image",
      paint,
      ...(width ? { intrinsicWidth: width, intrinsicHeight: height } : {}),
    });
    const colors = image(gradient(90, "#ff0000", "#0000ff"));
    const dots = image(checkerPaint, 5, 4);
    for (const [name, entry] of [
      ["none", "none"],
      ["gradient", colors],
      ["picture", dots],
    ] as const) {
      picture("listStyleImage", name, list({ listStyleImage: entry }));
      picture(
        "listStyleImage",
        `${name}-inside`,
        list({ listStyleImage: entry, listStylePosition: "inside" }),
      );
    }
    picture("listStyleImage", "svg", list({ listStyleImage: image(redSvgPaint, 20, 10) }));
    picture(
      "listStyleImage",
      "inherit",
      list({ listStyleImage: "inherit" }, { listStyleImage: colors }),
    );
  }

  // ---- Vector drawings -------------------------------------------------------------------
}
