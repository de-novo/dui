import {chromium} from 'playwright-core';
const browser=await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox']});
for(const [width,height] of [[390,844],[1440,920]]){
 const page=await browser.newPage({viewport:{width,height},colorScheme:'light',locale:'en-US',reducedMotion:'reduce'});
 await page.goto('https://app.obora.me/login',{waitUntil:'domcontentloaded'});
 await page.waitForTimeout(2500);
 console.log(JSON.stringify(await page.evaluate(()=>({width:innerWidth,focus:document.activeElement?.tagName,form:document.querySelector('form').getBoundingClientRect().toJSON(),widget:[...document.querySelectorAll('[class*="turnstile"]')].map(e=>({bounds:e.getBoundingClientRect().toJSON(),children:e.childElementCount})),rootSize:getComputedStyle(document.documentElement).fontSize}))));
 await page.close();
}
await browser.close();
