import { Suspense, type ReactNode } from "react";
import type { SessionRole, SessionState } from "@/types/session";

const DEFAULT_SESSION: SessionState = {
  signedIn: true,
  role: "admin",
  tenantId: "tenant-default",
};

export function routeElement(element: ReactNode): ReactNode {
  return (
    <Suspense fallback={<div className="p-4 text-sm">Loading route...</div>}>{element}</Suspense>
  );
}

export function SessionGate({
  children,
  requiredRole = "member",
}: {
  children: ReactNode;
  requiredRole?: SessionRole;
}) {
  const session = DEFAULT_SESSION;
  if (!session.signedIn) {
    return (
      <section className="fixture-panel p-6">
        <h2 className="text-lg font-semibold">Sign in required</h2>
      </section>
    );
  }
  if (requiredRole === "admin" && session.role !== "admin") {
    return (
      <section className="fixture-panel p-6">
        <h2 className="text-lg font-semibold">Administrator access required</h2>
      </section>
    );
  }
  return <div data-tenant={session.tenantId}>{children}</div>;
}

export function AdminGate({ children }: { children: ReactNode }) {
  return <SessionGate requiredRole="admin">{children}</SessionGate>;
}
