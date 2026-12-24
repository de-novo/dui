// Pages in motion for `compare-chrome-motion.mjs`: the kinds of values that change, the
// curves they follow and the ways an animation is timed. `css` styles the page; `.a` is a
// 60x60 box at 40,40 in a page of 240x160. `times` are milliseconds, 1000 is the length of
// one iteration unless the page says otherwise.

const TIMES = [0, 250, 500, 800, 1000];
const BOX = `<div class="a"></div>`;

/// `from` and `to` on the box over one second.
const change = (name, from, to, { html = BOX, css = "", easing = "linear", times = TIMES } = {}) => ({
  name, html, times,
  css: `${css} .a { animation: k 1s ${easing} both } @keyframes k { from { ${from} } to { ${to} } }`,
});

/// The box moves 100px with the given curve.
const curve = (name, easing, times = [100, 300, 500, 700, 900]) =>
  change(`easing-${name}`, "translate: 0", "translate: 100px", { easing, times });

/// The box moves 100px with the given `animation` after its name.
const timed = (name, animation, times) => ({
  name: `timing-${name}`, html: BOX, times,
  css: `.a { animation: k ${animation} } @keyframes k { to { translate: 100px } }`,
});

/// The box enters with the style `from`.
const enter = (name, from, to, transition, extra = {}) => ({
  name: `enter-${name}`, html: BOX, times: TIMES,
  css: `.a { ${to}; transition: ${transition} } @starting-style { .a { ${from} } }`, ...extra,
});

const SVG = `<svg width="200" height="140"><path class="p" d="M20 20 L120 20 L120 100 Z" fill="#38f" stroke="#111" stroke-width="6"/></svg>`;

