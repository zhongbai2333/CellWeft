// Run with scripts/package-lock.json's Playwright and axe-core.
const assert = require('node:assert/strict');
const path = require('node:path');
const {pathToFileURL} = require('node:url');
const req = require('node:module').createRequire(path.resolve(__dirname, '../../scripts/test-web.cjs'));
const {audit, targets} = req('./web/harness.cjs');
const playwright = req('playwright');
const [file, ...engines] = process.argv.slice(2);
const url = pathToFileURL(path.resolve(file)).href;

async function test(browser, name, width, height, touch) {
  const page = await browser.newPage({
    viewport: {width, height}, hasTouch: touch, reducedMotion: 'reduce',
    isMobile: touch && name !== 'firefox',
  });
  const errors = [], external = [];
  page.on('pageerror', e => errors.push(e.message));
  page.on('request', r => {
    if (!r.url().startsWith('data:') && r.url() !== url) external.push(r.url().slice(0, 140));
  });
  await page.route(/^https?:/, route => route.abort());
  page.setDefaultTimeout(7000);
  const op = id => page.locator('[data-op="' + id + '"]:visible');
  const click = id => touch ? op(id).tap() : op(id).click();
  const scope = v => page.locator('#terminal[data-scope="' + v + '"]').waitFor();
  const edit = async (field, text) => {
    await click('field:' + field);
    await scope('edit');
    await op('edit').fill(text);
    await click('commit');
    await scope('main');
  };
  const screen = async key => {
    if (process.env.SHOTS && name === 'chromium')
      await page.screenshot({path: path.join(process.env.SHOTS, key + '.png')});
  };
  const route = id => page.locator('#terminal[data-page="' + id + '"][data-scope="main"]').waitFor();
  const focus = () => page.evaluate(() => document.activeElement.dataset.op);
  const has = async id => assert.equal(await op(id).count(), 1, id);
  const hidden = async id => assert.equal(await op(id).count(), 0, id + ' leaked into the current view');
  const nameOf = id => op(id).getAttribute('aria-label');
  // Compare actual target locations, independent of scrolling and zoom.
  const optionRects = () => page.evaluate(() => {
    const origin = document.querySelector('#terminal').getBoundingClientRect();
    return ['start', 'more', 'dec:from', 'from', 'inc:from', 'dec:to', 'to', 'inc:to',
      'option:format-71003:0', 'option:format-71003:1'].map(key => {
      const op = key.startsWith('option:') ? key :
        (key.includes(':') ? key : 'field:' + key) + '-71003';
      const rect = document.querySelector('[data-op="' + op + '"]').getBoundingClientRect();
      return [rect.left - origin.left, rect.top - origin.top, rect.width, rect.height];
    });
  });
  const expanded = async value => assert.equal(await op('field:more-71003').getAttribute('aria-expanded'), String(value));
  const text = () => page.locator('#terminal').textContent();
  const fits = async () => {
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1), 'page overflow');
    if (touch) await targets(page);
  };
  const label = name + ' ' + width + 'x' + height;
  const size = touch ? (width === 320 ? 'small' : 'phone') : 'wide';
  try {
    await page.goto(url);
    await page.waitForSelector('body[data-ready="shelf_check"]');
    await route('home');
    await fits();
    await screen(size);
    assert.equal(await page.locator('#terminal button:visible').count(), 2);
    for (const key of ['back','preview','save','field:pick-71001','field:history-home','tasks','stop']) await hidden(key);
    await audit(page, label + ' search');
    // Keep the native editor, focus and composition text across a resize.
    const anchor = await op('field:query').boundingBox();
    await click('field:query');
    await scope('edit');
    const editor = await op('edit').boundingBox();
    assert.ok(Math.abs(anchor.y-editor.y) < 1.1 && Math.abs(anchor.x-editor.x) < 1.1, label);
    await op('edit').fill('未确认');
    await page.setViewportSize({width:width+9, height:height-50});
    assert.equal(await op('edit').inputValue(), '未确认');
    await fits();
    await audit(page, label + ' editor');
    await page.keyboard.press('Escape');
    await route('home');
    await page.setViewportSize({width,height});
    assert.doesNotMatch(await nameOf('field:query'), /未确认/);
    await click('field:find');
    assert.match(await page.locator('#error').textContent(), /请输入/);
    // The alert belongs to the input even below a tall wordmark. The
    // live message is still available without drawing a duplicate toast.
    const query = await op('field:query').boundingBox();
    const warning = await op('status').boundingBox();
    assert.ok(Math.abs(warning.y - query.y - query.height) < 1);
    assert.equal(await page.locator('#error').evaluate(el => el.classList.contains('quiet')), true);
    await edit('query', '不存在');
    await route('results');
    await hidden('field:pick-71003');
    await hidden('stop');
    await click('field:change');
    await route('home');
    if (width === 320) {
      await page.reload();
      await route('home');
      assert.doesNotMatch(await nameOf('field:query'), /不存在/);
      await page.locator('html').evaluate(node => {node.style.fontSize = '200%';});
      await page.waitForFunction(() => document.querySelector('[data-op="section:0"]').clientHeight >= 40);
      await fits();
      await screen('large-home');
      await audit(page, label + ' 200 percent home');
      await edit('query', '71004');
      await route('book-71004');
      await hidden('stop');
      await click('field:more-71004');
      await has('field:from-71004');
      await screen('large-text');
      await fits();
      await click('field:start-71004');
      await click('stop');
      await hidden('stop');
      await has('field:history-71004');
      await fits();
      await audit(page, label + ' 200 percent');
    } else {
      await click('field:query');
      await op('edit').fill('海');
      if (touch) await click('commit');
      else await page.keyboard.press('Enter');
      await route('results');
      await screen(size+'-results');
      await has('field:pick-71001');
      await has('field:pick-71003');
      await hidden('field:pick-71002');
      await hidden('field:start-71003');
      await click('field:pick-71003');
      await route('book-71003');
      assert.match(await nameOf('field:start-71003'),/下载全书 · EPUB/);
      await hidden('stop');
      await hidden('field:format-71003');
      await expanded(false);
      await screen(size+'-detail');
      if (!touch) {
        // No query, route name, ID or form data in browser history.
        assert.deepEqual(await page.evaluate(() => Object.keys(history.state).sort()),['cellweft','index']);
        await page.goBack();
        await route('results');
        assert.equal(await focus(),'field:pick-71003');
        await page.goForward();
        await route('book-71003');
        await hidden('stop');
        await click('field:more-71003');
        await page.goBack();
        await page.waitForFunction(() => document.querySelector('[data-op="field:more-71003"]')?.getAttribute('aria-expanded') === 'false' && history.state.index === 2);
        await route('book-71003');
        await hidden('stop');
      }
      await click('field:more-71003');
      await expanded(true);
      await fits();
      const positions = await optionRects();
      assert.equal(positions[2][0], positions[5][0]);
      assert.equal(positions[2][0], positions[8][0]);
      await screen(size+'-options');
      await audit(page,label+' options');
      await edit('from-71003','7');
      await edit('to-71003','2');
      await click('field:more-71003');
      await expanded(false);
      await click('field:start-71003');
      await expanded(true);
      assert.equal(await focus(),'field:from-71003');
      assert.equal(await op('field:from-71003').getAttribute('aria-invalid'),'true');
      assert.equal(await op('status').count(),1);
      const alert = await op('status').boundingBox();
      const first = await op('inc:from-71003').boundingBox();
      assert.ok(Math.abs(alert.y - first.y - first.height) < 1);
      await audit(page,label+' invalid range');
      assert.deepEqual(await optionRects(), positions, 'a one-line error moved controls');
      await screen(size+'-invalid');
      await hidden('stop');
      assert.match(await page.locator('#error').textContent(),/起始章/);
      await edit('from-71003','5');
      await edit('to-71003','5');
      assert.equal(await op('field:from-71003').getAttribute('aria-invalid'),'false');
      assert.deepEqual(await optionRects(), positions, 'correcting the range moved controls');
      await click('option:format-71003:1');
      assert.equal(await op('option:format-71003:1').getAttribute('aria-pressed'),'true');
      assert.match(await nameOf('field:start-71003'),/下载第 5 章 · TXT/);
      await page.keyboard.press('Escape');
      await expanded(false);
      await hidden('field:from-71003');
      if (touch) await click('back'); else await page.keyboard.press('Escape');
      await route('results');
      assert.equal(await focus(),'field:pick-71003');
      await click('field:pick-71003');
      await route('book-71003');
      assert.match(await nameOf('field:start-71003'),/第 5 章 · TXT/);
      await click('field:start-71003');
      await hidden('field:start-71003');
      await click('field:again-71003');
      await route('home');
      assert.match(await nameOf('field:query'), /海/);
      await edit('query','https://example.invalid/page/71004');
      await route('book-71004');
      assert.match(await nameOf('field:start-71004'),/全书 · EPUB/);
      await click('field:start-71004');
      await page.locator('body').dispatchEvent('keydown',{key:'x', repeat:true, bubbles:true});
      await click('tasks');
      await scope('tasks');
      await screen(size+'-tasks');
      await click('pick:1');
      await scope('task');
      assert.match(await text(), /月亮邮局/);
      assert.match(await nameOf('pick:1'),/取消排队/);
      await click('pick:1');
      await scope('tasks');
      await hidden('pick:2');
      assert.match(await nameOf('pick:1'), /最近记录/);
      await click('back');
      await route('book-71004');
      await has('stop');
      await click('back');
      await route('home');
      // Completing an unrelated job must not overwrite a live editor.
      await click('field:query');
      await op('edit').fill('本次编辑不应丢失');
      await page.waitForFunction(() => document.querySelector('#notice').textContent.includes('模拟完成'));
      await scope('edit');
      assert.equal(await op('edit').inputValue(),'本次编辑不应丢失');
      await click('cancel');
      await route('home');
      await click('field:history-home');
      await scope('panel');
      const log = await text();
      assert.match(log, /已完成 · 海上旧书店 · 第 5 章 · TXT/);
      assert.match(log, /已取消 · 月亮邮局/);
      await fits();
      await audit(page, label + ' history');
      await screen(size+'-history');
      await click('back');
      await route('home');
      assert.equal(await focus(),'field:history-home');
      await screen(size+'-done');
      await page.reload();
      await route('home');
      await hidden('field:history-home');
      assert.doesNotMatch(await nameOf('field:query'), /71004/);
    }
    assert.deepEqual(errors, []);
    assert.deepEqual(external, []);
    console.log('passed', label, 'offline, axe, flow');
  } catch (e) {
    console.error('FAILED', label, e.message.slice(0, 480), errors, external,
      (await text().catch(() => '') || '').slice(0, 180));
    await screen('failed-' + width).catch(() => {});
    throw e;
  } finally {
    await page.close();
  }
}

(async () => {
  for (const name of (engines.length ? engines : ['chromium', 'webkit', 'firefox'])) {
    const browser = await playwright[name].launch({
      headless: true, executablePath: name === 'chromium' ? process.env.CHROME_BIN : undefined,
    });
    console.log(name, browser.version(), 'axe', req('axe-core').version);
    try {
      for (const [w, h, touch] of [[1280,820,false], [393,852,true], [320,600,true]])
        await test(browser, name, w, h, touch);
    } finally { await browser.close(); }
  }
})().catch(error => { console.error(error.stack.slice(0, 640)); process.exitCode = 1; });
