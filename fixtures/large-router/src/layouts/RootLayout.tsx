import { Link, Outlet } from "react-router";

export function RootLayout() {
  return (
    <div className="min-h-screen bg-canvas text-ink">
      <header className="flex items-center justify-between border-b border-slate-200 bg-white px-6 py-3">
        <span className="text-base font-semibold">Operations Console</span>
        <nav className="flex gap-4 text-sm">
          <Link to="/workspace">Workspace</Link>
          <Link to="/status">Status</Link>
          <Link to="/login">Sign in</Link>
        </nav>
      </header>
      <Outlet />
    </div>
  );
}