const VALUES = [
  change("opacity", "opacity: 0", "opacity: 1"),
  change("color-srgb", "background-color: #ff0000", "background-color: #0000ff"),
  change("color-alpha", "background-color: transparent", "background-color: rgb(0 128 255)"),
  change("color-half-alpha", "background-color: rgb(255 0 0 / 0.2)", "background-color: rgb(0 0 255 / 0.9)"),
  change("color-oklch", "background-color: oklch(0.7 0.2 30)", "background-color: oklch(0.6 0.2 250)"),
  change("color-lab-with-srgb", "background-color: lab(60 60 40)", "background-color: #0000ff"),
  change("color-hsl", "background-color: hsl(10 90% 50%)", "background-color: hsl(200 90% 50%)"),
  change("color-current", "color: #ff0000", "color: #00aa00", { html: `<div class="a"><i></i></div>`, css: "i { display: block; width: 30px; height: 30px; background: currentcolor }" }),
  change("width", "width: 10px", "width: 120px"),
  change("width-percent", "width: 10px", "width: 80%"),
  change("width-calc", "width: calc(10% + 5px)", "width: calc(50% - 20px)"),
  change("width-em", "font-size: 10px; width: 4em", "font-size: 20px; width: 6em"),
  change("height-auto", "height: 0", "height: auto", { css: ".a { interpolate-size: allow-keywords } i { display: block; height: 90px }", html: `<div class="a"><i></i></div>` }),
  change("margin", "margin-left: -30px", "margin-left: 50px"),
  change("padding", "padding: 0", "padding: 10px 40px"),
  change("inset", "left: 0; top: 0", "left: 50%; top: 90px"),
  change("inset-right", "right: 0; left: auto", "right: 160px; left: auto"),
  change("min-max", "max-width: 10px; min-height: 0", "max-width: 50px; min-height: 100px"),
  change("flex-grow", "flex-grow: 0", "flex-grow: 3", { css: ".f { display: flex; width: 200px } .a { position: static; width: 20px } .b { width: 20px; flex-grow: 1; height: 60px; background: #fa0 }", html: `<div class="f"><div class="a"></div><div class="b"></div></div>` }),
  change("grid-columns", "grid-template-columns: 20px 1fr", "grid-template-columns: 120px 1fr", { css: ".a { display: grid; width: 200px; background: none } .a i { height: 60px; background: #38f } .a b { background: #fa0 }", html: `<div class="a"><i></i><b></b></div>` }),
  change("gap", "gap: 0", "gap: 40px", { css: ".a { display: flex; width: 200px; background: none } .a i { width: 30px; height: 30px; background: #38f }", html: `<div class="a"><i></i><i></i><i></i></div>` }),
  change("aspect-ratio", "aspect-ratio: 1", "aspect-ratio: 3", { css: ".a { height: auto }" }),
  change("border", "border: 0 solid #f00", "border: 20px solid #00f"),
  change("border-style", "border: 10px solid #f00", "border: 10px dashed #f00", { times: [0, 400, 600, 1000] }),
  change("border-radius", "border-radius: 0", "border-radius: 50%"),
  change("border-radius-elliptic", "border-radius: 0 30px", "border-radius: 30px 0 / 10px 20px"),
  change("outline", "outline: 0 solid #f00; outline-offset: 0", "outline: 8px solid #00f; outline-offset: 10px"),
  change("background-position", "background-position: 0 0", "background-position: 100% 50%", { css: ".a { width: 160px; background: linear-gradient(#f00, #00f) 0 0 / 40px 40px no-repeat #ddd }" }),
  change("background-position-units", "background-position: 10px 5px", "background-position: 100% 50%", { css: ".a { width: 160px; background: linear-gradient(#f00, #00f) 0 0 / 40px 40px no-repeat #ddd }" }),
  change("background-size", "background-size: 20px 20px", "background-size: 100% 60px", { css: ".a { width: 160px; background: linear-gradient(#f00, #00f) no-repeat #ddd }" }),
  change("background-gradient", "background-image: linear-gradient(#f00, #ff0)", "background-image: linear-gradient(#00f, #0ff)"),
  change("z-index", "z-index: 0", "z-index: 4", { css: ".b { position: absolute; z-index: 2; left: 60px; top: 60px; width: 60px; height: 60px; background: #fa0 }", html: `${BOX}<div class="b"></div>` }),
  change("visibility", "visibility: hidden", "visibility: visible", { times: [0, 1, 500, 1000] }),
  change("visibility-hide", "visibility: visible", "visibility: hidden", { times: [0, 500, 999, 1000] }),
  change("display", "display: none", "display: block", { times: [0, 1, 500, 1000] }),
  change("display-hide", "display: block", "display: none", { times: [0, 500, 999, 1000] }),
  change("discrete", "position: absolute; float: none", "position: relative; float: right", { times: [0, 499, 500, 1000] }),
  change("overflow", "overflow: hidden", "overflow: visible", { times: [0, 499, 501], css: "i { display: block; width: 100px; height: 30px; background: #fa0 }", html: `<div class="a"><i></i></div>` }),
  change("object-position", "object-position: 0 0", "object-position: 100% 100%", { css: ".a { object-fit: none }", html: `<img class="a" alt="" src="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='30' height='30'%3E%3Crect width='30' height='30' fill='red'/%3E%3C/svg%3E">` }),
];

const TRANSFORMS = [
  change("translate-percent", "transform: translate(0)", "transform: translate(50%, calc(10px + 25%))"),
  change("translate-sum", "translate: calc(50% + 10px) 0", "translate: calc(100% - 10px) calc(10px + 50%)"),
  change("transform-matched", "transform: translateX(0) rotate(0deg)", "transform: translateX(80px) rotate(270deg)"),
  change("transform-none", "transform: none", "transform: rotate(90deg) scale(1.5)"),
  change("transform-prefix", "transform: translateX(20px)", "transform: translateX(80px) rotate(90deg)"),
  change("transform-decomposed", "transform: rotate(45deg)", "transform: scale(1.5) translateX(30px)"),
  change("transform-decomposed-skew", "transform: skewX(30deg)", "transform: matrix(0, 1, -1.5, 0, 20, 10)"),
  change("transform-rotate-axes", "transform: rotateX(60deg)", "transform: rotateY(60deg)"),
  change("transform-perspective", "transform: perspective(200px) rotateY(0deg)", "transform: perspective(400px) rotateY(80deg)"),
  change("transform-matrix3d", "transform: rotate3d(1, 1, 0, 40deg)", "transform: translateZ(20px) scale(0.5)"),
  change("transform-flip", "transform: scale(1)", "transform: scale(-1, 1.4)"),
  change("transform-origin", "transform-origin: 0 0", "transform-origin: 100% 50%", { css: ".a { transform: rotate(30deg) }" }),
  change("individual", "translate: 0; rotate: 0deg; scale: 1", "translate: 60px 20px; rotate: 120deg; scale: 0.5 1.5"),
  change("individual-one", "rotate: 0deg", "rotate: 90deg", { css: ".a { translate: 40px; scale: 1.2; transform: skewY(10deg) }" }),
  change("individual-axis", "rotate: x 0deg", "rotate: y 80deg"),
  change("perspective", "perspective: 100px", "perspective: 400px", { css: ".a { background: none } i { display: block; height: 60px; background: #38f; transform: rotateY(50deg) }", html: `<div class="a"><i></i></div>` }),
  change("offset-path", "offset-distance: 0%", "offset-distance: 100%", { css: ".a { left: 0; top: 0; width: 24px; height: 24px; offset-path: path('M20 100 C20 0 180 0 180 100') }" }),
];

