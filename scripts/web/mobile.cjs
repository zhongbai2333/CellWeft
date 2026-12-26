const assert = require('node:assert/strict');
const {pageFor, atWidth, audit} = require('./harness.cjs');

async function targets(page, scope = 'body') {
  const small = await page.locator(scope).evaluate(root =>
    [...root.querySelectorAll('button, a, input, select')].flatMap(node => {
      const r = node.getBoundingClientRect();
      if (!r.width || !r.height || node.disabled) return [];
      if (r.width >= 43.9 && r.height >= 43.9) return [];
      return [[node.id || node.textContent, r.width, r.height]];
    })
  );
  assert.deepEqual(small, []);
}

async function touch(browser, url, engine) {
  const {page, open, end, focus, state, saved, op, field} = await pageFor(browser, url, {
    isMobile: engine !== 'firefox', hasTouch: true,
    viewport: {width: 390, height: 844}, deviceScaleFactor: 2,
  });
  await open();
  const view = page.locator('#view');
  const widths = [[320, 568], [360, 800], [375, 667], [390, 844], [430,932],
    [768,1024], [820,1180], [1024,768], [844,390], [667,375], [390,844]];
  for (const [w, h] of widths) {
    await atWidth(page, w, h);
    await targets(page);
    const wraps = await page.locator('.stepper .unit').evaluateAll(units => units
      .filter(unit => unit.getBoundingClientRect().height > parseFloat(getComputedStyle(unit).lineHeight) + 1)
      .map(unit => unit.textContent));
    assert.deepEqual(wraps, [], 'wrapped unit at ' + w + ' × ' + h);
  }
  // The full row can be tapped, without a double toggle from native label activation.
  await page.locator('[data-field=bold] .help').tap();
  assert.equal(await field('bold').isChecked(), false);
  await page.locator('label[for=field-bold]').tap();
  assert.equal(await field('bold').isChecked(), true);
  await op('panel').tap();
  assert.match(await page.textContent('#dialog-body'), /　　海风/);
  await targets(page, '#modal');
  await op('back').tap();
  await view.tap();
  await page.waitForSelector('#cells pre');
  const pad = page.locator('#touch-pad');
  const tap = k => pad.locator('[data-key=' + k + ']').tap();
  await targets(page);
  assert.equal((await state()).form.focus, 'bold');
  await tap('ArrowUp');
  await tap('Enter');
  assert.equal(await page.getAttribute('#edit-text', 'inputmode'), 'numeric');
  await page.fill('#edit-text', '999');
  await page.locator('#edit-ok').tap();
  assert.match(await page.textContent('#edit-error'), /整数/);
  assert.equal(await page.getAttribute('#edit-text', 'aria-invalid'), 'true');
  await page.fill('#edit-text', '3');
  assert.equal(await page.getAttribute('#edit-text', 'aria-invalid'), null);
  await page.locator('#edit-back').tap();
  assert.equal((await state()).form.nodes[0].control.value, 2);
  await tap('ArrowRight');
  assert.equal((await state()).form.nodes[0].control.value, 3);
  if (engine === 'chromium') {
    const cdp = await page.context().newCDPSession(page);
    const rect = await page.locator('#cells').boundingBox();
    const x = rect.x + rect.width / 2;
    const y = rect.y + rect.height / 2;
    const touch = (type, y) => cdp.send('Input.dispatchTouchEvent', {
      type, touchPoints: type === 'touchEnd' ? [] : [{x, y}],
    });
    await touch('touchStart', y);
    await touch('touchMove', y - 35);
    await touch('touchMove', y - 78);
    await touch('touchEnd');
    await cdp.detach();
    await page.waitForFunction(() => document.querySelector('#touch-pad [data-key=Enter]').textContent === '切换');
  } else {
    await tap('ArrowDown');
  }
  assert.equal((await state()).form.focus, 'bold');
  assert.equal((await state()).form.nodes[1].control.value, true);
  await tap('Enter');
  assert.equal((await state()).form.nodes[1].control.value, false);
  await op('palette').tap();
  await page.locator('#query').fill('方案名称');
  await page.locator('#entries button').first().tap();
  await tap('Enter');
  await page.locator('#edit-text').fill('指尖');
  await atWidth(page, 390, 360);
  assert.equal(await focus(), 'edit-text');
  await page.locator('#edit-ok').tap();
  await atWidth(page, 844, 390);
  await atWidth(page, 390, 844);
  await op('panel').tap();
  assert.match(await page.textContent('#dialog-body'), /　　　海风/);
  await op('back').tap();
  await op('save').tap();
  assert.equal((await saved()).fields.name, '指尖');
  for (const [w, h] of widths) {
    await atWidth(page, w, h);
    assert.equal(await pad.isVisible(), true);
    await targets(page);
  }
  await audit(page, 'mobile character surface');
  await view.tap();
  assert.equal(await field('name').inputValue(), '指尖');
  await end();
}

async function staleJob(browser, url) {
  const {page, open, end, state, op, field, notify} = await pageFor(browser, url);
  await open();
  await field('proof').click();
  const {ticket} = (await state()).task;
  await field('size').fill('21');
  assert.equal((await state()).task, null);
  await notify('旧任务已取消');
  await op('retry').click();
  assert((await state()).task.ticket > ticket);
  await page.evaluate(async ticket => (await import('./cellweft.js')).cw_step(ticket), ticket);
  await notify('检查完成');
  assert.equal((await state()).task, null);
  await end();
}

async function draft(browser, url, engine) {
  const {page, open, end, focus, state, saved, op, field} = await pageFor(browser, url, {
    isMobile: engine !== 'firefox', hasTouch: true, viewport: {width: 375, height: 667},
  });
  await open('/?from=test&view=grid#settings');
  const view = page.locator('#view');
  await page.waitForSelector('#cells pre');
  assert.equal(await focus(), 'grid');
  await view.tap();
  assert.equal(page.url(), url + '/?from=test#settings');
  assert.equal(await focus(), 'field-indent');
  await field('size').fill('');
  assert.equal(await page.locator('#dirty').textContent(), '● 未保存');
  await view.tap();
  assert.equal(await focus(), 'field-size');
  assert.equal(await field('size').inputValue(), '');
  assert.equal(await page.locator('#terminal').isVisible(), false);
  await targets(page);
  await field('name').fill('海'.repeat(33));
  await op('save').tap();
  assert.equal(await saved(), null);
  assert.equal(await focus(), 'field-size');
  await page.locator('[data-field=size] .restore').tap();
  assert.equal(await field('size').inputValue(), '18');
  assert.equal(await page.locator('#dirty').textContent(), '● 未保存');
  await op('save').tap();
  assert.equal(await focus(), 'field-name');
  await field('name').fill('晚风');
  assert.equal(await page.locator('#dirty').textContent(), '✓ 无未保存修改');
  assert.equal(await page.locator('#error').textContent(), '');
  await view.tap();
  await page.waitForSelector('#cells pre');
  assert.equal(page.url(), url + '/?from=test&view=grid#settings');
  assert.equal((await state()).form.focus, 'name');
  await op('save').tap();
  assert.equal((await saved()).fields.name, '晚风');
  await page.reload();
  await page.waitForSelector('#cells pre');
  assert.equal(await focus(), 'grid');
  await end();
}

module.exports = {touch, staleJob, draft};
