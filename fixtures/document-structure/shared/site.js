// Fills in the orders and writes down the document that this script found.
{
  const outline = (node) => {
    const facts = node.getAttributeNames().map((name) => `${name}=${node.getAttribute(name)}`);
    const inside = [...node.children].map(outline);
    return [node.localName, ...facts, ...(inside.length ? [`(${inside.join(", ")})`] : [])].join(" ");
  };
  const path = (address) => new URL(address, document.baseURI).pathname;
  const found = [
    `order: ${(window.order ?? []).join(", ")}`,
    `state: ${document.readyState}`,
    `folder: ${path(".")}`,
    `script: ${path(document.currentScript.src)}`,
    `tree: ${outline(document.documentElement)}`,
  ];
  const fill = () => {
    const main = document.querySelector("main") ?? document.body.appendChild(document.createElement("main"));
    const count = document.querySelector("#count") ?? main.appendChild(document.createElement("p"));
    count.textContent = "Three open orders of the shared folder";
    main.appendChild(document.createElement("pre")).textContent = found.join("\n");
  };
  if (document.body) fill();
  else addEventListener("load", fill);
}
