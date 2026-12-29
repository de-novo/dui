import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";

function App() {
  const [title, setTitle] = useState("");
  const [banner, setBanner] = useState("");
  useEffect(() => {
    fetch("/api/shelf")
      .then((r) => r.json())
      .then((d: { title: string }) => setTitle(d.title));
    fetch("/api/banner")
      .then((r) => r.json())
      .then((d: { banner: string }) => setBanner(d.banner));
    fetch("/api/mutate", { method: "POST", body: "{}" }).catch(() => {});
  }, []);
  if (!title || !banner) return <div>Loading...</div>;
  return (
    <main data-testid="live-api-ready">
      <h1>{title}</h1>
      <p>{banner}</p>
    </main>
  );
}

createRoot(document.getElementById("app")!).render(<App />);
