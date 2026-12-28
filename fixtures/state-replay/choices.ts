// A developer client with native controls. Only Apply prints the event log.
// The form's live selection, including a mixed checkbox, precedes that markup.
const main = document.querySelector("main")!;
main.innerHTML = `
<form>
  <fieldset id="delivery">
    <legend>Delivery</legend>
    <label><input id="accept" type="checkbox">Accept delivery</label>
    <fieldset>
      <legend>Speed</legend>
      <label><input id="standard" name="delivery" type="radio" checked>Standard</label>
      <label><input id="express" name="delivery" type="radio">Express</label>
    </fieldset>
    <label>Plan<select id="plan">
      <option id="basic">Basic</option>
      <option id="plus" value="private-choice-marker">Plus</option>
      <optgroup disabled label="Closed"><option id="closed">Closed</option></optgroup>
      <option id="sold" disabled>Sold out</option>
    </select></label>
  </fieldset>
  <label>Tags<select id="tags" multiple size="4">
    <option id="red" selected>Red</option>
    <option id="green">Green</option>
    <option id="blue">Blue</option>
    <option id="unavailable" disabled>Unavailable</option>
  </select></label>
  <button type="button" id="apply">Apply</button>
  <fieldset disabled><input id="blocked" type="checkbox"></fieldset>
  <button type="button" id="remove">Remove option</button>
  <select id="ambiguous" aria-label="Ambiguous choices">
    <option id="duplicate">One</option>
    <option id="duplicate">Two</option>
    <option>Anonymous</option>
  </select>
  <output id="result">Ready</output>
  <output id="events"></output>
</form>`;
const accept = document.querySelector<HTMLInputElement>("#accept")!;
accept.indeterminate = true;
const events: string[] = [];
for (const type of ["click", "input", "change"]) {
  main.addEventListener(type, (event) => {
    const target = event.target;
    if (
      target instanceof HTMLInputElement ||
      (target instanceof HTMLSelectElement && type !== "click")
    ) {
      events.push(target.id + "." + event.type);
    }
  });
}
document.getElementById("remove")!.addEventListener("click", () => {
  document.getElementById("green")?.remove();
});
document.getElementById("apply")!.addEventListener("click", () => {
  // The delivery details are fixed once applied. Tags can still be edited.
  document.querySelector<HTMLFieldSetElement>("#delivery")!.disabled = true;
  const selected = [...main.querySelectorAll("input:checked,option:checked")].filter(
    (node) => node.id !== "duplicate",
  );
  document.getElementById("result")!.textContent = selected.map((node) => node.id).join(" ");
  document.getElementById("events")!.textContent = events.join(" ");
});
export {};
