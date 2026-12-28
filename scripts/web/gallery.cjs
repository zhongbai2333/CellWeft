const assert = require('node:assert/strict');
const {audit, atWidth, pageFor, targets} = require('./harness.cjs');

async function gallery(browser, url) {
  const {page, open, op, field, key, scope, value, state, focus, end} =
    await pageFor(browser, url, {reducedMotion: 'no-preference'});
  await open('/gallery/');
  await op('widget:view:home').focus();
  // Compare pixels in the actual overlay. Checking the timer alone misses
  // zero-sized, empty or accidentally static canvases.
  const moving = '#moving canvas';
  const frame = () => page.evaluate(sel =>
    [...document.querySelectorAll(sel)].map(c => c.toDataURL()).join(''), moving);
  const advance = before => page.waitForFunction(([sel, earlier]) =>
    [...document.querySelectorAll(sel)].map(c => c.toDataURL()).join('') !== earlier, [moving, before]);
  // Let the initial viewport resize settle. Compare two *animated* frames,
  // not the mount pass and the first WebKit visualViewport notification.
  const mounted = await frame();
  assert(mounted.length > 50);
  await advance(mounted);
  const initial = await frame();
  await page.evaluate(() => {
    window.cwStatic = document.querySelector('#ink canvas');
    window.cwHome = document.querySelector('[data-op="widget:view:home"]');
    window.cwMutations = 0;
    const watch = new MutationObserver(() => window.cwMutations++);
    for (const id of ['controls','notice','error','ink']) {
      watch.observe(document.getElementById(id),{attributes:true,subtree:true,childList:true,characterData:true});
    }
  });
  await advance(initial);
  assert.equal(await page.evaluate(() => window.cwMutations), 0);
  assert.equal(await page.evaluate(() => window.cwHome === document.activeElement &&
    window.cwStatic === document.querySelector('#ink canvas')), true);
  // WebKit can dispatch the media change after a background timer expires.
  // Let the host handle the change and paint its reduced-motion frame first.
  await page.evaluate(() => {
    const media = matchMedia('(prefers-reduced-motion: reduce)');
    window.cwPosterReady = false;
    media.addEventListener('change', () => {
      requestAnimationFrame(() => requestAnimationFrame(() => {
        window.cwPosterReady = media.matches;
      }));
    }, {once:true});
  });
  await page.emulateMedia({reducedMotion:'reduce'});
  await page.waitForFunction(() => window.cwPosterReady);
  const poster = await frame();
  assert(poster.length > 50, 'missing reduced-motion poster');
  for (const interval of [190, 290]) {
    await page.waitForTimeout(interval);
    assert((await frame()) === poster, 'animation advanced after reduced motion was applied');
  }
  await audit(page, 'gallery, motion reduced');
  await field('sweep').click();
  assert.equal(await value('sweep'),false);
  await op('undo').click();
  assert.equal(await value('sweep'),true);
  await op('widget:view:home').focus();
  await key('ArrowRight');
  assert.equal(await focus(),'widget:view:stations');
  assert.equal((await state()).dirty, false);
  await op('widget:coast:row-near').click();
  assert.equal(await op('widget:coast:row-cape').count(),0);
  await op('widget:coast:row-near').click();
  await op('widget:coast:row-cape').waitFor();
  await op('widget:record:next').click();
  assert.equal(await value('record'),8);
  await op('widget:record:row7').click();
  await scope('edit');
  await op('edit').fill('1000000');
  await key('Enter');
  await op('widget:record:row999999').waitFor();
  assert.equal(await value('record'),1_000_000);
  assert.equal((await state()).dirty,false);
  await audit(page,'gallery, collections');
  await op('widget:view:log').click();
  await field('location').click();
  await op('search').fill('月湾');
  await op('pick:0').click();
  assert.equal(await value('location'),'moon');
  await field('notes').click();
  await scope('edit');
  const editor = op('edit');
  assert.equal(await editor.evaluate(el => el.localName),'textarea');
  await editor.fill('港口');
  await key('End');
  await key('Enter');
  await page.keyboard.insertText('  夜航 e\u0301');
  const text = '港口\n  夜航 e\u0301';
  assert.equal(await editor.inputValue(),text);
  await editor.dispatchEvent('compositionstart');
  await key('Control+Enter');
  await scope('edit');
  await editor.dispatchEvent('compositionend');
  await atWidth(page,370,480);
  assert.equal(await editor.inputValue(),text);
  await audit(page,'gallery, multiline editor');
  await key('Control+Enter');
  await scope('main');
  assert.equal(await value('notes'),text);
  await op('widget:view:lab').click();
  await op('undo').click();
  assert.equal(await focus(),'field:notes');
  assert.notEqual(await value('notes'),text);
  await key('Control+Shift+z');
  assert.equal(await value('notes'),text);
  await op('save').click();
  await page.reload();
  await page.waitForSelector('body[data-ready]');
  assert.equal(await value('view'),'home');
  await op('widget:view:log').click();
  assert.equal(await value('notes'),text);
  await end();
}

async function galleryTouch(browser,url) {
  const {page,open,op,field,scope,value,end} = await pageFor(browser,url,{
    viewport:{width:393,height:852}, hasTouch:true,
  });
  await open('/gallery/');
  for (const name of ['home','stations','log','lab']) {
    await op('widget:view:'+name).tap();
    await targets(page);
    await atWidth(page,320,740);
    await targets(page);
    await atWidth(page,844,390);
    await atWidth(page,393,852);
  }
  await op('widget:page:next').tap();
  assert.equal(await value('page'),2);
  await field('show').tap();
  await targets(page);
  await audit(page,'gallery, art workshop');
  await op('widget:view:log').tap();
  await field('notes').tap();
  await scope('edit');
  await op('edit').fill('帆\n风');
  await atWidth(page,320,340);
  await op('commit').tap();
  assert.equal(await value('notes'),'帆\n风');
  await end();
}
module.exports = {gallery, galleryTouch};
