export NEXT_TELEMETRY_DISABLED=1 COREPACK_ENABLE_STRICT=0
mkdir -p ~/chat && cd ~/chat && git init -q . && git fetch -q --depth=1 https://github.com/shadcnstore/shadcn-dashboard-landing-template.git 148234476980e909d85cd857f4e25ad3407c01bc && git checkout -q FETCH_HEAD
npx -y pnpm@10.33.2 install --frozen-lockfile 2>&1 | tail -3
node_modules/.bin/next build 2>&1 | tail -5
node_modules/.bin/next start -p 4310 > ~/next.log 2>&1 &
for i in $(seq 60); do curl -sf http://127.0.0.1:4310/chat >/dev/null && break; sleep 1; done
mkdir -p ~/shot && cd ~/shot && npm init -y >/dev/null && npm i --no-audit --no-fund playwright-core@1 2>&1 | tail -1
cat > shot.cjs <<'JS'
const { chromium } = require('playwright-core');
(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  for (const [width, height] of [[390, 844], [1440, 920]]) {
    const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1 });
    await page.goto('http://127.0.0.1:4310/chat', { waitUntil: 'load' });
    await page.waitForTimeout(3000);
    await page.screenshot({ path: `${process.env.OUT}/chat-${width}-chrome.png` });
    const list = await page.evaluate(() => [...document.querySelectorAll('*')].filter((e) => ['auto', 'scroll', 'hidden'].includes(getComputedStyle(e).overflowY) && e.scrollHeight - e.clientHeight > 1).map((e) => {
      const r = e.getBoundingClientRect();
      return { tag: e.tagName, class: String(e.className).slice(0, 110), box: [r.x, r.y, r.width, r.height], scrollTop: e.scrollTop, scrollHeight: e.scrollHeight, clientHeight: e.clientHeight, text: e.textContent.slice(0, 50) };
    }));
    console.log(width, height, JSON.stringify(list, null, 1));
    await page.close();
  }
  await browser.close();
})().catch((error) => { console.error(error); process.exit(1); });
JS
node shot.cjs 2>&1 | tee "$OUT/chat.txt"
