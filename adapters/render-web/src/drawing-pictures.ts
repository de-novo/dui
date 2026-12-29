// Pictures of the model's `drawing` (docs/en/source-model.md, Drawings): one small canvas
// per kind of command, so each kind is measured against Chrome's own Canvas 2D drawing.
import type { Json } from "./cells.js";

type Segment = Json;
export const move = (x: number, y: number): Segment => ({ kind: "move", x, y });
export const lineTo = (x: number, y: number): Segment => ({ kind: "line", x, y });
const close: Segment = { kind: "close" };
export const rect = (x: number, y: number, w: number, h: number): Json => ({
  segments: [move(x, y), lineTo(x + w, y), lineTo(x + w, y + h), lineTo(x, y + h), close],
});
export const color = (value: string, opacity = 1, blend = "source-over"): Json => ({
  source: { kind: "color", color: value },
  opacity,
  blend,
});
export const fill = (path: Json, paint: Json, fillRule = "nonzero"): Json => ({
  op: "fill",
  path,
  paint,
  fillRule,
});
export const line = (width: number, extra: Json = {}): Json => ({
  width,
  cap: "butt",
  join: "miter",
  miterLimit: 10,
  ...extra,
});
export const stroke = (path: Json, paint: Json, style: Json): Json => ({
  op: "stroke",
  path,
  paint,
  stroke: style,
});
export const text = (value: string, x: number, y: number, extra: Json = {}): Json => ({
  op: "text",
  text: value,
  x,
  y,
  font: { families: ["sans-serif"], size: 24, weight: 400, italic: false },
  align: "start",
  baseline: "alphabetic",
  rightToLeft: false,
  paint: color("#202060ff"),
  ...extra,
});
export const arc = (
  cx: number,
  cy: number,
  r: number,
  start: number,
  end: number,
  ccw = false,
) => ({
  kind: "arc",
  cx,
  cy,
  rx: r,
  ry: r,
  rotation: 0,
  start,
  end,
  counterclockwise: ccw,
});
const layer = (opacity: number, commands: Json[]): Json[] => [
  { op: "save" },
  { op: "beginLayer", opacity, blend: "source-over" },
  ...commands,
  { op: "endLayer" },
  { op: "restore" },
];
export const star = {
  segments: [
    move(60, 10),
    lineTo(90, 100),
    lineTo(15, 45),
    lineTo(105, 45),
    lineTo(30, 100),
    close,
  ],
};

