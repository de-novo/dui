import { lazy } from "react";
const DiffView = lazy(() => import("./DiffView").then((m) => ({ default: m.DiffView })));
function Viewer() {
  const params = new URLSearchParams(location.search);
  const isDiff = params.get("view") === "diff";
  function showDiff() { history.pushState(null, "", "?view=diff"); }
  return <main>
    <a href="?view=model">Model</a>
    <button onClick={showDiff}>Diff</button>
    {isDiff && document.readyState === "complete" ? <DiffView /> : <p>Overview</p>}
  </main>;
}
if (new URLSearchParams(location.search).get("view") === "model") {
  const { ModelView } = await import("./ModelView");
  root.render(<ModelView />);
} else {
  root.render(<Viewer />);
}
