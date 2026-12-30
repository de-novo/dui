// The button and its container stay on the page. Only their boxes change.
const catalog = document.querySelector("main")!;
const button = document.createElement("button");
button.id = "load";
button.textContent = "Load";
const result = document.createElement("output");
result.id = "result";
result.textContent = "Catalog";
catalog.append(button, result);
button.addEventListener("click", async () => {
  catalog.className = "small";
  const response = await fetch("/items");
  result.textContent = response.ok ? "Ready" : "Failed";
});