/** The drawings by picture name, each 200 by 120 units. */
export const drawingPictures: [name: string, commands: Json[]][] = [
  ["fill", [fill(rect(20, 20, 120, 60), color("#3070e0ff"))]],
  ["fill-evenodd", [fill(star, color("#c03030ff"), "evenodd")]],
  ["fill-nonzero", [fill(star, color("#c03030ff"))]],
  ["fill-opacity", [fill(rect(20, 20, 120, 60), color("#3070e080", 0.5))]],
  [
    "stroke-caps-and-joins",
    [
      stroke(
        { segments: [move(20, 30), lineTo(80, 90), lineTo(140, 30)] },
        color("#000000ff"),
        line(14, { cap: "round", join: "round" }),
      ),
      stroke(
        { segments: [move(40, 100), lineTo(180, 100)] },
        color("#a02020ff"),
        line(10, { cap: "square" }),
      ),
      stroke(
        { segments: [move(150, 20), lineTo(170, 80), lineTo(190, 20)] },
        color("#2020a0ff"),
        line(8, { join: "bevel" }),
      ),
    ],
  ],
  [
    "stroke-dash",
    [
      stroke(
        { segments: [move(10, 60), lineTo(190, 60)] },
        color("#000000ff"),
        line(6, { dash: [12, 6, 3, 6], dashOffset: 4 }),
      ),
    ],
  ],
  [
    "curves",
    [
      stroke(
        {
          segments: [
            move(10, 100),
            { kind: "quad", x1: 60, y1: 0, x: 100, y: 100 },
            { kind: "cubic", x1: 130, y1: 0, x2: 170, y2: 120, x: 190, y: 20 },
          ],
        },
        color("#206020ff"),
        line(4),
      ),
    ],
  ],
  [
    "arcs",
    [
      fill({ segments: [move(60, 60), arc(60, 60, 45, 0, 4)] }, color("#e08020ff")),
      stroke({ segments: [arc(150, 60, 40, 0.5, 5.5, true)] }, color("#2050a0ff"), line(6)),
      fill(
        {
          segments: [
            {
              kind: "arc",
              cx: 150,
              cy: 60,
              rx: 25,
              ry: 10,
              rotation: 0.6,
              start: 0,
              end: 6.3,
              counterclockwise: false,
            },
          ],
        },
        color("#a020a0ff"),
      ),
    ],
  ],
  [
    "transform",
    [
      { op: "transform", matrix: [1, 0, 0, 1, 100, 60] },
      { op: "transform", matrix: [0.8660254, 0.5, -0.5, 0.8660254, 0, 0] },
      fill(rect(-50, -25, 100, 50), color("#3070e0ff")),
      { op: "setTransform", matrix: [1.5, 0, 0.3, 1, 0, 0] },
      stroke(rect(10, 10, 40, 30), color("#000000ff"), line(2)),
    ],
  ],
  [
    "clip",
    [
      { op: "save" },
      {
        op: "clip",
        path: { segments: [arc(100, 60, 50, 0, 6.2831853)] },
        fillRule: "nonzero",
      },
      fill(rect(0, 0, 100, 120), color("#e04040ff")),
      fill(rect(100, 0, 100, 120), color("#40a040ff")),
      { op: "restore" },
      fill(rect(0, 100, 200, 20), color("#2040c0ff")),
    ],
  ],
  [
    "gradients",
    [
      fill(rect(10, 10, 85, 100), {
        source: {
          kind: "linearGradient",
          x0: 10,
          y0: 10,
          x1: 95,
          y1: 110,
          stops: [
            { offset: 0, color: "#ff0000ff" },
            { offset: 1, color: "#0000ff40" },
          ],
        },
        opacity: 1,
        blend: "source-over",
      }),
      fill(rect(105, 10, 85, 100), {
        source: {
          kind: "radialGradient",
          x0: 130,
          y0: 40,
          r0: 5,
          x1: 147,
          y1: 60,
          r1: 45,
          stops: [
            { offset: 0, color: "#ffffffff" },
            { offset: 0.6, color: "#20a020ff" },
            { offset: 1, color: "#004000ff" },
          ],
        },
        opacity: 1,
        blend: "source-over",
      }),
    ],
  ],
  [
    "clear",
    [
      fill(rect(0, 0, 200, 120), color("#3070e0ff")),
      { op: "transform", matrix: [1, 0, 0, 1, 20, 20] },
      { op: "clear", x: 20, y: 10, width: 60, height: 40 },
    ],
  ],
  [
    "text",
    [
      text("Start", 100, 30),
      text("End", 100, 60, { align: "end" }),
      text("Middle", 100, 95, {
        align: "center",
        baseline: "middle",
        font: { families: ["serif"], size: 20, weight: 700, italic: true },
      }),
      text("Top", 10, 95, { baseline: "top", paint: color("#a02020ff") }),
    ],
  ],
  [
    "text-stroke",
    [
      text("Ink", 20, 80, {
        font: {
          families: ["sans-serif"],
          size: 64,
          weight: 700,
          italic: false,
        },
        stroke: line(2),
        paint: color("#000000ff"),
      }),
    ],
  ],
  [
    "layer",
    [
      fill(rect(20, 20, 100, 60), color("#2050e0ff")),
      { op: "beginLayer", opacity: 0.5, blend: "source-over" },
      fill(rect(60, 40, 100, 60), color("#e02020ff")),
      fill(rect(80, 50, 100, 60), color("#e02020ff")),
      { op: "endLayer" },
    ],
  ],
  [
    "blend-multiply",
    [
      fill(rect(20, 20, 100, 60), color("#40c0ffff")),
      fill(rect(60, 40, 100, 60), color("#ffc040ff", 1, "multiply")),
    ],
  ],
  // Porter-Duff operators: a circle, then a rectangle over its right part (Compositing and
  // Blending 1 §9.1).
  ...(
    [
      "source-in",
      "source-out",
      "destination-in",
      "destination-out",
      "destination-over",
      "copy",
      "lighter",
      "xor",
      "source-atop",
      "destination-atop",
      "modulate",
    ] as const
  ).map((blend): [string, Json[]] => [
    `composite-${blend}`,
    [
      fill({ segments: [arc(80, 60, 45, 0, 6.2831853)] }, color("#3070e0ff")),
      fill(rect(70, 30, 100, 60), color("#e04040c0", 1, blend)),
    ],
  ]),
  [
    "composite-destination-out-in-a-clip",
    [
      fill(rect(10, 10, 180, 100), color("#40a040ff")),
      { op: "save" },
      {
        op: "clip",
        path: { segments: [arc(100, 60, 40, 0, 6.2831853)] },
        fillRule: "nonzero",
      },
      fill(rect(0, 40, 200, 40), color("#000000ff", 1, "destination-out")),
      { op: "restore" },
    ],
  ],
  ...(["lighter", "xor", "source-atop", "modulate"] as const).map((blend): [string, Json[]] => [
    `composite-${blend}-in-a-clip`,
    [
      fill({ segments: [arc(80, 60, 45, 0, 6.2831853)] }, color("#3070e0c0")),
      { op: "save" },
      {
        op: "clip",
        path: { segments: [arc(120, 60, 40, 0, 6.2831853)] },
        fillRule: "nonzero",
      },
      fill(rect(70, 30, 100, 60), color("#e04040c0", 1, blend)),
      { op: "restore" },
    ],
  ]),
  [
    "composite-tint-in-a-layer",
    [
      fill(rect(0, 0, 200, 120), color("#f0e0a0ff")),
      { op: "beginLayer", opacity: 0.75, blend: "source-over" },
      fill({ segments: [arc(100, 60, 40, 0, 6.2831853)] }, color("#3070e0ff")),
      fill(rect(0, 0, 200, 120), color("#008000ff", 1, "source-in")),
      { op: "endLayer" },
    ],
  ],
  // Shadows (HTML Standard, canvas shadows): the shape's alpha in the shadow color,
  // blurred and moved in the drawing's own space, under the shape.
  ...(
    [
      ["sharp-offset", 0, 8, 6],
      ["blurred", 4, 6, 6],
      ["blurred-without-offset", 6, 0, 0],
    ] as const
  ).map(([name, blur, x, y]): [string, Json[]] => [
    `shadow-${name}`,
    [
      fill(rect(30, 25, 100, 50), {
        ...color("#3070e0ff"),
        shadow: { color: "#00000080", blur, offsetX: x, offsetY: y },
      }),
    ],
  ]),
  [
    "shadow-of-a-stroke-at-half-alpha",
    [
      stroke(
        star,
        {
          ...color("#a02020ff", 0.5),
          shadow: { color: "#0000ffc0", blur: 2, offsetX: 5, offsetY: 5 },
        },
        line(6),
      ),
    ],
  ],
  [
    "shadow-is-not-rotated",
    [
      { op: "transform", matrix: [0.7071, 0.7071, -0.7071, 0.7071, 100, 10] },
      fill(rect(0, 0, 60, 40), {
        ...color("#30a060ff"),
        shadow: { color: "#000000a0", blur: 3, offsetX: 10, offsetY: 0 },
      }),
    ],
  ],
  [
    "shadow-of-text",
    [
      text("Shadow", 30, 70, {
        paint: {
          ...color("#202060ff"),
          shadow: { color: "#ff000080", blur: 2, offsetX: 3, offsetY: 3 },
        },
      }),
    ],
  ],
  // Clips to the outside of a path, written with the clips the model has as the native
  // converter writes them (crates/dui-native-map/src/drawing/calls/shape.rs): a rectangle
  // around the drawing wound k times together with the path, for k from -K to K except 0.
  ...(
    [
      ["circle", { segments: [arc(100, 60, 35, 0, Math.PI * 2), close] }, "nonzero", 8],
      [
        "wound-twice",
        {
          segments: [...rect(50, 20, 100, 80).segments, ...rect(80, 40, 40, 40).segments],
        },
        "nonzero",
        10,
      ],
      [
        "evenodd",
        {
          segments: [...rect(50, 20, 100, 80).segments, ...rect(80, 40, 40, 40).segments],
        },
        "evenodd",
        1,
      ],
    ] as [string, Json, string, number][]
  ).map(([name, path, fillRule, bound]): [string, Json[]] => {
    const around = (times: number): Json[] => {
      const corners = [
        [-1, -1],
        [201, -1],
        [201, 121],
        [-1, 121],
      ];
      const order = times < 0 ? [...corners].reverse() : corners;
      const out: Json[] = [];
      for (let turn = 0; turn < Math.abs(times); turn += 1)
        order.forEach(([x, y], at) => out.push(at || turn ? lineTo(x, y) : move(x, y)));
      return [...out, close];
    };
    const clip = (times: number, rule: string) => ({
      op: "clip",
      path: { segments: [...around(times), ...path.segments] },
      fillRule: rule,
    });
    const clips =
      fillRule === "evenodd"
        ? [clip(1, "evenodd")]
        : Array.from({ length: bound }, (_, k) => [
            clip(k + 1, "nonzero"),
            clip(-k - 1, "nonzero"),
          ]).flat();
    return [
      `inverse-clip-${name}`,
      [{ op: "save" }, ...clips, fill(rect(0, 0, 200, 120), color("#3070e0ff")), { op: "restore" }],
    ];
  }),
  // Triangle meshes with a color at each vertex, written as the native converter writes
  // them (crates/dui-native-map/src/drawing/calls/points.rs): each triangle filled three
  // times, with the gradient from the side opposite a vertex to the vertex in its color, added in a layer.
  ...(
    [
      [
        "mesh-triangle",
        [
          [
            [20, 10],
            [180, 30],
            [70, 110],
          ],
        ],
        [["#ff0000", "#00ff00", "#0000ff"]],
      ],
      [
        "mesh-quad-of-two",
        [
          [
            [30, 10],
            [170, 10],
            [30, 110],
          ],
          [
            [170, 10],
            [30, 110],
            [170, 110],
          ],
        ],
        [
          ["#ffd000", "#2060ff", "#20c060"],
          ["#2060ff", "#20c060", "#e02080"],
        ],
      ],
    ] as [string, number[][][], string[][]][]
  ).map(([name, triangles, colors]): [string, Json[]] => {
    const fills = triangles.flatMap((points, t) =>
      points.map(([vx, vy], k) => {
        const [[ax, ay], [bx, by]] = [points[(k + 1) % 3], points[(k + 2) % 3]];
        const [dx, dy] = [bx - ax, by - ay];
        const along = ((vx - ax) * dx + (vy - ay) * dy) / (dx * dx + dy * dy);
        const c = colors[t][k];
        return fill(
          {
            segments: [
              move(...(points[0] as [number, number])),
              lineTo(...(points[1] as [number, number])),
              lineTo(...(points[2] as [number, number])),
              close,
            ],
          },
          {
            source: {
              kind: "linearGradient",
              x0: ax + along * dx,
              y0: ay + along * dy,
              x1: vx,
              y1: vy,
              stops: [
                { offset: 0, color: `${c}00` },
                { offset: 1, color: `${c}ff` },
              ],
            },
            opacity: 1,
            blend: "lighter",
          },
        );
      }),
    );
    return [
      name,
      [{ op: "beginLayer", opacity: 1, blend: "source-over" }, ...fills, { op: "endLayer" }],
    ];
  }),
  // Gradients that repeat or reflect their stops past their ends.
  ...(
    [
      [
        "linear-repeat",
        { kind: "linearGradient", x0: 40, y0: 0, x1: 70, y1: 0, spread: "repeat" },
        [],
      ],
      [
        "linear-reflect",
        { kind: "linearGradient", x0: 60, y0: 30, x1: 90, y1: 50, spread: "reflect" },
        [],
      ],
      [
        "linear-reflect-turned",
        { kind: "linearGradient", x0: 0, y0: 0, x1: 25, y1: 0, spread: "reflect" },
        [{ op: "transform", matrix: [0.8, 0.6, -0.6, 0.8, 100, 0] }],
      ],
      [
        "radial-repeat",
        {
          kind: "radialGradient",
          x0: 100,
          y0: 60,
          r0: 0,
          x1: 100,
          y1: 60,
          r1: 20,
          spread: "repeat",
        },
        [],
      ],
      [
        "radial-reflect-focal",
        {
          kind: "radialGradient",
          x0: 90,
          y0: 55,
          r0: 0,
          x1: 100,
          y1: 60,
          r1: 25,
          spread: "reflect",
        },
        [],
      ],
    ] as [string, Json, Json[]][]
  ).map(([name, gradient, space]): [string, Json[]] => [
    `gradient-${name}`,
    [
      { op: "save" },
      ...space,
      fill(rect(-200, -200, 600, 600), {
        source: {
          ...gradient,
          stops: [
            { offset: 0.2, color: "#2050e0ff" },
            { offset: 0.6, color: "#f0c020ff" },
            { offset: 0.8, color: "#e0204080" },
          ],
        },
        opacity: 1,
        blend: "source-over",
      }),
      { op: "restore" },
    ],
  ]),
  // Layer filters, in the drawing's own units over the drawing's bitmap.
  ...(
    [
      ["blur", [{ kind: "blur", stdDeviationX: 3, stdDeviationY: 3 }]],
      ["uneven-blur", [{ kind: "blur", stdDeviationX: 6, stdDeviationY: 1 }]],
      ["offset", [{ kind: "offset", dx: 12, dy: -8 }]],
      [
        "color-matrix",
        [
          {
            kind: "colorMatrix",
            values: [
              0.33, 0.33, 0.33, 0, 0, 0.33, 0.33, 0.33, 0, 0, 0.33, 0.33, 0.33, 0, 0.2, 0, 0, 0,
              0.8, 0,
            ],
          },
        ],
      ],
      [
        "blur-then-offset",
        [
          { kind: "blur", stdDeviationX: 2, stdDeviationY: 2 },
          { kind: "offset", dx: 6, dy: 6 },
        ],
      ],
    ] as [string, Json[]][]
  ).map(([name, filters]): [string, Json[]] => [
    `layer-filter-${name}`,
    [
      { op: "save" },
      { op: "beginLayer", opacity: 1, blend: "source-over", filters },
      fill(rect(30, 30, 80, 50), color("#3070e0ff")),
      fill({ segments: [arc(140, 60, 30, 0, Math.PI * 2)] }, color("#e04040ff")),
      { op: "endLayer" },
      { op: "restore" },
    ],
  ]),
  // A paint's blur mask filter as the native converter writes it
  // (crates/dui-native-map/src/drawing/calls/filters.rs): the shape blurred in a layer, and the sharp
  // shape over it, removing it or keeping only it, by the blur style.
  ...(
    [
      ["normal", []],
      ["solid", ["source-over", "#3070e0ff"]],
      ["outer", ["destination-out", "#000000ff"]],
      ["inner", ["destination-in", "#000000ff"]],
    ] as [string, string[]][]
  ).map(([style, sharp]): [string, Json[]] => {
    const shape = (blend: string, paint: string) => [
      fill(rect(40, 40, 100, 60), color(paint, 1, blend)),
      fill({ segments: [arc(190, 70, 35, 0, Math.PI * 2)] }, color(paint, 1, blend)),
    ];
    return [
      `mask-blur-${style}`,
      [
        { op: "beginLayer", opacity: 1, blend: "source-over" },
        {
          op: "beginLayer",
          opacity: 1,
          blend: "source-over",
          filters: [{ kind: "blur", stdDeviationX: 6, stdDeviationY: 6 }],
        },
        ...shape("source-over", "#3070e0ff"),
        { op: "endLayer" },
        ...(sharp.length ? shape(sharp[0], sharp[1]) : []),
        { op: "endLayer" },
      ],
    ];
  }),
  [
    "layer-filter-is-not-rotated",
    [
      { op: "save" },
      { op: "transform", matrix: [0.8, 0.6, -0.6, 0.8, 80, 10] },
      {
        op: "beginLayer",
        opacity: 0.8,
        blend: "source-over",
        filters: [
          { kind: "offset", dx: 10, dy: 0 },
          { kind: "blur", stdDeviationX: 4, stdDeviationY: 0 },
        ],
      },
      fill(rect(10, 10, 80, 40), color("#20a040ff")),
      { op: "endLayer" },
      { op: "restore" },
    ],
  ],
  // Paths computed from paths, as the native converter paints them
  // (crates/dui-native-map/src/drawing/calls/shape.rs): boolean combinations as their operands in a
  // layer with the operator that keeps or removes the overlap, and the lines of a path
  // inside or outside an area as its stroke clipped to it or removed by it.
  ...(
    [
      ["union-at-half-alpha", 0.5, ["source-over"]],
      ["intersection", 1, ["destination-in"]],
      ["difference", 1, ["destination-out"]],
    ] as const
  ).map(([name, opacity, [blend]]): [string, Json[]] => [
    `path-${name}`,
    layer(opacity, [
      fill({ segments: [arc(80, 60, 45, 0, 6.2831853)] }, color("#3070e0ff")),
      fill(rect(70, 30, 100, 60), color("#3070e0ff", 1, blend)),
    ]),
  ]),
  [
    "path-xor",
    layer(1, [
      ...layer(1, [
        fill({ segments: [arc(80, 60, 45, 0, 6.2831853)] }, color("#3070e0ff")),
        fill(rect(70, 30, 100, 60), color("#3070e0ff", 1, "destination-out")),
      ]),
      ...layer(1, [
        fill(rect(70, 30, 100, 60), color("#3070e0ff")),
        fill(
          { segments: [arc(80, 60, 45, 0, 6.2831853)] },
          color("#3070e0ff", 1, "destination-out"),
        ),
      ]),
    ]),
  ],
  [
    "path-lines-inside-an-area",
    [
      { op: "save" },
      {
        op: "clip",
        path: { segments: [arc(60, 55, 35, 0, 6.2831853)] },
        fillRule: "nonzero",
      },
      stroke(star, color("#a02020ff"), line(4)),
      { op: "restore" },
    ],
  ],
  [
    "path-lines-outside-an-area",
    layer(0.75, [
      stroke(star, color("#a02020ff"), line(4)),
      fill({ segments: [arc(60, 55, 35, 0, 6.2831853)] }, color("#000000ff", 1, "destination-out")),
    ]),
  ],
  // Text the platform lays out: lines broken inside a width, aligned and anchored.
  ...(
    [
      ["wrapped", { width: 150 }],
      ["centered", { width: 150, align: "center" }],
      ["anchored-at-its-center", { anchor: [0.5, 0.5], x: 100, y: 60 }],
      ["clipped-to-its-height", { width: 150, height: 30 }],
      ["at-most-two-lines", { width: 120, maxLines: 2 }],
      ["with-a-line-height", { width: 150, lineHeight: 30 }],
    ] as const
  ).map(([name, box]): [string, Json[]] => [
    `text-box-${name}`,
    [
      {
        op: "textBox",
        text: "Lines that the platform lays out\nafter a hard break",
        x: 20,
        y: 10,
        anchor: [0, 0],
        align: "start",
        rightToLeft: false,
        font: {
          families: ["sans-serif"],
          size: 16,
          weight: 400,
          italic: false,
        },
        paint: color("#202020ff"),
        ...box,
      },
    ],
  ]),
  [
    "image",
    [
      {
        op: "image",
        image: {
          kind: "drawing",
          drawing: {
            source: "canvas-2d",
            width: 50,
            height: 30,
            commands: [
              fill(rect(0, 0, 50, 30), color("#20a060ff")),
              fill(rect(10, 5, 20, 20), color("#ffffffff")),
            ],
          },
        },
        x: 20,
        y: 20,
        width: 50,
        height: 30,
        opacity: 0.75,
        blend: "source-over",
      },
    ],
  ],
];
