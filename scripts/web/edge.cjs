const assert = require('node:assert/strict');
const {pageFor, atWidth, audit} = require('./harness.cjs');

async function input(browser, url, engine) {
  const {page, open, end, focus, state, saved, op, field, key} = await pageFor(browser, url, {hasTouch: true});
  await open();
  for (const w of [1440, 961, 801, 800, 601, 600, 390, 361, 320, 280, 390]) await atWidth(page, w, 790);
  await field('toc').tap();
  assert.equal(await field('toc').isChecked(), false);
  await field('name').fill('');
  await field('name').tap();
  const name = () => state().then(s => s.form.nodes.find(n => n.id === 'name').control.value);
  const sample = '今晨，é🧑‍🚀';
  if (engine === 'chromium') {
    // Chromium's composition pipeline, without a physical keyboard or OS IME.
    const cdp = await page.context().newCDPSession(page);
    await cdp.send('Input.imeSetComposition', {text: 'jinchen', selectionStart: 0, selectionEnd: 7});
    assert.equal(await field('name').inputValue(), 'jinchen');
    assert.equal(await name(), '');
    await cdp.send('Input.insertText', {text: sample});
    assert.equal(await name(), sample);
    await cdp.detach();
  } else {
    await field('name').evaluate((input, text) => {
      input.dispatchEvent(new CompositionEvent('compositionstart', {bubbles: true}));
      input.value = 'jinchen';
      input.dispatchEvent(new InputEvent('input', {bubbles: true, isComposing: true}));
      input.value = text;
      input.dispatchEvent(new CompositionEvent('compositionend', {data: text, bubbles: true}));
    }, sample);
    assert.equal(await name(), sample);
  }
  await atWidth(page, 390, 338);
  assert.equal(await focus(), 'field-name');
  await field('name').scrollIntoViewIfNeeded();
  const bounds = await field('name').boundingBox();
  assert(bounds.y >= 0 && bounds.y + bounds.height <= 338);
  await atWidth(page, 390, 788);
  await op('palette').tap();
  await page.locator('#query').evaluate(input => {
    input.dispatchEvent(new CompositionEvent('compositionstart', {bubbles: true}));
    input.value = 'shou';
    input.dispatchEvent(new InputEvent('input', {bubbles: true, isComposing: true}));
    for (const key of ['/', 'Enter', 'ArrowDown', 'Escape', 's']) {
      input.dispatchEvent(new KeyboardEvent('keydown', {
        bubbles: true, key, ctrlKey: key === 's', isComposing: true, cancelable: true,
      }));
    }
  });
  assert.equal((await state()).dialog.query, '');
  assert.equal(await saved(), null);
  await page.locator('#query').evaluate(input => {
    input.value = '首行';
    input.dispatchEvent(new CompositionEvent('compositionend', {bubbles: true, data: input.value}));
  });
  assert.equal((await state()).dialog.query, '首行');
  await key('Enter');
  assert.equal(await focus(), 'field-indent');
  await op('save').tap();
  assert.equal((await saved()).fields.name, sample);
  await audit(page, 'touch form');
  await atWidth(page, 320, 650);
  await op('palette').tap();
  await page.locator('#query').fill('字号');
  await key('Escape');
  await page.locator('#view').tap();
  await page.waitForSelector('#cells pre');
  await atWidth(page, 375, 590);
  await page.locator('#cells pre').filter({hasText: '首'}).locator('span').filter({hasText: '+'}).first().tap();
  assert.equal((await state()).form.nodes[0].control.value, 3);
  await end();
}

async function persistence(browser, url) {
  const {page, context, open, end, state, saved, op, field, notify} = await pageFor(browser, url);
  await open();
  const other = await context.newPage();
  await other.goto(url + '/');
  await other.waitForSelector('body[data-ready]');
  await field('name').fill('另一页');
  await op('save').click();
  await other.fill('#field-name', '本页');
  await other.click('[data-op=save]');
  await other.waitForFunction(() => document.querySelector('#error').textContent.includes('其他页面'));
  assert.equal((await saved()).fields.name, '另一页');
  await other.close();
  await page.evaluate(() => localStorage.setItem('cellweft.settings.v1', 'broken'));
  await page.reload();
  await notify('保护原内容');
  await field('name').fill('草稿');
  await op('save').click();
  await notify('保存失败');
  assert.equal((await state()).dirty, true);
  assert.equal(await page.evaluate(() => localStorage.getItem('cellweft.settings.v1')), 'broken');
  await end();
  const blocked = await pageFor(browser, url);
  await blocked.context.addInitScript(() => {
    Object.defineProperty(window, 'localStorage', {get() { throw new Error('denied'); }});
  });
  await blocked.open();
  await blocked.notify('浏览器不允许');
  await blocked.field('name').fill('本次草稿');
  await blocked.op('save').click();
  await blocked.notify('保存失败');
  assert.equal((await blocked.state()).dirty, true);
  await blocked.end();
}

module.exports = {input, persistence};
