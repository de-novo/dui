const RESET_AFTER_MS = 1600;

/** Copies the command in `source` and reports the result in the button. */
export function enableCopy(button: HTMLButtonElement, source: HTMLElement) {
  const label = button.textContent;
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(source.textContent ?? "");
      button.textContent = "Copied";
      setTimeout(() => (button.textContent = label), RESET_AFTER_MS);
    } catch {
      // Clipboard access can be blocked. Select the command so it can be copied by hand.
      getSelection()?.selectAllChildren(source);
    }
  });
}
