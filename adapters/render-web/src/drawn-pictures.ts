// Pictures of what native drawings add to a canvas: archive files and children of the element
// as pictures and as paint, paints of two paints, linear light, layers under a projection,
// more layer filters, parts of a paragraph and the element's own content.
import type { Json } from "./cells.js";
import { arc, color, fill, line, rect, stroke, text } from "./drawing-pictures.js";
import type { PictureKit } from "./scroll-anchor-pictures.js";

type SceneNode = ReturnType<PictureKit["div"]>;

export type DrawnKit = {
  picture: (property: string, name: string, children: SceneNode[]) => void;
  div: PictureKit["div"];
  /** An archive file of 12 by 8 pixels, each another color. */
  tile: string;
};

type Named = [name: string, commands: Json[], drawing?: Json];

const paint = (source: Json, extra: Json = {}): Json => ({
  source,
  opacity: 1,
  blend: "source-over",
  ...extra,
});
const stops = (...colors: string[]): Json[] =>
  colors.map((value, index) => ({ offset: index / (colors.length - 1), color: value }));
const across = (x0: number, x1: number, colors: string[], extra: Json = {}): Json => ({
  kind: "linearGradient",
  x0,
  y0: 0,
  x1,
  y1: 0,
  stops: stops(...colors),
  ...extra,
});
const layer = (extra: Json, commands: Json[]): Json[] => [
  { op: "beginLayer", opacity: 1, blend: "source-over", ...extra },
  ...commands,
  { op: "endLayer" },
];
const circle = (x: number, y: number, r: number): Json => ({
  segments: [arc(x, y, r, 0, Math.PI * 2), { kind: "close" }],
});

function imageCommands(tile: string): Named[] {
  const asset = { kind: "asset", asset: tile };
  const image = (extra: Json): Json => ({
    op: "image",
    image: asset,
    x: 20,
    y: 20,
    opacity: 1,
    blend: "source-over",
    ...extra,
  });
  return [
    ["image-file-at-its-own-size", [image({}), image({ x: 60, pixelsPerUnit: 0.25 })]],
    [
      "image-file-anchored-at-its-center",
      [image({ x: 100, y: 60, width: 60, anchor: [0.5, 0.5] })],
    ],
    [
      "image-parts-of-a-file",
      [
        image({ width: 48, height: 48, sourceRect: [0, 0, 6, 4], interpolation: "none" }),
        { op: "save" },
        { op: "transform", matrix: [0.8, 0.6, -0.6, 0.8, 120, 10] },
        image({ width: 48, height: 48, sourceRect: [6, 4, 6, 4], interpolation: "none" }),
        { op: "restore" },
      ],
    ],
    ...["none", "low", "medium", "high"].map((interpolation): Named => [
      `image-enlarged-with-${interpolation}`,
      [image({ width: 150, height: 90, interpolation })],
    ]),
    [
      "image-blended",
      [
        fill(rect(0, 0, 200, 60), color("#40c0ffff")),
        image({ width: 120, height: 80, blend: "multiply" }),
      ],
    ],
  ];
}

function imagePaints(tile: string): Named[] {
  const source = (tileX: string, tileY: string, extra: Json = {}): Json => ({
    kind: "image",
    image: { kind: "asset", asset: tile },
    x: 70,
    y: 40,
    width: 48,
    height: 32,
    tileX,
    tileY,
    ...extra,
  });
  return [
    ...["pad", "repeat", "reflect", "decal"].map((mode): Named => [
      `image-paint-${mode}`,
      [fill(rect(10, 10, 180, 100), paint(source(mode, mode)))],
    ]),
    ["image-paint-mixed-tiles", [fill(circle(100, 60, 50), paint(source("repeat", "pad")))]],
    [
      "image-paint-turned",
      [
        fill(
          rect(10, 10, 180, 100),
          paint(source("repeat", "repeat", { matrix: [0.8, 0.6, -0.6, 0.8, 30, -20] })),
        ),
      ],
    ],
    [
      "image-paint-of-a-part-on-a-stroke",
      [
        stroke(
          circle(100, 60, 40),
          paint(source("repeat", "reflect", { sourceRect: [0, 0, 6, 8], width: 24 })),
          line(20),
        ),
      ],
    ],
  ];
}