const EFFECTS = [
  change("box-shadow", "box-shadow: 0 0 0 0 #f00", "box-shadow: 20px 10px 10px 5px #00f"),
  change("box-shadow-lists", "box-shadow: none", "box-shadow: 10px 10px 0 #f00, -10px -10px 0 #0a0"),
  change("box-shadow-inset", "box-shadow: inset 0 0 0 0 #f00", "box-shadow: inset 10px 20px 0 #f00"),
  change("box-shadow-mixed", "box-shadow: inset 0 0 0 5px #f00", "box-shadow: 10px 10px 0 #f00", { times: [0, 400, 600, 1000] }),
  change("filter", "filter: grayscale(0)", "filter: grayscale(1)", { css: ".a { background: #f50 }" }),
  change("filter-list", "filter: brightness(1) opacity(1)", "filter: brightness(0.5) opacity(0.4)"),
  change("filter-none", "filter: none", "filter: hue-rotate(180deg) saturate(0.5)"),
  change("filter-mismatched", "filter: invert(1)", "filter: sepia(1)", { times: [0, 400, 600, 1000] }),
  change("filter-blur", "filter: blur(0)", "filter: blur(8px)"),
  change("filter-drop-shadow", "filter: drop-shadow(0 0 0 #f00)", "filter: drop-shadow(20px 10px 0 #00f)"),
  change("clip-inset", "clip-path: inset(0)", "clip-path: inset(10px 20% 30px 5px round 10px)"),
  change("clip-circle", "clip-path: circle(0 at 0 0)", "clip-path: circle(50% at 50% 50%)"),
  change("clip-ellipse", "clip-path: ellipse(10px 30px)", "clip-path: ellipse(30px 10px at 40px 40px)"),
  change("clip-polygon", "clip-path: polygon(0 0, 100% 0, 100% 100%)", "clip-path: polygon(50% 0, 100% 100%, 0 100%)"),
  change("clip-polygon-mismatched", "clip-path: polygon(0 0, 100% 0, 100% 100%)", "clip-path: polygon(0 0, 100% 0, 100% 100%, 0 100%)", { times: [0, 400, 600, 1000] }),
  change("clip-path-data", "clip-path: path('M0 0 L60 0 L60 60 Z')", "clip-path: path('M30 0 L60 60 L0 60 Z')"),
  change("clip-inset-units", "clip-path: inset(10px 20px round 0)", "clip-path: inset(25% 10% round 50%)"),
  change("clip-circle-units", "clip-path: circle(10px at 20px 20px)", "clip-path: circle(50% at 100% 50%)"),
  change("clip-ellipse-units", "clip-path: ellipse(10px 50%)", "clip-path: ellipse(50% 10px)"),
  change("clip-polygon-units", "clip-path: polygon(0 0, 40px 0, 40px 40px)", "clip-path: polygon(50% 0, 100% 100%, 0 100%)"),
  change("clip-shapes", "clip-path: circle(20px)", "clip-path: inset(10px)", { times: [0, 400, 600, 1000] }),
  change("mask-size-units", "mask-size: 20px 20px", "mask-size: 100% 50%", { css: ".a { mask: linear-gradient(#000, #000) no-repeat }" }),
  change("mask-position", "mask-position: 0 0", "mask-position: 100% 0", { css: ".a { mask: linear-gradient(#000, #000) 0 0 / 20px 60px no-repeat }" }),
  change("mix-blend", "mix-blend-mode: normal", "mix-blend-mode: multiply", { times: [0, 400, 600], css: "body { background: #fd8 }" }),
  change("svg-fill", "fill: #f00", "fill: #00f", { html: SVG.replace(`"p"`, `"a"`), css: "svg .a { width: auto }" }),
  change("svg-stroke", "stroke-width: 1px; stroke: #f00", "stroke-width: 12px; stroke: #0a0", { html: SVG.replace(`"p"`, `"a"`) }),
  change("svg-dash", "stroke-dashoffset: 300", "stroke-dashoffset: 0", { html: SVG.replace(`"p"`, `"a"`), css: "svg .a { stroke-dasharray: 300; fill: none }" }),
  change("svg-path", "d: path('M20 20 L120 20 L120 100 Z')", "d: path('M20 100 L120 60 L40 20 Z')", { html: SVG.replace(`"p"`, `"a"`) }),
  change("svg-transform", "transform: rotate(0deg)", "transform: rotate(90deg)", { html: SVG.replace(`"p"`, `"a"`), css: "svg .a { transform-origin: 70px 60px }" }),
];

