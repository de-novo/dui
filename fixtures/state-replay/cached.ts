// The focus handler never asks for a rectangle. The button does.
const query = document.querySelector("#query");
const submit = document.querySelector("#submit");
const result = document.querySelector("#result");
if (!query || !submit || !result) throw new Error("Missing controls");
query.addEventListener("focus", () => {
  result.textContent = "Focused";
});
submit.addEventListener("click", () => {
  result.textContent = String(submit.getBoundingClientRect().height);
});
