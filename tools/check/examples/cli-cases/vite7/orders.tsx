import { createFileRoute } from "@tanstack/react-router";
const VIEWS = { active: "active", archived: "archived" } as const;
function OrdersPage() {
  const href = (k: keyof typeof VIEWS) => `/orders/${VIEWS[k]}`;
  return href("active");
}
export const Route = createFileRoute("/orders/$")({ component: OrdersPage });
export const HomeRoute = createFileRoute("/dashboard")({ component: OrdersPage });
