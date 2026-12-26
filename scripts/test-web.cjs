// Optional browser test. Serve target/site locally and install playwright-core separately.
const { chromium } = require('playwright-core');
const assert = require('node:assert/strict');

async function main() {
  const browser = await chromium.launch({
    executablePath: process.env.CHROME_BIN,
    headless: true,
  });
  try {
    const page = await browser.newPage({ viewport: { width: 920, height: 420 } });
    const errors = [];
    page.on('pageerror', error => errors.push(error.message));
    await page.goto('http://127.0.0.1:8080/');
    const grid = page.locator('[tabindex="0"]').first();
    await grid.focus({ timeout: 6000 });
    const expectText = text => page.waitForFunction(
      value => document.body.textContent.replace(/\s/g, '').includes(value),
      text,
      { timeout: 3000 },
    );
    await expectText('首行缩进2em');
    await page.keyboard.press('ArrowRight');
    await expectText('首行缩进3em');
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Space');
    for (const width of [920, 375, 376, 920]) {
      await page.setViewportSize({ width, height: 420 });
      await page.evaluate(() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))));
      await expectText('>标题加粗[]');
      await expectText('首行缩进3em');
    }
    await page.keyboard.press('ArrowDown');
    await expectText('>正文目录[x]');
    assert.deepEqual(errors, []);
    console.log('Web settings keyboard and resize checks passed');
  } finally {
    await browser.close();
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
