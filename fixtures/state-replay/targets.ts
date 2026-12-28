// A compiled client with local tree scopes. All event evidence comes
// from the app, including what a listener outside the open root receives.
const main = document.querySelector("main")!;
main.innerHTML = `
  <button>Next</button>
  <button id="clone">Left</button>
  <button id="clone">Right</button>
  <div id="panel"><button id="slotted">Slot</button><button slot="other">Not assigned</button></div>
  <iframe id="child" title="Actions"></iframe>
  <iframe sandbox id="private" title="Isolated"></iframe>
  <button hidden>Hidden</button>
  <div inert><button id="idle">Idle</button></div>
  <fieldset disabled><button id="blocked">Disabled</button></fieldset>
  <button id="veiled">Invisible</button>
  <button id="through">Transparent</button>
  <div id="stack"><button id="under">Covered</button><div id="front"></div></div>
  <div id="clip"><button id="cut">Cropped</button></div>
  <button id="off">Outside</button>
  <output id="result">Ready</output>
  <output id="events"></output>`;
const result = document.getElementById("result")!;
const events = document.getElementById("events")!;
const hits: string[] = [];
const observed: string[] = [];
const eventTarget = (id: string) => {
  observed.push(id);
  events.textContent = observed.join(" ");
};
document.addEventListener(
  "click",
  (event) => {
    if (event.target instanceof Element) eventTarget(event.target.id || "anonymous");
  },
  true,
);
const wire = (element: Element, name: string) =>
  element.addEventListener("click", () => {
    hits.push(name);
    result.textContent = hits.join(" ");
  });
const first = main.querySelector("button")!;
wire(first, "first");
first.addEventListener("click", () => {
  const next = document.createElement("button");
  next.textContent = "Next";
  wire(next, "replacement");
  first.replaceWith(next);
});
const pair = main.querySelectorAll("#clone");
wire(pair[0], "left");
wire(pair[1], "right");
const panel = document.querySelector("#panel")!.attachShadow({ mode: "open" });
panel.innerHTML = "<button id='inside'>Shadow</button><slot></slot>";
wire(panel.querySelector("button")!, "shadow");
wire(document.getElementById("slotted")!, "slot");
const frame = document.querySelector<HTMLIFrameElement>("#child")!.contentDocument!;
const action = frame.createElement("button");
action.id = "inside";
action.textContent = "Child";
frame.body.appendChild(action);
frame.addEventListener("click", () => eventTarget(action.id), true);
wire(action, "frame");
const boundary = frame.body.appendChild(frame.createElement("div"));
const closed = boundary.attachShadow({ mode: "closed" });
const withheld = closed.appendChild(frame.createElement("button"));
withheld.id = "closed-content-marker";
export {};
