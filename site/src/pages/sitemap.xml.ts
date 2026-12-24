import type { APIRoute } from "astro";

const PAGES = [
  "",
  "showcase.html",
  "examples.html",
  "architecture.html",
  "cli.html",
  "ko.html",
  "zh-CN.html",
  "demo/",
];

export const GET: APIRoute = ({ site }) => {
  const urls = PAGES.map((page) => `  <url><loc>${new URL(page, site)}</loc></url>`);
  const xml = `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${urls.join("\n")}
</urlset>
`;
  return new Response(xml, { headers: { "Content-Type": "application/xml" } });
};
