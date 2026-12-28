// A scheduling probe for the existing keyboard and choice cases. The
// document that loses focus can also disappear before its next frame.
document.querySelector("main")!.innerHTML = `
<label>Delivery <input id="delivery"></label>
<label>Revision <input id="revision" value="initial"></label>
<label>Attachment <input id="attachment" type="file"></label>
<label>Pickup
  <select id="pickup">
    <optgroup label="Place">
      <option id="shop" selected>Shop</option>
      <option id="counter">Counter</option>
    </optgroup>
  </select>
</label>
<button id="reserve">Reserve</button>
<output id="result">Ready</output>`;
const delivery = document.querySelector<HTMLInputElement>("#delivery")!;
const revision = document.querySelector<HTMLInputElement>("#revision")!;
const pickup = document.querySelector<HTMLSelectElement>("#pickup")!;
const result = document.querySelector<HTMLOutputElement>("#result")!;

document.querySelector("#reserve")!.addEventListener("click", () => {
  const frame = document.createElement("iframe");
  document.body.append(frame);
  const child = frame.contentDocument!.createElement("input");
  frame.contentDocument!.body.append(child);
  child.focus();
  child.disabled = true;
  frame.remove();

  const start = performance.now();
  const events: string[] = [];
  const sample = () => {
    events.push(`${document.activeElement?.id}@${performance.now() - start}`);
    result.textContent = events.join(" ");
  };
  pickup.selectedIndex = 1;
  revision.setAttribute("value", "saved");
  delivery.focus();
  delivery.disabled = true;
  sample();
  setTimeout(sample, 15);
  setTimeout(sample, 16);
});
