import { createRoot } from "react-dom/client";
import { createBrowserRouter, RouterProvider } from "react-router";
const config = (window as { __CONFIG?: { title: string } }).__CONFIG;
if (!config) throw new Error("Invalid public runtime configuration");
const router = createBrowserRouter([
  {
    path: "/",
    element: (
      <main>
        <h1>{config.title} home</h1>
        <a href="/orders">Orders</a>
      </main>
    ),
  },
  {
    path: "/orders",
    element: (
      <main>
        <h1>{config.title} orders</h1>
        <a href="/">Home</a>
      </main>
    ),
  },
  {
    path: "/settings/billing",
    element: (
      <main>
        <h1>{config.title} billing</h1>
      </main>
    ),
  },
]);
createRoot(document.getElementById("root")!).render(<RouterProvider router={router} />);