function paints(): Named[] {
  const down = {
    kind: "linearGradient",
    x0: 0,
    y0: 10,
    x1: 0,
    y1: 110,
    stops: stops("#ffffffff", "#ffffff00"),
  };
  const rainbow = ["#ff0000ff", "#00ff00ff", "#0000ffff"];
  const composite = (blend: string): Json => ({
    kind: "composite",
    destination: across(10, 190, rainbow),
    source: down,
    blend,
  });
  const hard = (extra: Json = {}): Json => ({ ...color("#202060ff"), antialias: false, ...extra });
  return [
    ...["destination-in", "multiply", "source-over", "xor"].map((blend): Named => [
      `paint-of-two-${blend}`,
      [fill(rect(10, 10, 180, 100), paint(composite(blend)))],
    ]),
    [
      "paint-of-two-turned",
      [
        { op: "transform", matrix: [0.9, 0.3, -0.3, 0.9, 20, -10] },
        fill(circle(100, 60, 45), paint(composite("destination-in"), { opacity: 0.7 })),
      ],
    ],
    [
      "gradient-that-stops-at-its-ends",
      [
        fill(rect(10, 10, 180, 40), paint(across(60, 140, rainbow, { spread: "decal" }))),
        fill(
          rect(10, 60, 180, 50),
          paint({
            kind: "radialGradient",
            x0: 100,
            y0: 85,
            r0: 5,
            x1: 100,
            y1: 85,
            r1: 20,
            stops: stops("#ff8000ff", "#0040ffff"),
            spread: "decal",
          }),
        ),
      ],
    ],
    [
      "gradient-in-linear-light",
      [
        fill(rect(10, 10, 180, 45), paint(across(10, 190, rainbow, { colorSpace: "srgb-linear" }))),
        fill(rect(10, 65, 180, 45), paint(across(10, 190, rainbow))),
      ],
    ],
    [
      "colors-over-triangles",
      [
        { op: "transform", matrix: [0.95, 0.1, -0.1, 0.95, 8, 0] },
        fill(
          rect(10, 10, 170, 90),
          paint({
            kind: "mesh",
            points: [
              [10, 10],
              [180, 10],
              [180, 100],
              [10, 100],
              [70, 30],
              [130, 30],
              [100, 90],
            ],
            colors: [
              "#ff0000ff",
              "#ffff00ff",
              "#00ff0000",
              "#0000ffff",
              "#000000ff",
              "#ffffffff",
              "#ff00ff80",
            ],
            triangles: [
              [0, 1, 2],
              [0, 2, 3],
              [4, 5, 6],
            ],
          }),
        ),
      ],
    ],
    [
      "backdrop-moved-by-a-layer",
      [
        fill(rect(0, 0, 200, 120), paint(across(0, 200, rainbow))),
        ...layer(
          {
            filters: [
              {
                kind: "colorMatrix",
                values: [0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0],
              },
            ],
          },
          [fill(circle(100, 60, 40), paint({ kind: "backdrop" }))],
        ),
      ],
    ],
    [
      "hard-edges",
      [
        fill(circle(50, 60, 35), hard()),
        stroke(
          {
            segments: [
              { kind: "move", x: 100, y: 20 },
              { kind: "line", x: 190, y: 55 },
            ],
          },
          hard(),
          line(7),
        ),
        text("Hard", 105, 100, { paint: hard() }),
      ],
    ],
    ["hard-edges-under-half-alpha", [fill(circle(100, 60, 45), { ...hard(), opacity: 0.5 })]],
    [
      "dithered",
      [
        fill(
          rect(0, 0, 200, 120),
          paint(across(0, 200, ["#202020ff", "#303030ff"]), { dither: true }),
        ),
      ],
    ],
  ];
}

