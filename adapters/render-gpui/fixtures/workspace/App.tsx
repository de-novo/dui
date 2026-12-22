import { useState } from "react";
import { Link, Route, Routes } from "react-router-dom";

function Overview() {
  return (
    <main
      style={{
        background: "#f8fafc",
        padding: 24,
        display: "flex",
        flexDirection: "column",
        gap: 16,
      }}
    >
      <header
        style={{
          background: "#0f172a",
          color: "#f8fafc",
          padding: 16,
          borderRadius: 10,
          display: "flex",
          justifyContent: "space-between",
          alignItems: "center",
        }}
      >
        <strong style={{ fontSize: 18 }}>Fulfillment · 서울</strong>
        <Link to="/orders" style={{ color: "#fb923c", fontSize: 14 }}>
          Orders
        </Link>
      </header>
      <h1 style={{ fontSize: 28, color: "#0f172a", margin: 0 }}>Operations overview</h1>
      <section
        style={{
          background: "#ffffff",
          borderRadius: 12,
          padding: 16,
          border: "1px solid #e2e8f0",
          display: "flex",
          flexDirection: "column",
          gap: 8,
        }}
      >
        <h2 style={{ fontSize: 16, color: "#334155", margin: 0 }}>Today</h2>
        <p style={{ fontSize: 32, fontWeight: 700, color: "#0f172a", margin: 0 }}>128</p>
        <p style={{ fontSize: 13, color: "#64748b", margin: 0 }}>
          Packages cleared for afternoon pickup
        </p>
      </section>
      <nav style={{ display: "flex", gap: 12 }}>
        <Link to="/orders" style={{ color: "#0f172a", fontSize: 14 }}>
          View orders
        </Link>
        <Link to="/settings" style={{ color: "#475569", fontSize: 14 }}>
          Settings
        </Link>
      </nav>
    </main>
  );
}

function Orders() {
  const [status, setStatus] = useState<"ready" | "empty" | "error">(() => {
    const saved = sessionStorage.getItem("orders.status");
    return saved === "empty" || saved === "error" ? saved : "ready";
  });
  const [showFilter, setShowFilter] = useState<boolean>(
    () => sessionStorage.getItem("orders.filter") === "open",
  );

  return (
    <main
      style={{
        background: "#f8fafc",
        padding: 24,
        display: "flex",
        flexDirection: "column",
        gap: 16,
      }}
    >
      <header
        style={{
          display: "flex",
          justifyContent: "space-between",
          alignItems: "center",
          gap: 8,
        }}
      >
        <h1 style={{ fontSize: 24, color: "#0f172a", margin: 0 }}>Orders · 주문</h1>
        <Link to="/overview" style={{ color: "#475569", fontSize: 14 }}>
          Overview
        </Link>
      </header>
      <div style={{ display: "flex", gap: 8 }}>
        <button
          type="button"
          onClick={() => setStatus("ready")}
          style={{
            background: "#0f172a",
            color: "#ffffff",
            padding: 8,
            borderRadius: 6,
            fontSize: 13,
          }}
        >
          Ready
        </button>
        <button
          type="button"
          onClick={() => setStatus("empty")}
          style={{
            background: "#e2e8f0",
            color: "#0f172a",
            padding: 8,
            borderRadius: 6,
            fontSize: 13,
          }}
        >
          Empty
        </button>
        <button
          type="button"
          onClick={() => setStatus("error")}
          style={{
            background: "#fee2e2",
            color: "#991b1b",
            padding: 8,
            borderRadius: 6,
            fontSize: 13,
          }}
        >
          Error
        </button>
        <button
          type="button"
          onClick={() => setShowFilter(!showFilter)}
          style={{
            background: "#ffedd5",
            color: "#9a3412",
            padding: 8,
            borderRadius: 6,
            fontSize: 13,
          }}
        >
          Filter
        </button>
      </div>
      <p style={{ fontSize: 13, color: "#475569", margin: 0 }}>{status}</p>
      {status === "ready" && (
        <section
          style={{
            background: "#ffffff",
            borderRadius: 12,
            padding: 16,
            border: "1px solid #e2e8f0",
            display: "flex",
            flexDirection: "column",
            gap: 8,
          }}
        >
          <h2 style={{ fontSize: 18, color: "#0f172a", margin: 0 }}>Active shipments</h2>
          <p style={{ fontSize: 14, color: "#334155", margin: 0 }}>
            12 orders ready for Bay 2 dispatch
          </p>
          <Link to="/orders/detail" style={{ color: "#ea580c", fontSize: 14 }}>
            Inspect #SO-4021
          </Link>
        </section>
      )}
      {status === "empty" && (
        <section
          style={{
            background: "#fffbeb",
            borderRadius: 12,
            padding: 16,
            border: "1px solid #fde68a",
            display: "flex",
            flexDirection: "column",
            gap: 8,
          }}
        >
          <h2 style={{ fontSize: 18, color: "#92400e", margin: 0 }}>No orders queued</h2>
          <p style={{ fontSize: 14, color: "#78350f", margin: 0 }}>
            All scheduled pickups have been handed off.
          </p>
        </section>
      )}
      {status === "error" && (
        <section
          style={{
            background: "#fef2f2",
            borderRadius: 12,
            padding: 16,
            border: "1px solid #fecaca",
            display: "flex",
            flexDirection: "column",
            gap: 8,
          }}
        >
          <h2 style={{ fontSize: 18, color: "#991b1b", margin: 0 }}>Warehouse sync paused</h2>
          <p style={{ fontSize: 14, color: "#7f1d1d", margin: 0 }}>
            Unable to read carrier queue. Retry in a moment.
          </p>
        </section>
      )}
      {showFilter && (
        <aside
          style={{
            background: "#eff6ff",
            borderRadius: 10,
            padding: 12,
            border: "1px solid #bfdbfe",
            display: "flex",
            flexDirection: "column",
            gap: 4,
          }}
        >
          <strong style={{ fontSize: 14, color: "#1e3a8a" }}>Region filter active</strong>
          <p style={{ fontSize: 13, color: "#1d4ed8", margin: 0 }}>
            Hub: 서울 물류센터 · Priority express
          </p>
        </aside>
      )}
    </main>
  );
}