const TEXT = `<div class="a">Text moves</div>`;
const TEXT_CSS = ".a { width: 180px; background: none; font-size: 20px; line-height: 24px }";
const TEXTS = [
  change("text-color", "color: #f00", "color: #00f", { html: TEXT, css: TEXT_CSS }),
  change("text-size", "font-size: 10px; line-height: 20px", "font-size: 30px; line-height: 60px", { html: TEXT, css: TEXT_CSS }),
  change("letter-spacing", "letter-spacing: 0", "letter-spacing: 8px", { html: TEXT, css: TEXT_CSS }),
  change("word-spacing", "word-spacing: 0", "word-spacing: 40px", { html: TEXT, css: TEXT_CSS }),
  change("text-indent", "text-indent: 0", "text-indent: 50px", { html: TEXT, css: TEXT_CSS }),
  change("text-shadow", "text-shadow: none", "text-shadow: 10px 10px 0 #f00", { html: TEXT, css: TEXT_CSS }),
  change("text-align", "text-align: left", "text-align: right", { html: TEXT, css: TEXT_CSS, times: [0, 499, 500] }),
];

const TIMING = [
  curve("ease", "ease"), curve("ease-in", "ease-in"), curve("ease-out", "ease-out"), curve("ease-in-out", "ease-in-out"),
  curve("bezier-overshoot", "cubic-bezier(0.68, -0.55, 0.27, 1.55)"),
  curve("steps-end", "steps(4)", [0, 249, 250, 999, 1000]),
  curve("steps-start", "steps(4, jump-start)", [0, 249, 250, 999]),
  curve("steps-none", "steps(4, jump-none)", [0, 249, 250, 999]),
  curve("steps-both", "steps(4, jump-both)", [0, 249, 250, 999]),
  curve("linear-list", "linear(0, 0.5 20%, 1.2, 0.8 70% 80%, 1)"),
  timed("delay", "1s linear 0.5s", [0, 499, 750, 1500, 1501]),
  timed("negative-delay", "1s linear -0.3s", [0, 300, 699, 701]),
  timed("fill-backwards", "1s linear 0.5s reverse backwards", [0, 499, 750, 1600]),
  timed("fill-forwards", "1s linear forwards", [500, 1000, 3000]),
  timed("no-fill", "1s linear", [999, 1000]),
  timed("iterations", "1s linear 2.5 both", [1000, 1250, 2400, 2500, 4000]),
  timed("alternate", "1s linear 3 alternate both", [250, 1250, 2250, 3000]),
  timed("alternate-reverse", "1s linear 2 alternate-reverse both", [0, 250, 1250, 2000]),
  timed("infinite", "1s ease-in infinite", [10300, 100700]),
  timed("infinite-alternate", "1s ease-in infinite alternate", [10300, 101700]),
  timed("paused", "1s linear paused", [0]),
  {
    name: "timing-keyframes", html: BOX, times: [100, 250, 400, 600, 900],
    css: `.a { animation: k 1s both } @keyframes k { 0% { translate: 0; animation-timing-function: linear } 25%, 50% { translate: 100px; animation-timing-function: steps(3) } 100% { translate: 0 60px } }`,
  },
  {
    name: "timing-two-animations", html: BOX, times: [100, 500, 1200, 1900],
    css: `.a { animation: k 1s linear both, m 2s linear both } @keyframes k { to { translate: 100px; background: #f00 } } @keyframes m { to { width: 100px; background: #0a0 } }`,
  },
  {
    name: "timing-two-transforms", html: BOX, times: [250, 500, 1000],
    css: `.a { transform: skewX(10deg); animation: k 1s linear both, m 1s linear both } @keyframes k { to { transform: translateX(80px) } } @keyframes m { to { rotate: 90deg } }`,
  },
  {
    name: "timing-add", html: BOX, times: [0, 250, 500, 1000],
    css: `.a { translate: 20px 20px; margin-left: 10px; animation: k 1s linear both; animation-composition: add } @keyframes k { from { translate: 0; margin-left: 5px } to { translate: 80px; margin-left: 20px } }`,
  },
  {
    name: "timing-add-transform", html: BOX, times: [0, 250, 500, 1000],
    css: `.a { transform: rotate(30deg); animation: k 1s linear both; animation-composition: add } @keyframes k { from { transform: translateX(0) } to { transform: translateX(80px) } }`,
  },
  {
    name: "timing-accumulate", html: BOX, times: [0, 250, 500, 1000],
    css: `.a { transform: translateX(20px) rotate(10deg); animation: k 1s linear both; animation-composition: accumulate } @keyframes k { from { transform: translateX(0) rotate(0deg) } to { transform: translateX(60px) rotate(60deg) } }`,
  },
  {
    name: "timing-stagger", html: "<i></i><i></i><i></i><i></i>", times: [0, 150, 350, 600, 900],
    css: `i { display: block; width: 100px; height: 20px; margin: 4px; background: #38f; animation: k 0.4s ease-out both } @keyframes k { from { translate: 80px; opacity: 0 } } i:nth-child(2) { animation-delay: 0.1s } i:nth-child(3) { animation-delay: 0.2s } i:nth-child(4) { animation-delay: 0.3s }`,
  },
  {
    name: "timing-generated", html: BOX, times: [0, 250, 750],
    css: `.a::before { content: ""; position: absolute; inset: 10px; background: #fa0; animation: k 1s linear both } @keyframes k { to { translate: 80px; background: #f00 } }`,
  },
  {
    name: "timing-variable", html: `<div class="a"><i></i></div>`, times: [0, 250, 750],
    css: `@property --x { syntax: "<length>"; inherits: true; initial-value: 0px } .a { animation: k 1s linear both } i { display: block; width: var(--x); height: 20px; background: #fa0 } @keyframes k { to { --x: 100px } }`,
  },
  {
    name: "timing-nested", html: `<div class="a"><i></i></div>`, times: [0, 250, 750],
    css: `.a { animation: k 1s linear both } i { display: block; width: 20px; height: 20px; background: #fa0; animation: m 0.5s linear 2 } @keyframes k { to { opacity: 0.4; rotate: 90deg } } @keyframes m { to { translate: 40px } }`,
  },
  {
    name: "timing-scroll", html: `<div class="s"><div class="a"></div><p></p></div>`, times: [0], progress: 0.4,
    css: `.s { width: 200px; height: 120px; overflow: scroll; scrollbar-width: none; position: relative } p { margin: 0; height: 600px } .a { animation: k linear both; animation-timeline: scroll() } @keyframes k { to { translate: 100px; background: #f00 } }`,
  },
  {
    name: "timing-scroll-range", html: `<div class="s"><div class="a"></div><p></p></div>`, times: [0], progress: 0.4,
    css: `.s { width: 200px; height: 120px; overflow: scroll; scrollbar-width: none; position: relative } p { margin: 0; height: 600px } .a { animation: k linear both; animation-timeline: scroll(); animation-range: 20% 60% } @keyframes k { to { translate: 100px; background: #f00 } }`,
  },
  {
    name: "timing-decimal", html: BOX, times: [0, 200, 333, 600],
    css: `.a { animation: k 1s linear both } @keyframes k { 33.3% { translate: 90px } 66.6% { translate: 0 50px } }`,
  },
];

