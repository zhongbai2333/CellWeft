const assert = require('node:assert/strict');
const {audit, atWidth, pageFor, targets} = require('./harness.cjs');

async function workspace(browser, url) {
  const p = await pageFor(browser, url, {viewport:{width:1920,height:1080}});
  const {open, page, op, focus, edit, value, key, end} = p;
  await open('/studio/');
  const columns = () => page.evaluate(() => +document.querySelector('#terminal').dataset.cols);
  const box = id => op(id).boundingBox();
  let previous = 118;
  for (const width of [1250,1366,1440,1920,2560,3440]) {
    await atWidth(page, width, width >= 1920 ? 1080 : 900);
    const cols = await columns();
    assert(cols > previous, 'width stopped growing at '+cols);
    previous = cols;
    const leftover = await page.evaluate(() =>
      document.querySelector('#app').clientWidth-document.querySelector('#terminal').offsetWidth);
    assert(leftover >= 0 && leftover < 9, 'unused columns at '+width);
    const body = await box('field:size'), heading = await box('field:title_size');
    const preview = await box('preview:body');
    assert.equal(body.y, heading.y);
    assert(heading.x > body.x && preview.x > heading.x);
    assert(await op('option:align:2').isVisible());
    if (width >= 1440) {
      const nav = await box('nav:name');
      assert(nav.x+nav.width < body.x);
    }
  }
  await atWidth(page, 1920, 900);
  await audit(page, 'live workspace');
  await op('nav:name').click();
  assert.equal(await focus(), 'field:name');
  await key('Enter');
  await op('edit').fill('潮汐 🌊');
  await atWidth(page, 390, 844);
  assert.equal(await op('edit').inputValue(), '潮汐 🌊');
  await op('commit').click();
  assert.equal(await focus(), 'field:name');
  assert.equal(await op('preview:open').count(),0);
  await atWidth(page, 1920, 1080);
  const sample = () => op('preview:body').textContent();
  assert.match(await sample(),/潮汐 🌊/);
  await op('inc:size').click();
  assert.match(await sample(),/19 px/);
  await op('preview:open').click();
  await atWidth(page, 360, 700);
  assert.match(await op('description').textContent(),/19 px/);
  await op('back').click();
  assert.equal(await focus(), 'preview');
  assert.equal(await value('size'),19);
  await key('Control+z');
  assert.equal(await value('size'),18);
  await atWidth(page,1920,1080);
  await edit('name', '待保存');
  assert.match(await sample(),/待保存/);
  await op('preview:open').click();
  await key('Escape');
  assert.equal(await focus(),'preview:open');
  await key('Tab');
  assert.equal(await page.locator('#error').textContent(), '');
  await end();
}

async function tiledDisplay(browser, url) {
  const p = await pageFor(browser, url, {hasTouch:true, deviceScaleFactor:1.5,
    viewport:{width:2520, height:1080}});
  const {open, page, op, value, end} = p;
  await open('/studio/');
  await targets(page);
  const check = () => page.evaluate(() => {
    const canvases = Array.from(document.querySelectorAll('#ink canvas'));
    const box = document.querySelector('[data-op="preview:body"]').getBoundingClientRect();
    const x = canvases[0].getBoundingClientRect().right;
    const y = box.y+box.height/2;
    const alpha = canvas => {
      const r = canvas.getBoundingClientRect();
      const col = canvas === canvases[0] ? canvas.width-1 : 0;
      return canvas.getContext('2d').getImageData(col,(y-r.y)*canvas.height/r.height,1,1).data[3];
    };
    return {bounded:canvases.every(c => c.width <= 3072 && c.height <= 3072),
      across:x > box.left && x < box.right,
      gap:Math.abs(x-canvases[1].getBoundingClientRect().left),
      alpha:[alpha(canvases[0]),alpha(canvases[1])]};
  });
  const result = await check();
  assert(result.bounded && result.across && result.gap < .1, JSON.stringify(result));
  assert.deepEqual(result.alpha,[255,255]);
  await op('preview:open').tap();
  await op('back').tap();
  await op('inc:size').tap();
  assert.equal(await value('size'),19);
  await atWidth(page,390,844);
  await targets(page);
  assert.equal(await op('nav:name').count(),0);
  await atWidth(page,2520,1080);
  assert.deepEqual((await check()).alpha,[255,255]);
  assert.match(await op('preview:body').textContent(),/19 px/);
  await end();
}

async function framedMonitor(browser,url) {
  const {page, open, op, end} = await pageFor(browser, url, {
    viewport:{width:1440,height:900}, deviceScaleFactor:1.25, hasTouch:true
  });
  await open('/monitor/');
  const measure = await page.evaluate(() => {
    const terminal = document.querySelector('#terminal');
    const canvas = document.querySelector('#ink canvas');
    const area = canvas.getBoundingClientRect();
    const summary = document.querySelector('[data-op="component:0"]').getBoundingClientRect();
    const cell = terminal.offsetWidth / Number(terminal.dataset.cols);
    const x = Math.floor((summary.x - area.x - 1.5*cell) * canvas.width / area.width);
    const y = Math.floor((summary.y - area.y) * canvas.height / area.height);
    const data = canvas.getContext('2d').getImageData(x-2, y, 5, 80).data;
    const gaps = Array.from({length:80}, (_, i) =>
      [0,1,2,3,4].every(j => data[(i*5+j)*4+3] === 0)).filter(Boolean).length;
    return {cell, gaps};
  });
  assert.equal(measure.cell,9);
  assert.equal(measure.gaps,0,'continuous border across rows');
  const box = id => op(id).boundingBox();
  const summary = await box('component:0');
  assert((await box('section:0')).x > summary.x + summary.width);
  await atWidth(page,390,844);
  assert((await box('section:0')).y > (await box('component:3')).y);
  await end();
}

async function singleColumnProfile(browser,url) {
  const {page, open, op, end, state} = await pageFor(browser, url, {
    viewport:{width:1440,height:900}, deviceScaleFactor:1.25, hasTouch:true
  });
  await open('/profile/');
  assert.equal((await state()).style.text_scale,110);
  const cell = await page.locator('#terminal').evaluate(n => n.offsetWidth/Number(n.dataset.cols));
  assert.equal(cell,10);
  const box = id => op('field:'+id).boundingBox();
  const name = await box('name');
  assert(name.width <= 80*cell);
  assert(Math.abs(name.x+name.width/2-720) <= cell);
  assert.equal(name.x,(await box('locale')).x);
  assert((await box('locale')).y > (await box('alias')).y);
  await atWidth(page,390,844);
  assert((await box('locale')).y > (await box('alias')).y);
  await targets(page);
  await op('field:news').tap();
  await atWidth(page,1440,900);
  assert.equal(await op('field:news').getAttribute('aria-checked'),'true');
  await end();
}

module.exports={workspace,tiledDisplay,framedMonitor,singleColumnProfile};
