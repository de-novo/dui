import { Link } from "react-router";

export function BillingOverviewPage() {
  return (
    <section className="fixture-panel p-6">
      <h1 className="text-xl font-semibold">Billing overview</h1>
      <div className="mt-3 flex gap-4 text-sm">
        <Link to="/workspace/billing/invoices">Invoices</Link>
        <Link to="/workspace/billing/payment-methods">Payment methods</Link>
        <Link to="/workspace/billing/usage">Usage</Link>
      </div>
    </section>
  );
}

export function InvoicesPage() {
  return (
    <section className="fixture-panel p-6">
      <h1 className="text-xl font-semibold">Invoices</h1>
    </section>
  );
}

export function PaymentMethodsPage() {
  return (
    <section className="fixture-panel p-6">
      <h1 className="text-xl font-semibold">Payment methods</h1>
    </section>
  );
}

export function UsagePage() {
  return (
    <section className="fixture-panel p-6">
      <h1 className="text-xl font-semibold">Metered usage</h1>
    </section>
  );
}
