import { lazy } from "react";
import { createBrowserRouter, Navigate } from "react-router";
import { routeElement } from "./helpers";
import { Shell } from "./pages/Shell";
import { Home } from "./pages/Home";
import { Orders } from "./pages/index";
import { Guarded } from "./pages/Guarded";
import { SessionGate } from "./pages/SessionGate";
import { LazyChild } from "./pages/LazyChild";
const LazyReports = lazy(() => import("./pages/Reports"));
export const router = createBrowserRouter([
  {
    path: "/",
    element: <Shell />,
    children: [
      { index: true, element: <Home /> },
      { path: "orders", element: routeElement(<Orders />) },
      {
        path: "guarded",
        element: (
          <SessionGate>
            <Guarded />
          </SessionGate>
        ),
      },
      { path: "direct-component", Component: Orders },
      {
        path: "broken-lazy",
        lazy: async () => {
          throw new Error("missing lazy chunk");
        },
      },
      {
        path: "lazy",
        lazy: async () => ({ Component: (await import("./pages/LazyPanel")).LazyPanel }),
        children: [{ path: "panel", element: <LazyChild /> }],
      },
      { path: "react-lazy", element: <LazyReports /> },
      { path: "old-orders", element: <Navigate to="/orders" replace /> },
    ],
  },
]);
