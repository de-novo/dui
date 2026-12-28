// Synthetic catalog data. Only event names and observed outcomes are displayed.
const main = document.querySelector("main")!;
main.innerHTML = `
<button id="menu">Details</button>
<button id="handle">Move</button>
<div id="drag" draggable="true">Item</div>
<div id="drop">Collection</div>
<button id="tap">Inspect</button>
<div id="scroll" aria-label="Swatches"><div id="content"></div></div>
<button id="next" disabled>Continue</button>
<button id="shield">Shielded</button>
<button id="away">Off screen</button>
<button id="remove">Remove</button>
<button id="extra" hidden>Option</button>
<output id="result">Ready</output>
<output id="events"></output>`;
const el = (id: string) => document.getElementById(id)!;
const events: string[] = [];
const words: string[] = [];
const record = (event: Event) => {
  events.push(event.type);
  el("events").textContent = events.join(" ");
};
const show = (word: string) => {
  words.push(word);
  el("result").textContent = words.join(" ");
};
el("menu").addEventListener("pointerenter", (event) => {
  record(event);
  el("extra").hidden = false;
  show("open");
});
el("menu").addEventListener("pointerleave", (event) => {
  record(event);
  el("extra").hidden = true;
  show("close");
});
const handle = el("handle");
handle.addEventListener("pointerdown", (event) => {
  record(event);
  handle.setPointerCapture(event.pointerId);
  if (handle.hasPointerCapture(event.pointerId)) show("grab");
});
handle.addEventListener("gotpointercapture", record);
handle.addEventListener("pointerup", (event) => {
  record(event);
  if (handle.hasPointerCapture(event.pointerId)) show("release");
});
handle.addEventListener("pointercancel", (event) => {
  record(event);
  show("cancel");
});
handle.addEventListener("lostpointercapture", record);
el("drag").addEventListener("dragstart", record);
el("drag").addEventListener("dragend", record);
el("drop").addEventListener("dragenter", record);
el("drop").addEventListener("dragover", (event) => {
  event.preventDefault();
  record(event);
});
el("drop").addEventListener("drop", (event) => {
  record(event);
  event.preventDefault();
  show("drop");
});
el("tap").addEventListener("touchstart", (event) => {
  event.preventDefault();
  record(event);
  if (event.touches.length === 1 && event.touches[0].clientX > 0) show("touch");
});
el("tap").addEventListener("touchend", record);
const list = el("scroll");
list.addEventListener("wheel", record);
list.addEventListener("scroll", (event) => {
  record(event);
  if (list.scrollTop >= 48) show("scroll");
});
const narrow = matchMedia("(max-width: 700px)");
window.addEventListener("resize", (event) => {
  if (window.innerWidth !== 640 || window.innerHeight !== 720 || !narrow.matches) return;
  record(event);
  show("resize");
  el("next").removeAttribute("disabled");
});
el("next").addEventListener("click", () => show("done"));
el("remove").addEventListener("pointerdown", () => el("remove").remove());
