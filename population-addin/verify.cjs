const { chromium } = require('playwright');
const { pathToFileURL } = require('node:url');
const path = require('node:path');
const assert = require('node:assert/strict');
(async () => {
  const browser = await chromium.launch({channel:'msedge', headless:true});
  try {
    const page = await browser.newPage({viewport:{width:1280,height:720}});
    const errors = [];
    page.on('pageerror', error => errors.push(error.message));
    // This verifies the chart independently; Office initialization is tested in PowerPoint.
    await page.route('https://appsforoffice.microsoft.com/**', route => route.fulfill({contentType:'text/javascript',body:'window.Office={onReady:cb=>cb()};'}));
    await page.goto(pathToFileURL(path.join(__dirname,'public/index.html')).href);
    await page.waitForSelector('#population-year');
    const results=[];
    for(const year of [1960,2026,2072]) {
      await page.locator('#population-year').fill(String(year));
      const expected = await page.evaluate(year => populationStats(year, populationAgeMin, populationAgeMax),year);
      assert.equal(await page.locator('#population-share').textContent(),expected.share.toFixed(1)+'%');
      assert.equal(await page.locator('#population-year-title').textContent(),year+'년');
      results.push({year,...expected});
    }
    await page.locator('#population-age-min').selectOption('0');
    await page.locator('#population-age-max').selectOption('all');
    assert.equal(await page.locator('#population-share').textContent(),'100.0%');
    await page.locator('#population-age-min').selectOption('65');
    await page.locator('#population-year').fill('2026');
    await page.waitForTimeout(400);
    await page.screenshot({path:path.join(__dirname,'preview.png')});
    assert.deepEqual(errors,[]);
    console.log(JSON.stringify({result:'PASS',years:results,allAges:'100.0%',pageErrors:errors},null,2));
  } finally {await browser.close();}
})().catch(error=>{console.error(error);process.exitCode=1;});
