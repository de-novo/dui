const exact = document.getElementById("exact");
exact.attachShadow({ mode: "open" }).append(document.createElement("slot"));

const named = document.getElementById("named");
const namedRoot = named.attachShadow({ mode: "open" });
const namedSlot = document.createElement("slot");
namedSlot.name = "title";
namedRoot.append(namedSlot, document.createElement("slot"));

const nested = document.getElementById("nested");
const nestedRoot = nested.attachShadow({ mode: "open" });
const inner = document.createElement("div");
const innerSpan = document.createElement("span");
innerSpan.textContent = "Nested exact light";
inner.append(innerSpan);
inner.attachShadow({ mode: "open" }).append(document.createElement("slot"));
nestedRoot.append(inner);

const closed = document.getElementById("closed");
closed.attachShadow({ mode: "closed" }).textContent = "closed-secret";

const scoped = document.getElementById("scoped");
const scopedRoot = scoped.attachShadow({ mode: "open" });
const scopedStyle = document.createElement("style");
scopedStyle.textContent = ".scoped { color: rgb(9, 8, 7); }";
const shadowTarget = document.createElement("span");
shadowTarget.className = "scoped shadow-only-target";
shadowTarget.textContent = "Shadow evidence";
scopedRoot.append(scopedStyle, document.createElement("slot"), shadowTarget);
const adopted = new CSSStyleSheet();
adopted.replaceSync(":host { outline-color: rgb(4, 3, 2); }");
scopedRoot.adoptedStyleSheets = [adopted];

const live = document.getElementById("live");
const liveRoot = live.attachShadow({ mode: "open" });
const region = document.createElement("div");
region.id = "private-live-identifier";
region.setAttribute("role", "status");
region.setAttribute("aria-live", "polite");
region.setAttribute(
  "style",
  "position:absolute;width:1px;height:1px;padding:0;margin:-1px;border:0;clip:rect(0,0,0,0);overflow:hidden",
);
liveRoot.append(region);
