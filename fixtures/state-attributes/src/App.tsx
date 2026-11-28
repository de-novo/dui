export default function Page() {
  return (
    <section
      data-progress-state="busy"
      data-note={'Say "go" <now> & next'}
      data-model-node="reserved"
      data-dui-private="hidden"
      aria-busy="true"
      aria-label="Shipment status"
    >
      <h1>Dispatching</h1>
    </section>
  );
}
