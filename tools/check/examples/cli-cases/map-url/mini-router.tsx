import type { ReactNode } from "react";
type Route = { path: string; element: ReactNode };
export function createBrowserRouter(routes: Route[]) {
  return routes;
}
export function RouterProvider({ router }: { router: Route[] }) {
  return <>{router.find((r) => r.path === location.pathname)?.element ?? <h1>Not found</h1>}</>;
}