/// Which declaration and which `@keyframes` rule counts.
const ruled = (name, css, extra = {}) => ({ name: `cascade-${name}`, html: BOX, times: [250, 750], css, ...extra });
const MOVES = ".a { animation: k 1s linear both }";
const RIGHT = "@keyframes k { to { translate: 80px } }";
const DOWN = "@keyframes k { to { translate: 0 50px } }";
const CASCADE = [
  ruled("media", `${MOVES} ${DOWN} @media (min-width: 10px) { ${RIGHT} } @media (min-width: 9999px) { ${DOWN} }`),
  ruled("layer", `@layer x, y; ${MOVES} @layer y { ${RIGHT} } @layer x { ${DOWN} }`),
  ruled("prefixed", `${MOVES} ${RIGHT} ${DOWN.replace("@", "@-webkit-")}`),
  ruled("important", `${MOVES} .a { scale: 0.5 !important } @keyframes k { to { translate: 80px; rotate: 90deg; scale: 2 } }`),
  ruled("variable", `${MOVES} .a { --d: 80px } @keyframes k { to { translate: var(--d) } }`),
];

/// Values that change halfway though numbers and lengths could blend, and grids that open.
const GRID = ".g { display: grid; grid-template-columns: 40px 40px 40px } .g .a { position: static; width: auto }";
const STEPPED = [
  change("halfway-grid-line", "grid-column-start: 1", "grid-column-start: 3", { css: GRID, html: `<div class="g">${BOX}</div>`, times: [0, 499, 500] }),
  change("halfway-text-stroke", "-webkit-text-stroke-width: 0", "-webkit-text-stroke-width: 4px", { css: ".a { background: none; font-size: 30px }", html: `<div class="a">Hi</div>`, times: [0, 499, 500] }),
  change("halfway-grid-auto", "grid-auto-rows: 10px", "grid-auto-rows: 30px", { css: ".a { display: grid; height: auto }", html: `<div class="a"><i></i></div>`, times: [0, 499, 500] }),
  change("grid-rows-open", "grid-template-rows: 0fr", "grid-template-rows: 1fr", {
    css: ".a { display: grid; height: auto } i { display: block; overflow: hidden; background: #fa0 } b { display: block; height: 80px }",
    html: `<div class="a"><i><b></b></i></div>`,
  }),
];

