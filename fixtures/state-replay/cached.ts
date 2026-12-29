// The focus handler never asks for a rectangle. The button does.
const query = document.querySelector<HTMLInputElement>("#query");
const submit = document.querySelector("#submit");
const result = document.querySelector("#result");
if (!query || !submit || !result) throw new Error("Missing controls");
query.addEventListener("focus", () => {
  result.textContent = "Focused";
});
submit.addEventListener("click", () => {
  if (!query.value) {
    result.textContent = String(submit.getBoundingClientRect().height);
    return;
  }
  result.classList.add("expanded");
  const height = result.getBoundingClientRect().height;
  if (height === 57) throw new Error("Read the box from before the click");
  result.textContent = String(height);
});
