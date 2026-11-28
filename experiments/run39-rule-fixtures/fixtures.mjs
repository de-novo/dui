// One real source row per neutral meaning in docs/en/platform-mapping-rules.md.
// jsx is the TSX dui model reads. body is the same elements Chrome paints.
// negativeBody/negativeCss remove or invert the distinctive feature.

const shell = (css, body) => `<!doctype html>
<meta charset="utf-8">
<style>
  * { box-sizing: border-box }
  html, body { margin: 0; background: #fff }
  body { font: 16px system-ui, sans-serif }
${css}
</style>
${body}
`;

export const rows = [
  {
    id: "flow.block",
    file: "flow-block",
    fn: "Block",
    align: true,
    jsx: `<section>
      <div className="a" />
      <div className="b" />
    </section>`,
    body: `<section><div class="a"></div><div class="b"></div></section>`,
    css: `.a { margin-bottom: 24px; width: 120px; height: 20px; background-color: #921c36; }
.b { margin-top: 16px; width: 80px; height: 20px; background-color: #16745c; }`,
    negativeCss: `.a, .b { margin: 0; width: 120px; height: 20px; background-color: #921c36; }`,
    probes: [
      { name: "a", sel: "section > div:nth-child(1)", rect: true, style: ["backgroundColor", "marginBottom", "height"] },
      { name: "b", sel: "section > div:nth-child(2)", rect: true, style: ["backgroundColor", "marginTop", "height"] },
    ],
  },
  {
    id: "flow.inline",
    file: "flow-inline",
    fn: "Inline",
    align: true,
    jsx: `<section className="line">
      <span>가 A </span>
      <span className="icon" />
      <span> z</span>
    </section>`,
    body: `<section class="line"><span>가 A </span><span class="icon"></span><span> z</span></section>`,
    css: `.line { width: 160px; }
.icon { display: inline-block; width: 12px; height: 12px; background-color: #921c36; }`,
    negativeBody: `<section class="line"><span>가 A z</span></section>`,
    probes: [
      { name: "line", sel: "section", rect: true, text: true },
      { name: "icon", sel: "span", index: 1, rect: true, style: ["display", "backgroundColor", "width"] },
    ],
  },
  {
    id: "layout.axis",
    file: "layout-axis",
    fn: "Axis",
    align: true,
    widthSensitive: true,
    jsx: `<section className="row">
      <span className="label">Flexible label under pressure wraps on a narrow row only</span>
      <span className="icon" />
    </section>`,
    body: `<section class="row"><span class="label">Flexible label under pressure wraps on a narrow row only</span><span class="icon"></span></section>`,
    css: `.row { display: flex; flex-direction: row; align-items: center; width: 100%; gap: 8px; }
.label { flex-grow: 1; flex-shrink: 1; flex-basis: 0%; }
.icon { width: 24px; height: 24px; background-color: #921c36; flex-grow: 0; flex-shrink: 0; flex-basis: 24px; }`,
    negativeCss: `.row { display: flex; flex-direction: column; width: 100%; gap: 8px; }
.label { flex-grow: 1; }
.icon { width: 24px; height: 24px; background-color: #921c36; }`,
    probes: [
      { name: "row", sel: "section", rect: true, style: ["display", "flexDirection"] },
      { name: "label", sel: "span", index: 0, rect: true },
      { name: "icon", sel: "span", index: 1, rect: true },
    ],
  },
  {
    id: "layout.grid",
    file: "layout-grid",
    fn: "Grid",
    widthSensitive: true,
    jsx: `<section>
      <div className="fixed">
        <div className="span">Span</div>
        <div className="cell">B</div>
        <div className="cell">C</div>
      </div>
      <div className="fit">
        <div className="cell">1</div>
        <div className="cell">2</div>
        <div className="cell">3</div>
        <div className="cell">4</div>
        <div className="cell">5</div>
        <div className="cell">6</div>
      </div>
    </section>`,
    body: `<section><div class="fixed"><div class="span">Span</div><div class="cell">B</div><div class="cell">C</div></div><div class="fit"><div class="cell">1</div><div class="cell">2</div><div class="cell">3</div><div class="cell">4</div><div class="cell">5</div><div class="cell">6</div></div></section>`,
    css: `.fixed { display: grid; grid-template-columns: 40px 60px; gap: 8px; width: 160px; }
.span { grid-column: span 2; height: 18px; background-color: #921c36; }
.cell { height: 18px; background-color: #16745c; }
.fit { display: grid; grid-template-columns: repeat(auto-fit, minmax(80px, 1fr)); gap: 8px; width: 100%; margin-top: 8px; }`,
    negativeCss: `.fixed, .fit { display: block; width: 160px; }
.span, .cell { height: 18px; background-color: #16745c; }`,
    probes: [
      { name: "fixed", sel: "section > div", index: 0, rect: true, style: ["display", "gridTemplateColumns"] },
      { name: "span", sel: "section > div > div", index: 0, rect: true },
      { name: "fit", sel: "section > div", index: 1, rect: true, style: ["display", "gridTemplateColumns"] },
    ],
  },
  {
    id: "layout.overlay",
    file: "layout-overlay",
    fn: "Overlay",
    align: true,
    jsx: `<section className="stage"><div className="badge" /></section>`,
    body: `<section class="stage"><div class="badge"></div></section>`,
    css: `.stage { position: relative; width: 160px; height: 90px; margin-top: 18px; margin-left: 28px; background-color: #e7e1d6; }
.badge { position: absolute; left: 24px; top: 16px; width: 36px; height: 20px; background-color: #921c36; }`,
    negativeCss: `.stage { position: relative; width: 160px; height: 90px; margin-top: 18px; margin-left: 28px; background-color: #e7e1d6; }
.badge { position: static; width: 36px; height: 20px; background-color: #921c36; }`,
    probes: [
      { name: "stage", sel: "section", rect: true },
      { name: "badge", sel: "section > div", rect: true, style: ["position", "left", "top"] },
    ],
  },
  {
    id: "text.run",
    file: "text-run",
    fn: "Run",
    align: true,
    jsx: `<p className="run">Wrap boundary for glyph ink.</p>`,
    body: `<p class="run">Wrap boundary for glyph ink.</p>`,
    css: `.run { width: 90px; font-size: 16px; line-height: 24px; color: #1a1a1a; }`,
    negativeCss: `.run { width: 420px; font-size: 16px; line-height: 24px; color: #1a1a1a; }`,
    probes: [{ name: "run", sel: "p", rect: true, text: true, lines: true, style: ["width", "fontSize", "lineHeight"] }],
  },
  {
    id: "image.fit",
    file: "image-fit",
    fn: "Fit",
    jsx: `<section><img className="crop" src="./mark.png" alt="Mark" /></section>`,
    body: `<section><img class="crop" src="/source/oracle/mark.png" alt="Mark"></section>`,
    css: `.crop { width: 48px; height: 32px; object-fit: cover; background-color: #e7e1d6; }`,
    negativeBody: `<section><div class="crop"></div></section>`,
    probes: [
      { name: "img", sel: "img", rect: true, attr: ["alt"], box: true },
      { name: "fallback", sel: "section", text: true },
    ],
  },
  {
    id: "control.edit",
    file: "control-edit",
    fn: "Edit",
    focus: true,
    jsx: `<section>
      <input aria-label="Name" defaultValue="" />
      <input aria-label="Name" defaultValue="Ada" />
    </section>`,
    body: `<section><input aria-label="Name" value=""><input aria-label="Name" value="Ada"></section>`,
    css: `input { display: block; width: 120px; height: 28px; margin-bottom: 8px; }`,
    negativeBody: `<section><input aria-label="Name" value=""><input aria-label="Name" value=""></section>`,
    probes: [
      { name: "empty", sel: "input:nth-of-type(1)", rect: true, attr: ["value", "aria-label"] },
      { name: "filled", sel: "input:nth-of-type(2)", rect: true, attr: ["value"] },
      { name: "section", sel: "section", text: true },
    ],
  },
  {
    id: "control.action",
    file: "control-action",
    fn: "Action",
    jsx: `<div className="tight"><button disabled={true}>Save</button></div>`,
    body: `<div class="tight"><button disabled>Save</button></div>`,
    css: `.tight { width: 72px; }
button { background-color: #921c36; color: #ffffff; }`,
    negativeBody: `<div class="tight"><button>Save</button></div>`,
    probes: [
      { name: "button", sel: "button", rect: true, text: true, attr: ["disabled"], style: ["backgroundColor"] },
    ],
  },
  {
    id: "list.items",
    file: "list-items",
    fn: "Items",
    extra: `const rows = [{ id: "a", label: "Alpha" }, { id: "c", label: "Gamma" }];
export function Keyed() {
  return <ul>{rows.map(item => <li key={item.id}>{item.label}</li>)}</ul>;
}
const inserted = [{ id: "a", label: "Alpha" }, { id: "b", label: "Beta" }, { id: "c", label: "Gamma" }];
export function Inserted() {
  return <ul>{inserted.map(item => <li key={item.id}>{item.label}</li>)}</ul>;
}`,
    jsx: `<ul>
      <li key="a">Alpha</li>
      <li key="c">Gamma</li>
    </ul>`,
    body: `<ul><li>Alpha</li><li>Gamma</li></ul>`,
    css: `li { background-color: #e7e1d6; width: 100px; margin-bottom: 4px; }`,
    negativeBody: `<ul></ul>`,
    probes: [
      { name: "list", sel: "ul", rect: true, text: true, style: ["marginTop", "paddingLeft"] },
      { name: "first", sel: "li:nth-child(1)", text: true },
      { name: "second", sel: "li:nth-child(2)", text: true },
    ],
  },
  {
    id: "scroll.axis",
    file: "scroll-axis",
    fn: "Scroll",
    jsx: `<section>
      <div className="xport"><div className="wide" /></div>
      <div className="yport"><div className="tall" /></div>
    </section>`,
    body: `<section><div class="xport"><div class="wide"></div></div><div class="yport"><div class="tall"></div></div></section>`,
    css: `.xport { width: 80px; height: 30px; overflow-x: hidden; background-color: #e7e1d6; }
.wide { width: 160px; height: 30px; background-color: #921c36; }
.yport { width: 80px; height: 36px; overflow: auto; margin-top: 8px; background-color: #e7e1d6; }
.tall { width: 80px; height: 90px; background-color: #16745c; }`,
    negativeCss: `.xport { width: 80px; height: 30px; overflow: visible; background-color: #e7e1d6; }
.wide { width: 160px; height: 30px; background-color: #921c36; }
.yport { width: 80px; height: 36px; overflow: visible; margin-top: 8px; background-color: #e7e1d6; }
.tall { width: 80px; height: 90px; background-color: #16745c; }`,
    probes: [
      { name: "x", sel: "section > div", index: 0, rect: true, style: ["overflowX"], scroll: true },
      { name: "y", sel: "section > div", index: 1, rect: true, style: ["overflowX", "overflowY"], scroll: true },
    ],
  },
  {
    id: "navigation.destination",
    file: "navigation-destination",
    fn: "Destination",
    jsx: `<nav>
      <a href="/inbox">Inbox</a>
      <a href="/archive">Archive</a>
    </nav>`,
    body: `<nav><a href="/inbox">Inbox</a><a href="/archive">Archive</a></nav>`,
    css: `a { display: inline-block; margin-right: 12px; color: #1d4e89; }`,
    negativeBody: `<nav><span>Inbox</span><span>Archive</span></nav>`,
    probes: [
      { name: "inbox", sel: "a:nth-of-type(1)", rect: true, text: true, attr: ["href"], style: ["color"] },
      { name: "archive", sel: "a:nth-of-type(2)", attr: ["href"], text: true },
      { name: "nav", sel: "nav", text: true },
    ],
  },
  {
    id: "style.winner",
    file: "style-winner",
    fn: "Winner",
    align: true,
    jsx: `<div className="card">Layer</div>`,
    body: `<div class="card">Layer</div>`,
    css: `@layer base, late;
@layer base {
  .card {
    background-color: #921c36 !important;
    padding-top: 18px !important;
    padding-bottom: 18px !important;
    padding-inline-start: 18px !important;
    padding-inline-end: 18px !important;
    color: #ffffff;
  }
}
@layer late {
  .card {
    background-color: #16745c;
    padding-top: 4px;
    padding-bottom: 4px;
    padding-inline-start: 4px;
    padding-inline-end: 4px;
    color: #ffffff;
  }
}`,
    negativeCss: `.card { background-color: #16745c; padding-top: 4px; padding-bottom: 4px; padding-inline-start: 4px; padding-inline-end: 4px; color: #ffffff; }`,
    probes: [
      { name: "card", sel: "div", rect: true, text: true, style: ["backgroundColor", "paddingTop", "color"] },
    ],
  },
  {
    id: "style.default",
    file: "style-default",
    fn: "Defaults",
    jsx: `<section>
      <div className="init">Init</div>
      <div className="revert">Revert</div>
      <div className="wrap">
        <span className="plain">Plain</span>
        <span className="kid">Kid</span>
        <span className="sib">Sib</span>
      </div>
    </section>`,
    body: `<section><div class="init">Init</div><div class="revert">Revert</div><div class="wrap"><span class="plain">Plain</span><span class="kid">Kid</span><span class="sib">Sib</span></div></section>`,
    css: `.init { display: initial; width: 80px; height: 16px; background-color: #16745c; }
.revert { display: revert; width: 80px; height: 16px; background-color: #1d4e89; }
.wrap { color: #921c36; }
.kid { color: inherit; }
.sib { color: unset; }`,
    negativeCss: `.init { display: block; width: 80px; height: 16px; background-color: #16745c; }
.revert { display: block; width: 80px; height: 16px; background-color: #1d4e89; }
.wrap { color: #111111; }
.kid { color: inherit; }
.sib { color: unset; }`,
    probes: [
      { name: "init", sel: "section > div", index: 0, rect: true, style: ["display", "backgroundColor"] },
      { name: "revert", sel: "section > div", index: 1, style: ["display"] },
      { name: "plain", sel: "span", index: 0, style: ["color"] },
      { name: "kid", sel: "span", index: 1, style: ["color"] },
      { name: "sib", sel: "span", index: 2, style: ["color"] },
    ],
  },
  {
    id: "length.resolve",
    file: "length-resolve",
    fn: "Lengths",
    widthSensitive: true,
    jsx: `<section className="bound">
      <div className="pct" />
      <div className="em" />
      <div className="rem" />
      <div className="vw" />
    </section>`,
    body: `<section class="bound"><div class="pct"></div><div class="em"></div><div class="rem"></div><div class="vw"></div></section>`,
    css: `html { font-size: 20px; }
.bound { width: 200px; font-size: 10px; }
.pct { width: 50%; height: 16px; background-color: #921c36; }
.em { width: 8em; height: 16px; background-color: #16745c; }
.rem { width: 4rem; height: 16px; background-color: #1d4e89; }
.vw { width: 10vw; height: 16px; background-color: #c4a35a; }`,
    negativeCss: `.bound { width: 200px; }
.pct, .em, .rem, .vw { width: 10px; height: 16px; background-color: #111111; }`,
    probes: [
      { name: "pct", sel: "section > div", index: 0, rect: true },
      { name: "em", sel: "section > div", index: 1, rect: true },
      { name: "rem", sel: "section > div", index: 2, rect: true },
      { name: "vw", sel: "section > div", index: 3, rect: true },
    ],
  },
  {
    id: "paint.order",
    file: "paint-order",
    fn: "Paint",
    align: true,
    jsx: `<section className="stage">
      <div className="group"><div className="inner" /></div>
      <div className="outer" />
    </section>`,
    body: `<section class="stage"><div class="group"><div class="inner"></div></div><div class="outer"></div></section>`,
    css: `.stage { position: relative; width: 140px; height: 90px; }
.group { position: absolute; z-index: 2; left: 8px; top: 8px; width: 70px; height: 60px; }
.inner { position: absolute; z-index: 1; left: 0px; top: 0px; width: 50px; height: 40px; background-color: #16745c; }
.outer { position: absolute; z-index: 1; left: 36px; top: 28px; width: 50px; height: 40px; background-color: #921c36; }`,
    negativeCss: `.stage { position: relative; width: 140px; height: 90px; }
.group { position: absolute; z-index: 0; left: 8px; top: 8px; width: 70px; height: 60px; }
.inner { position: absolute; z-index: 1; left: 0px; top: 0px; width: 50px; height: 40px; background-color: #16745c; }
.outer { position: absolute; z-index: 1; left: 36px; top: 28px; width: 50px; height: 40px; background-color: #921c36; }`,
    sample: { x: 46, y: 36 },
    probes: [
      { name: "group", sel: "section > div", index: 0, style: ["zIndex"] },
      { name: "inner", sel: "section > div > div", index: 0, rect: true, style: ["zIndex", "backgroundColor"] },
      { name: "outer", sel: "section > div", index: 1, rect: true, style: ["zIndex"] },
    ],
  },
];

export function page(row, negative) {
  const css = negative && row.negativeCss ? row.negativeCss : row.css;
  const body = negative && row.negativeBody ? row.negativeBody : row.body;
  return shell(css, body);
}

export function tsx(row) {
  return `export default function ${row.fn}() {
  return (
    ${row.jsx}
  );
}
${row.extra ?? ""}
`;
}
