import { labels } from "./labels";

export default function Page() {
  return (
    <section>
      <h1>{labels["shelf.closed"]()}</h1>
      <button type="button">{labels["shelf.retry"]()}</button>
    </section>
  );
}
