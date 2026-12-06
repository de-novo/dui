import { NavLink, Outlet } from "react-router";

const NAV_ITEMS = [
  { to: "/workspace", label: "Overview" },
  { to: "/workspace/activity", label: "Activity" },
  { to: "/workspace/notifications", label: "Notifications" },
  { to: "/workspace/catalog", label: "Catalog" },
  { to: "/workspace/orders", label: "Orders" },
  { to: "/workspace/billing", label: "Billing" },
  { to: "/workspace/reports", label: "Reports" },
  { to: "/workspace/settings", label: "Settings" },
  { to: "/workspace/admin", label: "Admin" },
];

export function WorkspaceLayout() {
  return (
    <div className="flex min-h-[calc(100vh-53px)]">
      <aside className="w-56 border-r border-slate-200 bg-white p-4">
        <nav className="flex flex-col gap-1 text-sm">
          {NAV_ITEMS.map((item) => (
            <NavLink key={item.to} to={item.to} className="rounded px-3 py-2 hover:bg-slate-100">
              {item.label}
            </NavLink>
          ))}
        </nav>
      </aside>
      <main className="page-frame flex-1">
        <Outlet />
      </main>
    </div>
  );
}
