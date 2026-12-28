// A router owns the product link. The details link uses native fragment
// navigation. Several distinct entries intentionally show the same controls.
document.querySelector("main")!.innerHTML = `
  <a id="products" href="/products">Products</a>
  <button id="sort">Sort</button>
  <button id="rename">Rename filter</button>
  <button id="duplicate">Save this view</button>
  <a id="details" href="#section">Details</a>
  <button id="cart">Cart</button>
  <a id="outside" href="https://other.invalid/checkout">Checkout</a>
  <a id="gone" href="/not-built.html">Missing</a>
  <output id="result">Catalog</output>
`;
if (sessionStorage.getItem("resume") === "orders") {
  history.replaceState(null, "", "/orders");
}
const result = document.querySelector<HTMLOutputElement>("#result")!;
const state = () => ({ selection: "private-history-marker" });
function show() {
  const text = location.pathname === "/cart" ? "Cart" : location.hash ? "Details" : "Catalog";
  if (result.textContent !== text) result.textContent = text;
}
window.addEventListener("popstate", show);
window.addEventListener("hashchange", show);
document.querySelector("#products")!.addEventListener("click", (event) => {
  event.preventDefault();
  history.pushState(state(), "", "/products");
  show();
});
document.querySelector("#sort")!.addEventListener("click", () => {
  history.pushState(state(), "", "?sort=private-query-marker");
});
document.querySelector("#rename")!.addEventListener("click", () => {
  history.replaceState(state(), "", "?sort=private-edited-marker");
});
document.querySelector("#duplicate")!.addEventListener("click", () => {
  history.pushState(state(), "", location.href);
});
document.querySelector("#cart")!.addEventListener("click", () => {
  history.pushState(state(), "", "/checkout");
  history.replaceState(state(), "", "/cart");
  show();
});
