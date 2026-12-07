export const routes = [
  { path: "", redirectTo: "list" },
  { path: "list", loadComponent: () => import("./list.component").then((m) => m.ListComponent) },
  { path: ":id", loadComponent: () => import("./detail.component").then((m) => m.DetailComponent) },
];