const FRAME = { css: ".a { border: 10px solid; border-image: linear-gradient(#f00, #00f) 10 }" };
const FRAMES = [
  change("border-image-width", "border-image-width: 10px", "border-image-width: 30px", FRAME),
  change("border-image-slice", "border-image-slice: 5", "border-image-slice: 25", FRAME),
  change("border-image-outset", "border-image-outset: 0", "border-image-outset: 2", FRAME),
];

const ENTRIES = [
  enter("opacity", "opacity: 0", "opacity: 1", "opacity 1s linear"),
  enter("slide", "translate: 0 60px; opacity: 0", "translate: 0; opacity: 1", "all 1s"),
  enter("scale", "transform: scale(0.2)", "transform: none", "transform 1s ease-out"),
  enter("color", "background: #f00", "background: #00f", "background-color 1s linear"),
  enter("size", "width: 0; height: 0", "width: 120px; height: 90px", "width 1s linear, height 0.5s linear 0.5s"),
  enter("unlisted", "opacity: 0; width: 10px", "opacity: 1; width: 100px", "width 1s linear"),
  enter("discrete", "border-style: dashed; border-width: 8px", "border-style: solid; border-width: 8px", "all 1s linear allow-discrete", { times: [0, 499, 500, 1000] }),
  enter("not-discrete", "border-style: dashed; border-width: 0", "border-style: solid; border-width: 8px", "all 1s linear", { times: [0, 250, 750] }),
  enter("shadow", "box-shadow: none", "box-shadow: 10px 20px 0 #f00", "box-shadow 1s linear"),
  enter("inherited", "color: #f00", "color: #00f", "color 1s linear", { html: `<div class="a"><i></i></div>` }),
];
ENTRIES.at(-1).css += " i { display: block; width: 30px; height: 30px; background: currentcolor }";

