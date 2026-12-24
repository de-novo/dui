// Whether the page is at rest: images there, fonts loaded, no finite animation running.
(() => {
  const shown = Array.from(document.images).filter((i) => { const r = i.getBoundingClientRect(); return r.width > 0 && r.height > 0 && getComputedStyle(i).display !== "none"; });
  const moving = document.getAnimations().filter((a) => a.playState === "running" && Number.isFinite(a.effect?.getComputedTiming().endTime));
  return {
    ready: document.readyState === "complete",
    pending: shown.filter((i) => !i.complete).length,
    broken: shown.filter((i) => i.complete && i.naturalWidth === 0).map((i) => i.currentSrc.slice(0, 160)),
    fonts: document.fonts.status, moving: moving.length,
    form: `${document.querySelectorAll("*").length}/${document.body?.innerText.length}/${document.documentElement.scrollHeight}`,
  };
})()
