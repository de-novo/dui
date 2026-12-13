import { notFound } from "next/navigation";
import en from "../../../../messages/en.json";
import ko from "../../../../messages/ko.json";

const products = [
  { locale: "en", id: "tea", price: 18000, copy: en },
  { locale: "ko", id: "rice", price: 9000, copy: ko },
];

export const dynamicParams = false;

export function generateStaticParams() {
  return products.map(({ locale, id }) => ({ locale, id }));
}

export default async function Product({
  params,
}: {
  params: Promise<{ locale: string; id: string }>;
}) {
  const { locale, id } = await params;
  const index = products.findIndex((item) => item.locale === locale && item.id === id);
  if (index < 0) notFound();
  const { copy, price } = products[index];
  const next = products[(index + 1) % products.length];

  return (
    <main>
      <header>
        <strong lang="en" translate="no">
          Fieldnotes
        </strong>
        <span>{`${locale.toUpperCase()} / 0${index + 1}`}</span>
      </header>
      <article>
        <figure>
          <img src={`/${id}.svg`} width="360" height="360" alt="" fetchPriority="high" />
        </figure>
        <section>
          <p className="origin">{copy.origin}</p>
          <h1>{copy.name}</h1>
          <p>{copy.description}</p>
          <div className="details">
            <span>{copy.weight}</span>
            <span>
              {new Intl.NumberFormat(locale, { style: "currency", currency: "KRW" }).format(price)}
            </span>
          </div>
          <a href={`/${next.locale}/products/${next.id}`} hrefLang={next.locale}>
            {copy.next} · <span lang={next.locale}>{next.copy.name}</span> →
          </a>
        </section>
      </article>
    </main>
  );
}
