import type { Json } from "./cells.js";

function jsonScript(value: unknown): string {
  return JSON.stringify(value).replaceAll("<", "\\u003c");
}

export function pageHtml(
  model: Json,
  input: Json,
  browserJs: string,
  debugUnresolved: boolean,
): string {
  // Real-screen path: unresolved declarations stay unpainted and carry small out-of-flow
  // labels. Large overlay banners only render with --debug-unresolved.
  const unresolvedCss = debugUnresolved
    ? '.dui-unresolved{outline:2px dashed #d97706;}\n.dui-unresolved::after{content:"unresolved " attr(data-dui-unresolved);position:absolute;left:0;top:0;background:#fff7ed;color:#9a3412;font:10px sans-serif;z-index:2147483647;pointer-events:none;}'
    : "";
  return `<!doctype html><html><head><meta charset="utf-8"><style>
html,body{margin:0;padding:0;width:100%;height:100%;}
.dui-overlay>*{grid-area:1/1;}
.dui-placeholder{box-sizing:border-box;border:1px dashed #737373;background:#f5f5f5;color:#404040;font:11px ui-monospace,monospace;padding:1px 4px;}
${unresolvedCss}
</style></head><body><div id="dui-target"></div>
<script type="application/json" id="dui-model">${jsonScript(model)}</script>
<script type="application/json" id="dui-input">${jsonScript(input)}</script>
<script>${browserJs}</script>
</body></html>`;
}
