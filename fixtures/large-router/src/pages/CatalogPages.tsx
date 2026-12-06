import { Link } from "react-router";

export function CatalogIndexPage() {
  return (
    <section className="fixture-panel p-6">
      <h1 className="text-xl font-semibold">Catalog</h1>
      <div className="mt-3 flex gap-4 text-sm">
        <Link to="/workspace/catalog/categories">Categories</Link>
        <Link to="/workspace/catalog/tags">Tags</Link>
        <Link to="/workspace/catalog/archive">Archive</Link>
        <Link to="/workspace/catalog/item-101">Sample item</Link>
      </div>
    </section>
  );
}

export function CatalogCategoriesPage() {
  return (
    <section className="fixture-panel p-6">
      <h1 className="text-xl font-semibold">Catalog categories</h1>
    </section>
  );
}

export function CatalogTagsPage() {
  return (
    <section className="fixture-panel p-6">
      <h1 className="text-xl font-semibold">Catalog tags</h1>
    </section>
  );
}

export function CatalogArchivePage() {
  return (
    <section className="fixture-panel p-6">
      <h1 className="text-xl font-semibold">Archived catalog items</h1>
    </section>
  );
}

export function CatalogDetailPage() {
  return (
    <section className="fixture-panel p-6">
      <h1 className="text-xl font-semibold">Catalog item detail</h1>
    </section>
  );
}
