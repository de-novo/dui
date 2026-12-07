export const routes = [
  { path: "", redirectTo: "dashboard", pathMatch: "full" },
  {
    path: "",
    loadComponent: () => import("./layout/app-shell.component").then((m) => m.AppShellComponent),
    children: [
      {
        path: "dashboard",
        loadComponent: () => import("./dashboard.component").then((m) => m.DashboardComponent),
      },
      { path: "library", loadChildren: () => import("./library/routes").then((m) => m.routes) },
      { path: "legacy", redirectTo: "dashboard" },
    ],
  },
  {
    path: "**",
    loadComponent: () => import("./not-found.component").then((m) => m.NotFoundComponent),
  },
];
