const assert = require('node:assert/strict');
const {pageFor, atWidth, audit, targets} = require('./harness.cjs');

async function studio(browser, url, engine) {
  const {page, open, end, op, state, field, focus, key, saved} = await pageFor(browser, url);
  await open('/studio/');
  await audit(page, 'studio');
  const size = page.getByRole('slider', {name: '调整正文字号'});
  const align = page.getByRole('radiogroup', {name: '标题对齐'});
  const group = label => page.getByRole('region', {name: label});
  const left = group('正文段落'), right = group('章节标题');
  const isWide = async () => (await left.boundingBox()).y === (await right.boundingBox()).y;
  await page.waitForFunction(() => getComputedStyle(document.querySelector('.cw-grid')).gridTemplateColumns.includes(' '));
  assert(await isWide());
  assert.equal(await size.inputValue(), '18');
  assert.equal(await align.getByRole('radio', {name: '居中'}).isChecked(), true);
  await size.focus();
  await key('ArrowRight');
  assert.equal(await field('size').inputValue(), '19');
  await op('undo').click();
  assert.equal(await size.inputValue(), '18');
  await align.getByRole('radio', {name: '居右'}).click();
  assert.equal((await state()).form.nodes[4].control.value, 'right');
  await key('ArrowLeft');
  assert.equal((await state()).form.nodes[4].control.value, 'center');

  await field('size').fill('99');
  assert.equal(await size.isDisabled(), true);
  await op('save').click();
  assert.equal(await focus(), 'field-size');
  await key('Escape');
  assert.equal(await size.isEnabled(), true);
  await field('size').fill('31');
  await op('save').click();
  assert.equal(await focus(), 'field-title_size');
  await field('title_size').fill('36');
  await field('name').fill('归潮 🌊');
  await field('name').evaluate(n => n.setSelectionRange(1, 2));
  const original = await field('name').elementHandle();
  await atWidth(page, 390, 844);
  assert(!await isWide());
  assert.equal(await original.evaluate(n => n === document.activeElement && n.selectionStart === 1 && n.selectionEnd === 2), true);
  await atWidth(page, 1360, 900);
  assert(await isWide());
  await op('save').click();
  assert.equal((await saved()).fields.name, '归潮 🌊');
  await page.locator('#view').click();
  await page.waitForSelector('#cells pre');
  const grid = await page.locator('#cells').textContent();
  for (const part of ['正文段落', '章节标题', '方案管理', '归潮']) assert(grid.includes(part), part);
  await page.locator('#view').click();
  assert.equal(await field('size').inputValue(), '31');
  await end();

  const touch = await pageFor(browser, url, {
    isMobile: engine !== 'firefox', hasTouch: true,
    viewport: {width: 390, height: 844}, deviceScaleFactor: 2,
  });
  await touch.open('/studio/');
  for (const [width, height] of [[320,568], [375,812], [390,844], [768,1024], [1024,768], [844,390], [390,844]]) {
    await atWidth(touch.page, width, height);
    await targets(touch.page);
    const wrapped = await touch.page.locator('.stepper .unit').evaluateAll(elements =>
      elements.filter(el => el.scrollWidth > el.clientWidth + 1 ||
        el.clientHeight > parseFloat(getComputedStyle(el).lineHeight) + 1).map(el => el.textContent));
    assert.deepEqual(wrapped, [], 'unit clipped at ' + width);
  }
  await touch.page.getByRole('radio', {name: '居左'}).tap();
  assert.equal((await touch.state()).form.nodes[4].control.value, 'left');
  await touch.field('bold').tap();
  assert.equal(await touch.field('bold').isChecked(), false);
  await touch.op('save').tap();
  await audit(touch.page, 'touch studio');
  assert.equal((await touch.saved()).fields.align, 'left');
  await touch.end();
}

module.exports = {studio};
