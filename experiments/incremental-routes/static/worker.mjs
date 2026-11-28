// Appended to the pinned Astro adapter's parser, location and static-text helpers.
import { createInterface } from "node:readline";
const input = createInterface({ input: process.stdin, terminal: false });
for await (const line of input) {
  try {
    const { project, file, htmlFile, component, route, baseline } = JSON.parse(line);
    const text = readFileSync(join(project, file), "utf8");
    const current = { text, texts: templateStaticTexts(text), sha256: sha(join(project, file)) };
    const change = staticTextPatch(file, baseline, current, [route]);
    let html = readFileSync(join(project, htmlFile), "utf8");
    if (change) {
      if (!("before" in change) || !change.routes?.includes(route)) throw Error("unsupported edit");
      const candidate = [...new Set([change.before, escapeHtmlText(change.before)])].sort(
        (a, b) => countOccurrences(html, b) - countOccurrences(html, a),
      )[0];
      if (countOccurrences(html, candidate) !== 1)
        throw Error("ambiguous source/display correlation");
      html = replaceOnce(html, candidate, escapeHtmlText(change.after));
    }
    const links = [];
    const children = convertChildren(
      visibleBodyChildren(parseHtml(html)),
      component,
      htmlFile,
      html,
      links,
      component + "@0",
    );
    process.stdout.write(JSON.stringify({ children, links, hash: current.sha256 }) + "\n");
  } catch (e) {
    process.stdout.write(JSON.stringify({ error: String(e) }) + "\n");
  }
}
