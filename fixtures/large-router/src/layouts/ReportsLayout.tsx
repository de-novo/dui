import { NavLink, Outlet } from "react-router";

export function ReportsLayout() {
  return (
    <section className="flex flex-col gap-4">
      <nav className="flex gap-3 border-b border-slate-200 pb-2 text-sm">
        <NavLink to="/workspace/reports">Summary</NavLink>
        <NavLink to="/workspace/reports/analytics">Analytics</NavLink>
        <NavLink to="/workspace/reports/exports">Exports</NavLink>
        <NavLink to="/workspace/reports/scheduled">Scheduled</NavLink>
      </nav>
      <Outlet />
    </section>
  );
}
