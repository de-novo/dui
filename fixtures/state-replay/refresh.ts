// Only opening the details reads the lazy module.
const detailsButton = document.createElement("button");
detailsButton.id = "submit";
detailsButton.textContent = "Details";
const summaryButton = document.createElement("button");
summaryButton.id = "retry";
summaryButton.textContent = "Summary";
const result = document.createElement("p");
result.setAttribute("role", "status");
result.id = "result";
result.textContent = "Ready";
document.querySelector("main")!.append(detailsButton, summaryButton, result);
detailsButton.addEventListener("click", async () => {
  const details = await import("./details.js");
  result.textContent = details.label;
});
summaryButton.addEventListener("click", () => {
  result.textContent = "Summary";
});
export {};
