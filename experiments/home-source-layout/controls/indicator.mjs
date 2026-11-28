// Independent calibration fixture. No geometry from it enters the homepage projection.
import {chromium} from 'playwright-core';
import {writeFile} from 'node:fs/promises';
const browser = await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox']});
try {
  const page = await browser.newPage({deviceScaleFactor:1});
  const rows = await page.evaluate(() => {
    const rows=[];
    for (const fontSize of [12,16,20]) {
      for (const labels of [[''], ['OK','Language'], ['EN','한국어','简体中文']]) {
        const el=document.createElement('select');
        el.style.cssText='font-family:Arial,sans-serif;font-size:'+fontSize+'px;padding:0;border:0;';
        labels.forEach(text=>el.add(new Option(text)));
        document.body.append(el);
        const width=el.getBoundingClientRect().width;
        el.style.appearance='none';
        rows.push({fontSize,labels,width,appearanceNone:el.getBoundingClientRect().width});
        el.remove();
      }
    }
    return rows;
  });
  await writeFile(process.argv[2],JSON.stringify({chrome:browser.version(),rows},null,2)+'\n');
} finally {await browser.close()}
