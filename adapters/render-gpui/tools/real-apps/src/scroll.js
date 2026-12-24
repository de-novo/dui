// Goes through the page once, as a reader does, so that images that wait for that are loaded.
(async () => {
  const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
  const move = (el, top) => el.scrollTo({ top, behavior: "instant" });
  for (const el of [document.scrollingElement, ...Array.from(document.querySelectorAll("*")).filter((e) => /(auto|scroll)/.test(getComputedStyle(e).overflowY) && e.scrollHeight > e.clientHeight + 1)].filter(Boolean)) {
    const start = el.scrollTop;
    for (let y = 0; y <= el.scrollHeight && y < 30000; y += Math.max(200, el.clientHeight / 2)) { move(el, y); await sleep(100); }
    move(el, start);
  }
  await sleep(300);
})()
