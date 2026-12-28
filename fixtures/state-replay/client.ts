// The client under test. Only the application knows whether the first click armed the search.
const query = document.createElement("input");
query.id = "query";
const submit = document.createElement("button");
submit.id = "submit";
submit.textContent = "Search";
submit.disabled = true;
const result = document.createElement("p");
result.id = "result";
result.setAttribute("role", "status");
result.textContent = "Ready";
const retry = document.createElement("button");
retry.id = "retry";
retry.textContent = "Retry";
retry.disabled = true;
const main = document.querySelector("main");
if (!main) throw new Error("Missing search form");
main.append(query, submit, retry, result);

let armed = false;
query.addEventListener("input", () => {
  submit.disabled = !query.value;
});

async function load(path: string) {
  retry.disabled = true;
  result.textContent = "Loading";
  try {
    const response = await fetch(path);
    if (!response.ok) throw new Error("Unavailable");
    const items: string[] = await response.json();
    result.textContent = items.length ? items.join(", ") : "Empty";
  } catch {
    result.textContent = "Failed";
    retry.disabled = false;
  }
}

submit.addEventListener("click", () => {
  if (!armed) {
    armed = true;
    return;
  }
  if (sessionStorage.getItem("sample") !== "demo") {
    result.textContent = "Guest";
    return;
  }
  void load("/items");
});
retry.addEventListener("click", () => void load("/retry"));
