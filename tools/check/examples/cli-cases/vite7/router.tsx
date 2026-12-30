import { createBrowserRouter, Navigate, Route, Routes } from "react-router";
import { reportRoutes } from "./reports";
const nestedRoutes = [
  { path: "/old-home", element: <Navigate to="/" replace /> },
  { path: "/billing", children: [{ path: "invoices" }, { path: "plans" }] },
  { path: "/reports", children: reportRoutes },
  {
    path: "/",
    children: [
      { index: true },
      { path: "login" },
      { path: "account", element: <Navigate to="../login" replace /> },
      {
        path: "items",
        children: [
          { index: true },
          { path: ":id" },
          { path: ":missingParam" },
        ],
      },
    ],
  },
];
export const router = createBrowserRouter(nestedRoutes);
export function AppRoutes() {
  return (
    <Routes>
      <Route path="/legacy-settings" element={<Navigate to="profile" />} />
      <Route path="/settings">
        <Route index />
        <Route path="profile" />
        <Route path={"members/:id"} />
      </Route>
    </Routes>
  );
}
export const named = {
  router: createBrowserRouter([{ path: "/property" }]),
};
export const inAttribute = <Shell routes={<Route path="/attribute" />} />;
