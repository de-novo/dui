// A compiled client with application-level permissions. All session and
// response values in this fixture are artificial.
const catalog = document.querySelector("main")!;
function draw(label: string, action?: string, activate?: () => void) {
  catalog.replaceChildren();
  const result = document.createElement("output");
  result.id = "result";
  result.textContent = label;
  catalog.append(result);
  if (action && activate) {
    const button = document.createElement("button");
    button.id = action;
    button.textContent = action;
    button.addEventListener("click", activate);
    catalog.append(button);
  }
}
async function load(retry = false) {
  const reader = sessionStorage.getItem("reader");
  const scope = localStorage.getItem("scope");
  const accepted = document.cookie.split("; ").includes("terms=sample");
  if (!reader) {
    draw("Guest", "join", () => draw("Join"));
    return;
  }
  if (!accepted) {
    draw("Consent", "accept", () => draw("Terms"));
    return;
  }
  draw("Loading");
  try {
    const response = await fetch(retry ? "/retry" : "/items");
    if (response.status === 403) {
      draw("Denied", "request", () => draw("Requested"));
      return;
    }
    if (!response.ok) throw new Error("unavailable");
    const items: unknown = await response.json();
    if (!Array.isArray(items)) throw new Error("invalid response");
    if (items.length === 0) draw("Empty", "refresh", () => load());
    else if (scope === "write") draw("Editor", "edit", () => draw("Editing"));
    else draw("Ready", "open", () => draw("Opened"));
  } catch {
    draw("Failed", "retry", () => load(true));
  }
}
draw("Catalog", "load", () => load());
