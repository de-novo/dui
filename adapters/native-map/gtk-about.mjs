// The pages of GTK's about dialog. The header names them once there is more than the first; the
// words are those that GTK writes in English.
//
// https://docs.gtk.org/gtk4/class.AboutDialog.html, https://docs.gtk.org/gtk4/enum.License.html;
// which page shows what was read in the reference host (scripts/platforms/gtk-host, cases
// `about-dialog-*`).
const isText = (value) => typeof value === "string";
const isList = (value) => Array.isArray(value) && value.length > 0 && value.every(isText);

/** The names above the people, in the order of the page. */
const CREDITS = [
  ["authors", "Created by"],
  ["documenters", "Documented by"],
  ["translator-credits", "Translated by"],
  ["artists", "Design by"],
];
/** The names of the pages after the first, with the property that fills each of the last two. */
const PAGES = { credits: "Credits", license: "License", system: "System" };
const TEXTS = { license: "license", system: "system-information" };

/** A person with an address in angle brackets or a web address is a link that shows the name. */
function person(line) {
  const [, name, address] = /^(.*?)\s*<([^<>]+)>\s*$/.exec(line) ?? [];
  if (address) return { name: name || address, link: true };
  const [, before, page] = /^(.*?)\s*(https?:\/\/\S+)\s*$/.exec(line) ?? [];
  return page ? { name: before || page, link: true } : { name: line, link: false };
}

/** The groups of the credits: each a name for the work, and those who did it. */
function credits(given) {
  const groups = [];
  for (const [property, words] of CREDITS) {
    const value = given[property];
    if (value === undefined || value === null) continue;
    const people = isText(value) ? value.split("\n") : value;
    if (!isList(people)) return;
    groups.push([words, people.map(person)]);
  }
  return groups;
}

function creditRow([words, people]) {
  const linked = people.flatMap(({ link }, at) => (link ? [at] : []));
  const links = linked.map((at, index) => [index ? `link-${index + 1}` : "link", at]);
  return {
    control: { kind: "about-credit", numbers: Object.fromEntries(links) },
    slots: { role: [words], names: people.map(({ name }) => name) },
    content: [],
  };
}

const tab = (label, selected) => ({
  control: { kind: "segment", ...(selected ? { state: ["selected"] } : {}) },
  slots: { label: [label] },
  content: [],
});

export const gtkAboutActions = {
  /** Puts the pages of the dialog into the header, and what the one named by `aboutPages` holds
   * into the dialog. It runs once, for the first property that fills a page. */
  aboutPages(found, _value, { rule, given }) {
    if (found.slots.pages) return;
    const groups = credits(given);
    if (!groups) return false;
    const texts = Object.entries(TEXTS).filter(
      ([, property]) => isText(given[property]) && given[property] !== "",
    );
    if (groups.length + texts.length === 0) return false;
    const names = [...(groups.length ? ["credits"] : []), ...texts.map(([name]) => name)];
    const shown = given[rule.aboutPages];
    if (shown !== undefined && shown !== "about" && !names.includes(shown)) return false;
    const chosen = names.includes(shown) ? shown : "about";
    found.slots.pages = [
      {
        control: { kind: "segmented-control" },
        content: [
          tab("About", chosen === "about"),
          ...names.map((name) => tab(PAGES[name], name === chosen)),
        ],
      },
    ];
    if (chosen === "about") return;
    found.numbers.page = 1;
    if (chosen === "credits") found.slots.credits = groups.map(creditRow);
    else found.slots.document = [given[TEXTS[chosen]]];
  },
  /** The name of a license that GTK knows; a sentence around it links to its text. */
  license(found, value, { rule }) {
    const name =
      rule.license[
        String(value)
          .replace(/^GTK_LICENSE_/, "")
          .toLowerCase()
          .replaceAll("_", "-")
      ];
    if (name === undefined) return false;
    // A license of the app's own has a page, and an unknown one shows nothing.
    if (name) found.slots.license = [name];
  },
};