/// The box gets the class `on` at time zero.
const turn = (name, from, to, transition, extra = {}) => ({
  name: `change-${name}`, html: BOX, times: TIMES, becomes: "a on",
  css: `.a { ${from} } .on { ${to}; transition: ${transition} }`, ...extra,
});

const CHANGES = [
  turn("color", "background: #f00", "background: #00f", "all 1s linear"),
  turn("several", "opacity: 1; left: 0", "opacity: 0.2; left: 100px; background: #f00", "opacity 1s ease, left 0.5s ease-in 0.5s"),
  turn("transform", "transform: rotate(0deg) scale(1)", "transform: rotate(90deg) scale(1.5); translate: 60px", "transform 1s linear, translate 0.5s linear"),
  turn("inherited", "color: #f00", "color: #00f", "color 1s linear", {
    html: `<div class="a"><i></i></div>`,
    css: `.a { color: #f00 } .on { color: #00f; transition: color 1s linear } i { display: block; width: 30px; height: 30px; background: currentcolor }`,
  }),
  turn("hidden", "opacity: 1; display: block", "opacity: 0; display: none", "opacity 1s linear, display 1s allow-discrete", { times: [0, 500, 999, 1000] }),
  turn("shown", "opacity: 0; display: none", "opacity: 1; display: block", "opacity 1s linear, display 1s allow-discrete", { times: [0, 500, 1000] }),
  turn("shown-starting", "opacity: 0; display: none", "opacity: 1; display: block", "opacity 1s linear, display 1s allow-discrete", {
    times: [0, 250, 750, 1000],
    css: `.a { opacity: 0; display: none } .on { opacity: 1; display: block; transition: opacity 1s linear, display 1s allow-discrete } @starting-style { .on { opacity: 0; } }`,
  }),
  turn("animation", "opacity: 1", "animation: k 1s linear both", "none", {
    css: `.on { animation: k 1s linear both } @keyframes k { from { translate: 100px 0 } to { background: #f00 } }`,
  }),
];

/// The page calls `animate()` on the box.
const script = (name, keyframes, timing, extra = {}) => ({
  name: `script-${name}`, html: BOX, times: TIMES, css: "",
  script: `document.querySelector(".a").animate(${JSON.stringify(keyframes)}, ${JSON.stringify(timing).replace('"Infinity"', "Infinity")});`, ...extra,
});

const SCRIPTS = [
  script("list", [{ opacity: 0, backgroundColor: "#f00" }, { opacity: 1, backgroundColor: "#00f" }], { duration: 1000 }),
  script("lists", { translate: ["0px", "100px", "40px"], opacity: [0.2, 1] }, { duration: 1000, fill: "both" }),
  script("easing", { translate: ["0px", "100px"], easing: "ease-in" }, { duration: 1000, easing: "steps(4)", fill: "forwards" }),
  script("offsets", [{ translate: "0px" }, { translate: "100px", offset: 0.25, easing: "ease-out" }, { translate: "30px" }], 1000),
  script("jump", [{ translate: "0px" }, { translate: "40px", offset: 0.5 }, { translate: "100px", offset: 0.5 }, { translate: "60px" }], 1000),
  script("implicit", [{ width: "120px", rotate: "45deg" }], { duration: 1000, delay: 200, fill: "both" }, { css: ".a { rotate: 10deg }" }),
  script("add", [{ transform: "translateX(0)" }, { transform: "translateX(60px)" }], { duration: 1000, composite: "add" }, { css: ".a { transform: rotate(30deg) }" }),
  script("endless", { translate: ["0px", "100px"] }, { duration: 300, iterations: "Infinity", direction: "alternate" }, { times: [0, 100, 400, 1250] }),
  script("iteration-start", { translate: ["0px", "100px"] }, { duration: 1000, iterationStart: 0.5, iterations: 1.5 }, { times: [0, 250, 750, 1250] }),
  script("above-css", { opacity: [0.2, 0.6] }, { duration: 1000 }, { css: ".a { animation: k 1s linear both } @keyframes k { from { opacity: 1; translate: 0 } to { opacity: 0; translate: 80px } }" }),
  script("relative", { width: ["2em", "var(--w)"], borderLeftColor: ["currentcolor", "#f00"] }, { duration: 1000 }, { css: ".a { font-size: 20px; --w: 50%; color: #0a0; border-left: 10px solid }" }),
];

