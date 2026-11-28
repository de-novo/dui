// Input is the HTML serialized by the pinned product card renderer.
// Enable local image bytes only on cards containing a declared archive PNG.
export function archiveDocument(html, plan) {
  if (!plan.nodes.some(node => /^data:image\/png;base64,iVBORw0KGgo/.test(node.image?.src ?? ''))) return html;
  const policy = "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'";
  const expected = 'content="' + policy + '"';
  if (!html.includes(expected)) throw Error('Unrecognized archive card policy');
  return html.replace(expected, 'content="' + policy + '; img-src data:"');
}
