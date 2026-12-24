import { Style, px, div, span, run, picture, pictures } from "./kit.js";

export function textLinePictures(): void {
  pictures(
    "wordSpacing",
    [
      "normal",
      "12px",
      "-4px",
      "0.5em",
      "1rem",
      "1ch",
      "1ex",
      "3vw",
      [
        "clamp",
        {
          kind: "clamp",
          min: px(4),
          preferred: { value: 5, unit: "vw" },
          max: px(16),
        },
      ],
    ],
    (style) => [
      div({ background: "#eeeeee", ...style }, "a bc def gh"),
      div({ background: "#ddddff", ...style, textAlign: "end" }, "a bc def gh"),
      div({ background: "#eeeeee", ...style, whiteSpace: "pre" }, "a  b\u00a0c"),
      div({ background: "#ddddff", ...style, width: "110px" }, "one two three"),
    ],
  );
  // The computed length is inherited, not the em value.
  picture("wordSpacing", "inherited-em", [
    div({ fontSize: "32px", lineHeight: "40px", wordSpacing: "0.5em" }, [
      div({ fontSize: "16px" }, "a bc def"),
    ]),
  ]);

  pictures(
    "bidiMode",
    ["normal", "embed", "isolate", "bidi-override", "isolate-override", "plaintext"],
    (style) => [
      div({}, [
        run("1 car "),
        span({ writingDirection: "rtl", ...style, background: "#ddddff" }, "אבג 12 def"),
        run(" 34 end"),
      ]),
      div({}, [
        run("אב "),
        span({ writingDirection: "ltr", ...style, background: "#ddddff" }, "abc! אבג"),
        run(" 5 גד"),
      ]),
      div({ writingDirection: "ltr", ...style, background: "#eeeeee" }, "אבג def!"),
      div({ writingDirection: "rtl", ...style, background: "#ddddff" }, "abc אבג!"),
    ],
    false,
  );

  {
    const text = (style: Style) => [
      div(
        {
          width: "104px",
          background: "#eeeeee",
          contentLanguage: '"en"',
          ...style,
        },
        "extra\u00adordinary docu\u00admentation",
        { lang: "en" },
      ),
    ];
    pictures("hyphenation", ["none", "manual", "auto"], text);
    picture("hyphenation", "auto-words", [
      div(
        {
          width: "104px",
          background: "#eeeeee",
          contentLanguage: '"en"',
          hyphenation: "auto",
        },
        "incomprehensible representation",
        { lang: "en" },
      ),
    ]);
    pictures("hyphenationCharacter", ["auto", '"="', '"~~"'], text);
    // "incomprehensible" has 16 letters and "representation" 14.
    pictures(
      "hyphenationLimits",
      ["auto", "15 auto auto", "auto 6 auto", "auto auto 6"],
      (style) => [
        div(
          {
            width: "104px",
            background: "#eeeeee",
            contentLanguage: '"en"',
            hyphenation: "auto",
            ...style,
          },
          "incomprehensible representation",
          { lang: "en" },
        ),
      ],
    );
  }

  pictures("lineBreakStrictness", ["auto", "loose", "normal", "strict", "anywhere"], (style) => [
    div(
      {
        display: "flex",
        fontFamily: "Hiragino Sans",
        contentLanguage: '"ja"',
        columnGap: "4px",
        width: "254px",
      },
      ["ああああーあ", "ああああ々あ", "ああああ、あ"].map((text) =>
        div(
          {
            width: "82px",
            height: "80px",
            shrink: 0,
            background: "#eeeeee",
            ...style,
          },
          text,
          {
            lang: "ja",
          },
        ),
      ),
    ),
    div({ width: "82px", background: "#ddddff", ...style }, "abcdefghijkl"),
  ]);

  pictures("textSizeAdjust", ["auto", "none", 1.5, 0.5], (style) => [
    div({ background: "#eeeeee", ...style }, "Ag Moon"),
    div({ background: "#ddddff", width: "120px", ...style }, "two lines of text"),
  ]);

  pictures(
    "textAlignLast",
    ["auto", "start", "end", "left", "right", "center", "justify"],
    (style) => [
      div({ width: "150px", background: "#eeeeee", ...style }, "some text on two lines"),
      div(
        { width: "150px", background: "#ddddff", textAlign: "justify", ...style },
        "some text on two lines",
      ),
      div(
        {
          width: "150px",
          background: "#eeeeee",
          writingDirection: "rtl",
          ...style,
        },
        "last",
      ),
    ],
  );

  pictures("textJustify", ["auto", "none", "inter-word", "inter-character"], (style) => [
    div(
      { width: "150px", background: "#eeeeee", textAlign: "justify", ...style },
      "some text which fills three lines",
    ),
    div(
      {
        width: "150px",
        background: "#ddddff",
        textAlign: "justify",
        textAlignLast: "justify",
        ...style,
      },
      "a bc",
    ),
  ]);

  pictures(
    "textBoxTrim",
    ["none", "start", "end", "both"],
    (style) => [
      div({ lineHeight: "44px", background: "#ddddff", ...style }, "Agx jy"),
      div({ width: "80px", lineHeight: "30px", background: "#ffdddd", ...style }, "Agx jy two"),
    ],
    false,
  );
  pictures(
    "textBoxEdge",
    [
      "auto",
      "text text",
      "cap alphabetic",
      "ex alphabetic",
      "cap text",
      "ex text",
      "text alphabetic",
    ],
    (style) => [
      div(
        {
          lineHeight: "44px",
          background: "#ddddff",
          textBoxTrim: "both",
          ...style,
        },
        "Agx jy",
      ),
      div(
        {
          lineHeight: "44px",
          background: "#ffdddd",
          textBoxTrim: "start",
          ...style,
        },
        "Agx jy",
      ),
    ],
  );

  {
    const text = (style: Style) => [
      div({ fontSize: "28px", lineHeight: "56px", background: "#eeeeee", ...style }, "Agj xy z"),
    ];
    const shapes = ["dot", "circle", "double-circle", "triangle", "sesame"];
    pictures(
      "textEmphasisMark",
      [
        "none",
        ...shapes.map((shape) => `open ${shape}`),
        ...shapes.map((shape) => `filled ${shape}`),
        '"x"',
      ],
      text,
    );
    const dots = { textEmphasisMark: "filled dot" };
    pictures("textEmphasisColor", ["currentcolor", "#ff0000", "#0000ff80"], (style) =>
      text({ ...dots, ...style }),
    );
    pictures(
      "textEmphasisPosition",
      ["over right", "over left", "under left", "under right"],
      (style) => text({ ...dots, ...style }),
    );
  }

  {
    const lines = (style: Style) => [
      div({ fontFamily: "Hiragino Sans", background: "#eeeeee", ...style }, "国abc国12国%国"),
      div({ fontFamily: "Hiragino Sans", background: "#ddddff", ...style }, "あa(国)あ 1あ"),
    ];
    pictures("textAutospace", ["normal", "no-autospace"], lines);
    pictures("textSpacingTrim", ["normal", "space-all", "space-first", "trim-start"], (style) => [
      div({ fontFamily: "Hiragino Sans", background: "#eeeeee", ...style }, "「国」「国」、（国）"),
      div(
        {
          fontFamily: "Hiragino Sans",
          background: "#ddddff",
          width: "84px",
          ...style,
        },
        "国国国国「国」国",
      ),
    ]);
  }

  // A line that is wider than its box starts at the start edge, whatever its alignment, and
  // only overflows the end (CSS Text 3 §text-align).
  for (const align of ["center", "right", "end"]) {
    const line = { width: "110px", background: "#eeeeee", whiteSpace: "nowrap", textAlign: align };
    const inside = { marginStart: "60px" };
    picture("textAlign", `overlong-${align}`, [
      div({ ...line, ...inside }, "one two three four"),
      div({ ...line, ...inside, writingDirection: "rtl" }, "אבג דהו זחט יכל מנס"),
      div({ ...line, ...inside, writingDirection: "rtl" }, "one two three four"),
      div({ ...line, ...inside, whiteSpace: "normal" }, "a unbreakableword b"),
    ]);
  }

  // Each text takes whole units of 1/64px, so a box that fits its texts exactly cuts none.
  picture("inlineTruncation", "fits-several-texts", [
    div(
      { display: "flex", direction: "column", alignItems: "start" },
      ["start", "center", "end"].map((align) =>
        div(
          {
            background: "#eeeeee",
            whiteSpace: "nowrap",
            overflowX: "hidden",
            overflowY: "hidden",
            inlineTruncation: "ellipsis",
            textAlign: align,
          },
          [
            run("shorter "),
            span({ fontWeight: 700 }, "bold"),
            run(" one"),
            span({ fontStyle: "italic" }, "s"),
          ],
        ),
      ),
    ),
  ]);

  // The text of a block container moves as one thing (CSS Box Alignment 3 §5.1.1).
  for (const align of ["center", "end", "spaceAround", "spaceBetween"]) {
    const box = { background: "#eeeeee", alignContent: align };
    picture("alignContent", `text-${align}`, [
      div({ ...box, height: "60px" }, "one line"),
      div({ ...box, height: "50px", background: "#ddddff", width: "110px" }, "two lines of text"),
      div({ ...box, height: "14px", marginTop: "8px" }, "low"),
    ]);
  }
}
