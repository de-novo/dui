import { createRoot } from "react-dom/client";

async function fetchShelf(): Promise<Record<string, unknown>> {
  const response = await fetch("/api/shelf");
  return response.json();
}

async function loadShelf() {
  const data = await fetchShelf();
  createRoot(document.getElementById("app")!).render(
    <main aria-label="Shelf">{String(data.ok ?? "")}</main>,
  );
}
void loadShelf();
