import { createRoot } from "react-dom/client";

async function loadShelf() {
  const endpoint = ["/api", "shelf"].join("/");
  const response = await fetch(endpoint);
  const shelf = (await response.json()) as { books?: { id: string; title: string }[] };
  createRoot(document.getElementById("app")!).render(
    <main aria-label="Shelf">{String(shelf?.books?.length ?? 0)}</main>,
  );
}
void loadShelf();