/// A rectangle of an SVG with the SMIL animation `animation` inside it, and `extra` beside it.
const smil = (name, animation, { rect = `x="20" y="20" width="60" height="60"`, extra = "", times = [0, 250, 500, 800, 1000, 1500] } = {}) => ({
  name: `smil-${name}`, times, css: "",
  html: `<svg width="240" height="160">${extra}<rect ${rect} fill="#38f">${animation}</rect></svg>`,
});

const SMIL = [
  smil("x", `<animate attributeName="x" from="20" to="140" dur="1s" fill="freeze"/>`),
  smil("removed", `<animate attributeName="x" from="20" to="140" dur="1s"/>`),
  smil("fill", `<animate attributeName="fill" from="#ff0000" to="#0000ff" dur="1s" fill="freeze"/>`),
  smil("opacity-values", `<animate attributeName="opacity" values="1;0.2;0.8" keyTimes="0;0.3;1" dur="1s" fill="freeze"/>`),
  smil("discrete", `<animate attributeName="width" values="20;60;100" calcMode="discrete" dur="1s" fill="freeze"/>`),
  smil("spline", `<animate attributeName="x" values="20;140" calcMode="spline" keySplines="0.4 0 0.2 1" dur="1s" fill="freeze"/>`),
  smil("paced", `<animate attributeName="x" values="20;40;140" calcMode="paced" dur="1s" fill="freeze"/>`),
  smil("begin-repeat", `<animate attributeName="x" from="20" to="140" dur="0.4s" begin="0.2s" repeatCount="2" fill="freeze"/>`),
  smil("to", `<animate attributeName="x" to="140" dur="1s" fill="freeze"/>`),
  smil("set", `<set attributeName="fill" to="#00aa00" begin="0.4s"/>`),
  smil("rotate", `<animateTransform attributeName="transform" type="rotate" from="0 50 50" to="90 50 50" dur="1s" fill="freeze"/>`),
  smil("scale-sum", `<animateTransform attributeName="transform" type="scale" from="1" to="1.5" dur="1s" additive="sum" fill="freeze"/>`, { rect: `x="20" y="20" width="60" height="60" transform="translate(30 10)"` }),
  smil("translate-values", `<animateTransform attributeName="transform" type="translate" values="0 0;100 0;100 60" dur="1s" fill="freeze"/>`),
  smil("motion", `<animateMotion path="M0 0 L120 0 L120 60" dur="1s" fill="freeze"/>`, { rect: `x="0" y="0" width="30" height="20"` }),
  smil("motion-rotate", `<animateMotion path="M20 20 L160 120" rotate="auto" dur="1s" fill="freeze"/>`, { rect: `x="0" y="-10" width="40" height="20"` }),
  smil("mpath", `<animateMotion dur="1s" fill="freeze"><mpath href="#way"/></animateMotion>`, { rect: `x="0" y="0" width="30" height="20"`, extra: `<path id="way" d="M20 120 L120 20 L200 120" fill="none" stroke="none"/>` }),
  smil("key-points", `<animateMotion path="M20 20 L200 20" keyPoints="0;0.8;1" keyTimes="0;0.5;1" calcMode="linear" dur="1s" fill="freeze"/>`, { rect: `x="0" y="0" width="20" height="20"` }),
];

export const CASES = [...VALUES, ...TRANSFORMS, ...EFFECTS, ...TEXTS, ...TIMING, ...CASCADE, ...STEPPED, ...FRAMES, ...ENTRIES, ...CHANGES, ...SCRIPTS, ...SMIL];

export const page = ({ name, css, html, script }) => `<!doctype html>
<html lang="en"><head><title>${name}</title><style>
html { font-family: Arial; color: #111; background: #fff }
body { margin: 0 }
.a { position: absolute; left: 40px; top: 40px; width: 60px; height: 60px; background: #38f }
${css}
</style></head><body>${html}${script ? `<script>${script}</script>` : ""}</body></html>
`;
