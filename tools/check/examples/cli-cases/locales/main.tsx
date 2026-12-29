import { createRoot } from "react-dom/client";
import en from "./locales/en.json";
import de from "./locales/de.json";
import ar from "./locales/ar.json";

const catalogs: Record<string, Record<string, string>> = { en, de, ar };
const active = (navigator.language || "en").split("-")[0];
const msgs = catalogs[active] ?? en;

function Settings() {
  return (
    <main data-testid="settings-screen" style={{ fontFamily: "sans-serif", padding: "16px" }}>
      <h1>{msgs.title}</h1>
      <p data-testid="subtitle">{msgs.subtitle ?? "missing"}</p>
      <button
        type="button"
        data-testid="save-action"
        style={{ width: "100px", overflow: "hidden", whiteSpace: "nowrap", display: "block" }}
      >
        {msgs.action}
      </button>
    </main>
  );
}
createRoot(document.getElementById("app")!).render(<Settings />);
