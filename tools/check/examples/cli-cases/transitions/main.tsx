import { useState, useEffect } from "react";
import { createRoot } from "react-dom/client";

function App() {
  const [, setTick] = useState(0);
  useEffect(() => {
    const onPop = () => setTick((n) => n + 1);
    window.addEventListener("popstate", onPop);
    return () => window.removeEventListener("popstate", onPop);
  }, []);
  const path = window.location.pathname || "/order";
  const go = (next: string) => {
    window.history.pushState({}, "", next);
    setTick((n) => n + 1);
  };
  if (path === "/confirm") {
    return (
      <main data-testid="confirm-screen">
        <h1>Confirm cancellation</h1>
        <button type="button" data-testid="confirm-cancel" onClick={() => go("/cancelled")}>
          Confirm cancel
        </button>
      </main>
    );
  }
  if (path === "/cancelled") {
    return (
      <main data-testid="cancelled-screen">
        <h1>Order cancelled</h1>
      </main>
    );
  }
  if (path === "/help") {
    return (
      <main data-testid="help-screen">
        <h1>Help</h1>
      </main>
    );
  }
  return (
    <main data-testid="order-screen">
      <h1>Order details</h1>
      <button type="button" data-testid="cancel-order" onClick={() => go("/confirm")}>
        Cancel order
      </button>
      <button type="button" data-testid="noop-help" onClick={() => {}}>
        Broken help
      </button>
    </main>
  );
}
createRoot(document.getElementById("app")!).render(<App />);