function OrderDetail() {
  return (
    <main
      style={{
        background: "#ffffff",
        padding: 24,
        display: "flex",
        flexDirection: "column",
        gap: 14,
      }}
    >
      <Link to="/orders" style={{ color: "#475569", fontSize: 13 }}>
        Back to orders
      </Link>
      <h1 style={{ fontSize: 24, color: "#0f172a", margin: 0 }}>Shipment #SO-4021</h1>
      <div
        style={{
          background: "#f8fafc",
          borderRadius: 10,
          padding: 16,
          display: "flex",
          flexDirection: "column",
          gap: 6,
        }}
      >
        <p style={{ fontSize: 14, color: "#0f172a", margin: 0 }}>Destination: 서울 강남구</p>
        <p style={{ fontSize: 14, color: "#334155", margin: 0 }}>Cartons: 6 · Bay 02</p>
        <p style={{ fontSize: 13, color: "#16a34a", margin: 0 }}>Verified manifest</p>
      </div>
    </main>
  );
}

function Settings() {
  const [density, setDensity] = useState<"comfortable" | "compact">(() =>
    sessionStorage.getItem("settings.density") === "compact" ? "compact" : "comfortable",
  );

  return (
    <main
      style={{
        background: "#f8fafc",
        padding: 24,
        display: "flex",
        flexDirection: "column",
        gap: 14,
      }}
    >
      <header style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
        <h1 style={{ fontSize: 24, color: "#0f172a", margin: 0 }}>Settings</h1>
        <Link to="/overview" style={{ color: "#475569", fontSize: 14 }}>
          Overview
        </Link>
      </header>
      <div style={{ display: "flex", gap: 8 }}>
        <button
          type="button"
          onClick={() => setDensity("comfortable")}
          style={{
            background: "#0f172a",
            color: "#ffffff",
            padding: 8,
            borderRadius: 6,
            fontSize: 13,
          }}
        >
          Comfortable
        </button>
        <button
          type="button"
          onClick={() => setDensity("compact")}
          style={{
            background: "#e2e8f0",
            color: "#0f172a",
            padding: 8,
            borderRadius: 6,
            fontSize: 13,
          }}
        >
          Compact
        </button>
      </div>
      <p style={{ fontSize: 14, color: "#334155", margin: 0 }}>{density}</p>
      {density === "comfortable" && (
        <section
          style={{
            background: "#ffffff",
            padding: 16,
            borderRadius: 10,
            border: "1px solid #e2e8f0",
          }}
        >
          <p style={{ fontSize: 14, color: "#0f172a", margin: 0 }}>
            Standard row height (48px) with full labels
          </p>
        </section>
      )}
      {density === "compact" && (
        <section
          style={{
            background: "#f1f5f9",
            padding: 10,
            borderRadius: 8,
            border: "1px solid #cbd5e1",
          }}
        >
          <p style={{ fontSize: 13, color: "#0f172a", margin: 0 }}>
            Dense table rows (32px) for high-volume dispatch
          </p>
        </section>
      )}
    </main>
  );
}

export function App() {
  return (
    <Routes>
      <Route path="/overview" element={<Overview />} />
      <Route path="/orders" element={<Orders />} />
      <Route path="/orders/detail" element={<OrderDetail />} />
      <Route path="/settings" element={<Settings />} />
    </Routes>
  );
}
