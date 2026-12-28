// The client checks validation and submission through its own form handlers.
// The recorder writes only event names and control identifiers.
const main = document.querySelector("main")!;
main.innerHTML = `
<form id="delivery">
  <label>Name<input id="name" required></label>
  <input id="skip" disabled>
  <button id="go">Apply</button>
  <button id="cancel" type="button">Cancel activation</button>
  <button id="send">Confirm</button>
  <output id="result">Ready</output>
  <output id="events"></output>
</form>
<form id="draft">
  <label>Draft<input id="title"></label>
  <button id="publish" disabled>Publish</button>
  <button id="save">Save</button>
</form>
<form id="feedback">
  <label>Feedback<input id="comment" required></label>
  <button id="post">Post</button>
</form>`;
const form = document.querySelector("form")!;
const events: string[] = [];
const results: string[] = [];
function report(text: string) {
  results.push(text);
  document.getElementById("result")!.textContent = results.join(" ");
}
for (const type of [
  "keydown",
  "keypress",
  "keyup",
  "focus",
  "blur",
  "invalid",
  "submit",
  "click",
]) {
  form.addEventListener(
    type,
    (event) => {
      const target = event.target;
      if (!(target instanceof HTMLElement)) return;
      let label = target.id + "." + type;
      if (event instanceof KeyboardEvent) {
        if (event.ctrlKey) label += "+Ctrl";
        if (event.shiftKey) label += "+Shift";
        label += "." + event.code;
      }
      if (event instanceof SubmitEvent) label += "." + event.submitter?.id;
      events.push(label);
      document.getElementById("events")!.textContent = events.join(" ");
    },
    true,
  );
}
form.addEventListener("keydown", (event) => {
  if (event.ctrlKey && event.key === "k") {
    event.preventDefault();
    report("shortcut");
  }
  if (event.target === document.getElementById("cancel") && event.key === " ") {
    event.preventDefault();
    report("cancelled");
  }
});
form.addEventListener(
  "invalid",
  (event) => {
    event.preventDefault();
    report("invalid");
  },
  true,
);
form.addEventListener("submit", (event) => {
  event.preventDefault();
  report(event.submitter?.id ?? "implicit");
});
export {};