function linearLight(): Named[] {
  const space = { colorSpace: "srgb-linear" };
  return [
    [
      "linear-light-blending",
      [
        fill(rect(0, 0, 200, 120), color("#000000ff")),
        fill(rect(20, 20, 100, 60), color("#ffffff80")),
        fill(circle(130, 70, 40), color("#ff0000ff", 0.5)),
      ],
      space,
    ],
    [
      "linear-light-gradient",
      [fill(rect(10, 10, 180, 100), paint(across(10, 190, ["#ff0000ff", "#00ff00ff"])))],
      space,
    ],
    [
      "linear-light-layer",
      [
        fill(rect(0, 0, 200, 120), color("#2040c0ff")),
        ...layer({ opacity: 0.5 }, [fill(circle(100, 60, 45), color("#ffe040ff"))]),
      ],
      space,
    ],
  ];
}

function layers(): Named[] {
  const shapes = [
    fill(rect(50, 25, 100, 70), color("#3070e0ff")),
    fill(circle(100, 60, 22), color("#ffe040ff")),
  ];
  const shadow = (extra: Json = {}): Json => ({
    kind: "shadow",
    color: "#000000c0",
    stdDeviation: 4,
    dx: 6,
    dy: 8,
    ...extra,
  });
  return [
    ["projected-back-from-its-top", layer({ projection: [1, 0, 0, 0, 1, 0, 0, 0.005, 1] }, shapes)],
    [
      "projected-to-one-side",
      layer({ projection: [0.7, 0, 20, -0.15, 0.9, 20, -0.002, 0, 1], opacity: 0.8 }, [
        ...shapes,
        text("Text", 60, 90),
      ]),
    ],
    [
      "projected-in-a-clip",
      [
        { op: "clip", path: circle(100, 60, 45), fillRule: "nonzero" },
        ...layer({ projection: [1.2, 0.2, -30, 0, 1.2, -10, 0.001, 0.001, 1] }, shapes),
      ],
    ],
    ...["pad", "repeat", "reflect"].map((past): [string, Json[]] => [
      `filter-blur-past-the-edges-${past}`,
      layer({ filters: [{ kind: "blur", stdDeviationX: 8, stdDeviationY: 4, past }] }, [
        fill(rect(0, 0, 90, 70), color("#2060d0ff")),
        fill(rect(150, 40, 50, 80), color("#e04040c0")),
      ]),
    ]),
    ["filter-shadow", layer({ filters: [shadow()] }, shapes)],
    ["filter-shadow-above", layer({ filters: [shadow({ above: true })] }, shapes)],
    ["filter-shadow-alone", layer({ filters: [shadow({ only: true })] }, shapes)],
    ["filter-shadow-inside", layer({ filters: [shadow({ inverted: true, above: true })] }, shapes)],
    [
      "filter-alpha-threshold",
      layer(
        {
          filters: [
            { kind: "blur", stdDeviationX: 6, stdDeviationY: 6 },
            { kind: "alphaThreshold", min: 0.5, max: 1, color: "#e02020ff" },
          ],
        },
        [
          fill(circle(75, 60, 28), color("#000000ff")),
          fill(circle(125, 60, 28), color("#000000ff")),
        ],
      ),
    ],
    [
      "filter-in-linear-light",
      layer(
        {
          filterColorSpace: "srgb-linear",
          filters: [{ kind: "blur", stdDeviationX: 5, stdDeviationY: 5 }],
        },
        [
          fill(rect(20, 20, 80, 80), color("#ff0000ff")),
          fill(rect(100, 20, 80, 80), color("#00ff00ff")),
        ],
      ),
    ],
  ];
}

