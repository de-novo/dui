import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";

function App() {
  const [marker, setMarker] = useState("");
  const [banner, setBanner] = useState("");
  const [done, setDone] = useState(false);
  useEffect(() => {
    const shelfReq = fetch("/api/live-shelf")
      .then((r) => r.json())
      .then((d: { marker: string }) => setMarker(d.marker));
    const bannerReq = fetch("/api/banner")
      .then((r) => r.json())
      .then((d: { banner: string }) => setBanner(d.banner));
    const extraReqs = Promise.allSettled([
      fetch("/api/private").then((r) => r.json()),
      fetch("/api/redirect"),
      fetch("/api/no-content"),
      fetch("/api/mutate", { method: "POST", body: "{}" }),
    ]);
    Promise.all([shelfReq, bannerReq, extraReqs]).then(() => setDone(true));
  }, []);
  if (!done || !marker || !banner) return <div>Loading...</div>;
  return (
    <main data-testid="hash-evidence-ready">
      <h1>{marker}</h1>
      <p>{banner}</p>
    </main>
  );
}

createRoot(document.getElementById("app")!).render(<App />);
