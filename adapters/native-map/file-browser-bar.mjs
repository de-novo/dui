// The buttons that an application adds to the bar of the screen of files
// (`UIDocumentBrowserViewController`). Those at the end stand on the glass of the screen's own.

const withRole = (item, toolbarRole) => ({ ...item, arguments: { ...item.arguments, toolbarRole } });

export function fileBrowser({ trailing = [], ...slots }) {
  return { slots: { ...slots, ...(trailing.length ? { trailing: trailing.map((item) => withRole(item, "shared")) } : {}) } };
}