function paragraphs(): Named[] {
  const box = (extra: Json): Json => ({
    op: "textBox",
    text: "Lines that the platform lays out in a box",
    x: 20,
    y: 10,
    width: 150,
    anchor: [0, 0],
    align: "start",
    rightToLeft: false,
    font: { families: ["sans-serif"], size: 20, weight: 700, italic: false },
    paint: color("#202020ff"),
    ...extra,
  });
  return [
    [
      "text-box-part-of-its-characters",
      [box({ paint: color("#20202040") }), box({ range: [6, 24], paint: color("#c02020ff") })],
    ],
    ["text-box-outlined", [box({ stroke: line(1.5) })]],
    ["text-at-exact-positions", [text("Exact positions", 20.3, 60, { exactPositions: true })]],
  ];
}

/** Drawings beside the children of their element. */
function besideChildren({ picture, div, tile }: DrawnKit): void {
  const native = (commands: Json[], children: SceneNode[], style: Json = {}, extra: Json = {}) => ({
    ...div({ display: "flow-root", width: "200px", height: "120px", ...style } as never, children),
    drawing: { source: "compose-draw-scope", width: 200, height: 120, commands, ...extra },
  });
  const child = () => [
    div(
      {
        width: "80px",
        height: "40px",
        marginTop: "20px",
        marginStart: "20px",
        background: "#ffe040",
      } as never,
      "Child",
    ),
  ];
  const content = { op: "content" };
  const under = fill(circle(60, 60, 50), color("#3070e0ff"));
  const over = fill(rect(80, 10, 60, 60), color("#e0202080"));
  const show = (name: string, node: SceneNode) => picture("drawing", name, [node]);
  show("content-between-commands", native([under, content, over], child()));
  show("content-under-everything", native([content, over], child(), { background: "#e0ffe0" }));
  show(
    "content-in-a-box-with-padding",
    native([under, content, over], child(), {
      boxSizing: "border-box",
      paddingTop: "10px",
      paddingBottom: "10px",
      paddingStart: "10px",
      paddingEnd: "10px",
      borderWidth: "4px",
      borderStyle: "solid",
      borderColor: "#208020",
    }),
  );
  show("content-in-a-faded-layer", native([under, ...layer({ opacity: 0.5 }, [content])], child()));
  show(
    "content-masked-by-a-gradient",
    native(
      layer({}, [
        content,
        fill(
          rect(0, 0, 200, 120),
          paint(across(20, 110, ["#000000ff", "#00000000"]), { blend: "destination-in" }),
        ),
      ]),
      child(),
    ),
  );
  show(
    "content-moved-and-scaled",
    native(
      [
        { op: "save" },
        { op: "transform", matrix: [1.5, 0, 0, 1.5, 10, 0] },
        content,
        { op: "restore" },
      ],
      child(),
    ),
  );
  const element = (extra: Json): Json => ({
    op: "image",
    image: { kind: "element", element: "root.0.0" },
    x: 0,
    y: 0,
    opacity: 1,
    blend: "source-over",
    ...extra,
  });
  show(
    "children-as-pictures",
    native(
      [
        element({ x: 10, y: 10 }),
        element({ x: 100, y: 60, opacity: 0.5 }),
        element({ x: 110, y: 5, width: 40, height: 20 }),
      ],
      child(),
    ),
  );
  show(
    "file-beside-content",
    native(
      [
        {
          op: "image",
          image: { kind: "asset", asset: tile },
          x: 100,
          y: 60,
          width: 60,
          height: 40,
          opacity: 1,
          blend: "source-over",
          interpolation: "none",
        },
        content,
      ],
      child(),
    ),
  );
}

export function drawnPictures(kit: DrawnKit): void {
  const all = [
    ...imageCommands(kit.tile),
    ...imagePaints(kit.tile),
    ...paints(),
    ...linearLight(),
    ...layers(),
    ...paragraphs(),
  ];
  for (const [name, commands, extra] of all)
    kit.picture("drawing", name, [
      {
        ...kit.div({ width: "200px", height: "120px" }),
        drawing: { source: "compose-draw-scope", width: 200, height: 120, commands, ...extra },
      },
    ]);
  besideChildren(kit);
}
