const assert = require('node:assert/strict');
const {audit, atWidth, pageFor, targets} = require('./harness.cjs');

async function viewNavigation(browser, url) {
  const {open, end, page, op, key, focus, value, state} = await pageFor(browser, url);
  await open('/gallery/');
  const index = id => op(id).evaluate(el => el.tabIndex);
  assert.equal(await index('undo'), -1);
  assert.equal(await index('redo'), -1);
  const current = async active => {
    for (const view of ['home','stations','log','lab']) {
      const id = 'widget:view:' + view;
      assert.equal(await index(id), view === active ? 0 : -1);
      assert.equal(await op(id).getAttribute('aria-pressed'), String(view === active));
    }
  };
  await current('home');
  await op('widget:view:home').focus();
  await key('ArrowRight');
  await current('stations');
  assert.equal(await focus(), 'widget:view:stations');
  assert.equal((await state()).dirty, false);
  await key('ArrowLeft');
  await current('home');
  await key('Tab');
  assert(!String(await focus()).startsWith('widget:view:'));
  await op('inc:power').focus();
  await key('Enter');
  assert.equal(await value('power'), 77);
  assert.equal(await focus(), 'inc:power');
  assert.equal(await page.locator('#notice').textContent(), '光束强度，77 %');
  assert.equal(await index('undo'), 0);
  await op('undo').click();
  assert.equal(await value('power'), 76);
  assert.match(await page.locator('#notice').textContent(), /撤销/);
  assert.equal(await index('undo'), -1);
  assert.equal(await index('redo'), 0);
  await end();
}

async function readingAndAdjustment(browser, url) {
  for (const name of ['monitor','adjust']) {
    const {open, end, page, op, key, command, value, saved} =
      await pageFor(browser, url, {hasTouch:true, viewport:{width:393,height:852}});
    await open('/'+name+'/');
    const text = () => page.locator('[data-role="read"]').allTextContents().then(items => items.join('\n'));
    const order = await page.locator('.controls [data-op]').evaluateAll(nodes => nodes.map(n => n.dataset.op));
    const firstReading = await page.locator('[data-role="read"]').first().getAttribute('data-op');
    assert.equal(order.indexOf(firstReading) < order.indexOf('inc:power'), name === 'monitor');
    assert.equal(await op('undo').count(), 0);
    assert.equal(await op('field:tint').getAttribute('aria-label'), '信号色，打开选项，琥珀');
    assert.equal(await op('field:tint').getAttribute('aria-haspopup'), 'dialog');
    assert.equal(await op('option:tint:0').getAttribute('aria-label'), '信号色，琥珀');
    assert.equal(await op('option:tint:0').getAttribute('aria-pressed'), 'true');
    assert.equal(await value('power'), 76);
    assert.match(await text(), /正在扫光/);
    assert.match(await text(), /1064 m/);
    assert.match(await text(), /72%/);
    await targets(page);
    await audit(page, name);
    await op('inc:power').tap();
    assert.equal(await value('power'), 77);
    assert.match(await text(), /1078 m/);
    const notice = page.locator('#notice');
    assert.equal(await notice.textContent(), '光束强度，77 %');
    assert.equal(await op('inc:power').getAttribute('aria-label'), '增加光束强度');
    await command('undo');
    assert.match(await notice.textContent(), /撤销/);
    assert.equal(await value('power'), 76);
    await atWidth(page,320,625);
    await targets(page);
    await op('field:power').focus();
    await key('ArrowRight');
    assert.equal(await value('power'), 77);
    await op('field:power').tap();
    await op('edit').fill('99');
    await op('commit').tap();
    assert.equal(await value('power'), 99);
    const box = () => op('inc:power').boundingBox();
    const before = await box();
    await op('inc:power').tap();
    assert.equal(await value('power'), 100);
    assert.equal(await notice.textContent(), '光束强度，100 %');
    assert.equal((await box()).x,before.x);
    assert.equal(await op('inc:power').getAttribute('aria-disabled'),'true');
    await op('save').tap();
    assert.equal((await saved()).fields.power, 100);
    await atWidth(page,393,852);
    await page.evaluate(() => { document.documentElement.style.fontSize = '200%'; });
    await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
    await targets(page);
    await op('dec:power').tap();
    assert.equal(await value('power'), 99);
    assert.match(await text(), /1386 m/);
    await audit(page, name + ' large text');
    await end();
  }
}
module.exports = {viewNavigation, readingAndAdjustment};
