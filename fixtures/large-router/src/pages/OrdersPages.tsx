import { Link } from "react-router";
import type { OrderRecord, OrderStatus } from "@/types";

const SAMPLE_ORDERS: OrderRecord[] = [
  { id: "ord-1001", status: "open", total: 140 },
  { id: "ord-1002", status: "completed", total: 260 },
];

function statusLabel(status: OrderStatus): string {
  return status.toUpperCase();
}

export function OrdersIndexPage() {
  return (
    <section className="fixture-panel p-6">
      <h1 className="text-xl font-semibold">Orders</h1>
      <div className="mt-3 flex gap-4 text-sm">
        <Link to="/workspace/orders/open">Open</Link>
        <Link to="/workspace/orders/completed">Completed</Link>
        <Link to="/workspace/orders/returns">Returns</Link>
        <Link to="/workspace/orders/ord-1001">Order detail</Link>
      </div>
      <ul className="mt-4 flex flex-col gap-2 text-sm">
        {SAMPLE_ORDERS.map((order) => (
          <li key={order.id}>
            {order.id} · {statusLabel(order.status)} · ${order.total}
          </li>
        ))}
      </ul>
    </section>
  );
}

export function OpenOrdersPage() {
  return (
    <section className="fixture-panel p-6">
      <h1 className="text-xl font-semibold">Open orders</h1>
    </section>
  );
}

export function CompletedOrdersPage() {
  return (
    <section className="fixture-panel p-6">
      <h1 className="text-xl font-semibold">Completed orders</h1>
    </section>
  );
}

export function ReturnsOrdersPage() {
  return (
    <section className="fixture-panel p-6">
      <h1 className="text-xl font-semibold">Order returns</h1>
    </section>
  );
}

export function OrderDetailPage() {
  return (
    <section className="fixture-panel p-6">
      <h1 className="text-xl font-semibold">Order detail</h1>
    </section>
  );
}
