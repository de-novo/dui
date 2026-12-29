import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";

function App() {
  const [parts, setParts] = useState<string[]>([]);
  const [cookie, setCookie] = useState("");
  useEffect(() => {
    const auth = { headers: { Authorization: "Bearer page-token" } };
    Promise.all(
      ["a", "b", "c"].map((p) => fetch("/api/slow/" + p, auth).then((r) => r.json())),
    ).then((all: { part: string }[]) => setParts(all.map((x) => x.part)));
    fetch("/api/session")
      .then(() => fetch("/api/whoami"))
      .then((r) => r.json())
      .then((d: { cookie: string }) => setCookie(d.cookie || "none"));
    fetch("/api/hang").catch(() => {});
  }, []);
  if (parts.length < 3 || !cookie) return <div>Loading...</div>;
  return (
    <main data-testid="live-api-ready">
      <h1>{parts.join(",")}</h1>
      <p>{cookie}</p>
    </main>
  );
}

createRoot(document.getElementById("app")!).render(<App />);
