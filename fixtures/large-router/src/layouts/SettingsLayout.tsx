import { NavLink, Outlet } from "react-router";

export function SettingsLayout() {
  return (
    <section className="flex flex-col gap-4">
      <nav className="flex flex-wrap gap-3 border-b border-slate-200 pb-2 text-sm">
        <NavLink to="/workspace/settings/profile">Profile</NavLink>
        <NavLink to="/workspace/settings/security">Security</NavLink>
        <NavLink to="/workspace/settings/team">Team</NavLink>
        <NavLink to="/workspace/settings/api-keys">API keys</NavLink>
        <NavLink to="/workspace/settings/webhooks">Webhooks</NavLink>
        <NavLink to="/workspace/settings/integrations">Integrations</NavLink>
      </nav>
      <Outlet />
    </section>
  );
}
