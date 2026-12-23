import { Style, px, div, picture, pictures } from "./kit.js";

export function columnDividerPictures(): void {
  {
    const blocks = (count: number, style: Style = {}) =>
      Array.from({ length: count }, (_, index) =>
        div({
          height: "20px",
          background: index % 2 ? "#ccccff" : "#ffcccc",
          breakInside: "avoid",
          ...style,
        }),
      );
    const columns = (style: Style, count = 6, block: Style = {}) => [
      div(
        {
          columnCount: 3,
          columnGap: "20px",
          width: "210px",
          marginTop: "12px",
          marginStart: "12px",
          columnDividerStyle: "solid",
          columnDividerWidth: "4px",
          columnDividerColor: "#0000aa",
          ...style,
        },
        blocks(count, block),
      ),
    ];
    const styles = [
      "none",
      "hidden",
      "dotted",
      "dashed",
      "solid",
      "double",
      "groove",
      "ridge",
      "inset",
      "outset",
    ];
    pictures(
      "columnDividerStyle",
      styles,
      (style) => columns({ columnDividerWidth: "8px", columnDividerColor: "#8080ff", ...style }, 9),
      false,
    );
    pictures(
      "columnDividerWidth",
      ["0px", "1px", "4px", "0.5em", "30px"],
      (style) => columns(style),
      false,
    );
    pictures(
      "columnDividerColor",
      ["currentcolor", "#ff0000", "#0000ff80"],
      (style) => columns(style),
      false,
    );

    const grid = (style: Style) => [
      div(
        {
          display: "grid",
          gridTemplateColumns: {
            kind: "tracks",
            tracks: [px(60), px(60), px(60)],
          },
          rowGap: "16px",
          columnGap: "16px",
          width: "212px",
          marginTop: "12px",
          marginStart: "12px",
          columnDividerStyle: "solid",
          columnDividerWidth: "4px",
          columnDividerColor: "#0000aa",
          rowDividerStyle: "solid",
          rowDividerWidth: "4px",
          rowDividerColor: "#cc0000",
          ...style,
        },
        [1, 2, 1, 1, 1, 2].map((width, index) =>
          div({
            height: "26px",
            gridColumnSpan: width,
            background: index % 2 ? "#ddddff" : "#ffdddd",
          }),
        ),
      ),
    ];
    pictures(
      "rowDividerStyle",
      styles,
      (style) => grid({ rowDividerWidth: "8px", rowDividerColor: "#8080ff", ...style }),
      false,
    );
    pictures("rowDividerWidth", ["0px", "1px", "4px", "0.5em"], grid, false);
    pictures("rowDividerColor", ["currentcolor", "#ff8800", "#0000ff80"], grid, false);
    pictures("dividerOverlap", ["row-over-column", "column-over-row"], grid, false);
    for (const axis of ["column", "row"]) {
      pictures(`${axis}DividerBreak`, ["none", "normal", "intersection"], grid, false);
      pictures(
        `${axis}DividerVisibility`,
        ["all", "around", "between", "normal"],
        (style) =>
          grid({
            gridTemplateRows: {
              kind: "tracks",
              tracks: [px(26), px(26), px(26), px(26)],
            },
            rowGap: "10px",
            ...style,
          }),
        false,
      );
      for (const inset of ["CapStart", "CapEnd", "JunctionStart", "JunctionEnd"])
        pictures(
          `${axis}DividerInset${inset}`,
          ["0px", "6px", "-6px", "50%", "overlap-join"],
          (style) => grid({ [`${axis}DividerBreak`]: "intersection", ...style }),
          false,
        );
    }

    const breaks = (style: Style) => [
      div(
        {
          columnCount: 3,
          columnGap: "20px",
          width: "220px",
          columnFill: "auto",
          height: "110px",
          background: "#eeeeee",
        },
        [...blocks(1), div({ height: "20px", background: "#00aa00", ...style }), ...blocks(5)],
      ),
    ];
    const breakValues = [
      "auto",
      "avoid",
      "avoid-page",
      "page",
      "left",
      "right",
      "recto",
      "verso",
      "avoid-column",
      "column",
    ];
    for (const property of ["breakBefore", "breakAfter"])
      pictures(property, breakValues, breaks, false);
    // The break would fall next to the green block, so the avoiding values have to move it.
    for (const name of ["auto", "avoid", "avoid-column"])
      picture("breakAfter", `${name}-at-the-end`, [
        div(
          {
            columnCount: 3,
            columnGap: "20px",
            width: "220px",
            columnFill: "auto",
            height: "60px",
            background: "#eeeeee",
          },
          [
            ...blocks(2),
            div({ height: "20px", background: "#00aa00", breakAfter: name }),
            ...blocks(3),
          ],
        ),
      ]);

    // Three lines fit under the block on the left, one line under the block on the right.
    const lines = (style: Style) =>
      [30, 76].map((height, index) =>
        div(
          {
            position: "absolute",
            left: `${index * 122}px`,
            columnCount: 2,
            columnGap: "14px",
            width: "114px",
            columnFill: "auto",
            height: "104px",
            background: "#eeeeee",
          },
          [
            div({ height: `${height}px`, background: "#ffcccc" }),
            div(style, "aa bb cc dd ee ff gg"),
          ],
        ),
      );
    pictures("minimumLinesBeforeBreak", [1, 2, 3, 4], lines);
    pictures("minimumLinesAfterBreak", [1, 2, 3, 4], (style) => [
      div(
        {
          columnCount: 2,
          columnGap: "20px",
          width: "200px",
          columnFill: "auto",
          height: "104px",
          background: "#eeeeee",
        },
        [div(style, "aa bb cc dd ee ff gg hh ii jj kk ll mm nn oo")],
      ),
    ]);
    const rows = (style: Style) =>
      columns(
        {
          width: "160px",
          columnFill: "auto",
          columnCount: 2,
          rowGap: "10px",
          ...style,
        },
        7,
      );
    pictures("columnHeight", ["auto", "40px", "3em"], (style) => rows(style), false);
    pictures(
      "columnWrap",
      ["auto", "nowrap", "wrap"],
      (style) => rows({ columnHeight: "40px", ...style }),
      false,
    );
  }

  // ---- Transforms ------------------------------------------------------------------------
}
