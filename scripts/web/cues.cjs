const assert = require('node:assert/strict');
const {audit, atWidth, pageFor, targets} = require('./harness.cjs');

async function controlCues(browser, url) {
  const {page, open, end, op, field, key, focus, value, scope} = await pageFor(browser, url);
  await open('/studio/');
  const down = el => el.evaluate(n => n.hasAttribute('data-down'));
  const style = (el, prop) => el.evaluate((node, key) => getComputedStyle(node)[key], prop);
  const up = op('inc:size');
  assert.equal(await style(up, 'cursor'), 'pointer');
  assert.equal(await style(field('size'), 'cursor'), 'text');
  assert.equal(await style(op('range:size'), 'cursor'), 'ew-resize');
  assert.equal(await style(op('preview:body'), 'pointerEvents'), 'none');
  assert.equal(await style(op('label:size'), 'cursor'), 'auto');
  assert.equal(await style(op('undo'), 'cursor'), 'default');

  // Hover, hold and release are three different paints. Repaint must not
  // activate a button or steal focus from a keyboard user.
  await up.hover();
  const hover = await style(up, 'boxShadow');
  if (await page.evaluate(() => matchMedia('(any-hover:hover)').matches)) assert.notEqual(hover,'none');
  await page.mouse.down();
  assert(await down(up));
  assert.notEqual(await style(up, 'boxShadow'), hover);
  assert.equal(await value('size'),18);
  await page.mouse.move(1,1);
  assert(!await down(up));
  await page.mouse.up();
  assert.equal(await value('size'),18);
  await op('undo').hover();
  await page.mouse.down();
  assert(!await down(op('undo')));
  await page.mouse.up();
  await up.hover();
  await page.mouse.down();
  await atWidth(page,940,630);
  assert(!await down(up));
  await page.mouse.up();
  assert.equal(await value('size'),18);
  await field('font').click();
  await scope('choose');
  assert.equal(await op('pick:0').getAttribute('aria-label'),'宋体');
  await key('ArrowDown');
  assert.equal(await focus(),'pick:1');
  assert.equal(await op('pick:0').getAttribute('aria-pressed'),'true');
  assert.equal(await op('pick:1').getAttribute('aria-pressed'),'false');
  assert.notEqual(await style(op('pick:1'),'outlineStyle'),'none');
  await audit(page, 'choice focus and selection');
  await key('Escape');
  assert.equal(await value('font'),'serif');
  await end();
}

async function touchFeedback(browser,url) {
  const {page,open,end,op,value} = await pageFor(browser,url,{hasTouch:true,viewport:{width:390,height:844}});
  await open('/gallery/');
  await targets(page);
  const el = op('inc:power');
  await el.scrollIntoViewIfNeeded();
  const r = await el.boundingBox();
  const event = {pointerId:3, pointerType:'touch',isPrimary:true,button:0,clientX:r.x+10,clientY:r.y+10};
  const pressed = () => page.locator('[data-down]').count();
  for (const cancel of ['pointercancel','scroll','blur','second']) {
    await el.dispatchEvent('pointerdown',event);
    assert.equal(await pressed(),1);
    if (cancel === 'pointercancel') await el.dispatchEvent(cancel,event);
    else if (cancel === 'second') await el.dispatchEvent('pointerdown',{...event,pointerId:4,isPrimary:false});
    else await page.evaluate(type=>window.dispatchEvent(new Event(type)),cancel);
    assert.equal(await pressed(),0);
    await el.dispatchEvent('click',{detail:1});
    assert.equal(await value('power'),76);
  }
  await el.tap();
  assert.equal(await value('power'),77);
  assert.equal(await pressed(),0);
  await end();
}
module.exports = {controlCues,touchFeedback};
