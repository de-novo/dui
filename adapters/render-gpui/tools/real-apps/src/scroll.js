// Goes through the page once, as a reader does, so that images that wait for that are loaded.
(async () => {
  const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
  for (const el of [document.scrollingElement, ...Array.from(document.querySelectorAll("*")).filter((e) => /(auto|scroll)/.test(getComputedStyle(e).overflowY) && e.scrollHeight > e.clientHeight + 1)].filter(Boolean)) {
    const start = el.scrollTop;
    for (let y = 0; y <= el.scrollHeight && y < 20000; y += Math.max(200, el.clientHeight / 2)) { el.scrollTop = y; await sleep(100); }
    el.scrollTop = start;
  }
  await sleep(300);
})()
