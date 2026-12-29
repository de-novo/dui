import { useEffect } from "react";
import { createRoot } from "react-dom/client";

function App() {
  const params = new URLSearchParams(window.location.search);
  const tab = params.get("tab");
  const compact = params.has("compact");
  useEffect(() => {
    if (!window.location.search.includes("view=")) {
      const next = new URLSearchParams(window.location.search);
      next.set("view", "default");
      window.history.replaceState({}, '', `${window.location.pathname}?${next.toString()}`);
    }
  }, []);
  return (
    <main data-testid="query-screen" style={{ padding: compact ? 8 : 32, fontFamily: "system-ui" }}>
      <h1>{tab === "details" ? "Details panel" : tab === "billing" ? "Billing panel" : "Overview panel"}</h1>
      <p>{compact ? "Compact mode enabled" : "Standard layout"}</p>
    </main>
  );
}

createRoot(document.getElementById("app")!).render(<App />);
